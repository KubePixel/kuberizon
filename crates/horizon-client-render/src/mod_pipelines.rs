//! Render pipelines mods register (`Hooks::register_render_pipelines`, NeoForge's
//! `RegisterRenderPipelinesEvent`): the registrations, kept once at start, and what each
//! resource load makes of them. A load reads every registered pipeline's fragment file
//! (`assets/<namespace>/shaders/pipeline/<path>.wgsl`), puts Horizon's prelude before it and its
//! entry points after it, and checks the whole shader, so the renderer (`gfx::mod_pipelines`) is
//! only ever handed WGSL that compiles. A required pipeline the load cannot build fails the load;
//! an optional one is logged and left out. A frame reads none of this by name.
//!
//! Colour follows the mod render colour rule (docs/design/mod-api/mod-render-colour.md):
//! the mod's function reads and returns linear light, and the generated entry points convert
//! from the quad's vanilla-space colour and to the frame, which stores vanilla's 2.2 encoding
//! in every format the renderer draws today.
use mod_api::{
    GuiPipelineVertex, Identifier, PipelineBlend, PipelineDrawError, PipelineDrawMode,
    PipelineStencil, PipelineTexture, PipelineTextureError, RenderPipeline, RenderPipelineError,
    RenderPipelineRef, WorldDepth,
};
use naga::valid::{Capabilities, ValidationFlags, Validator};
use std::sync::OnceLock;

/// The folder under each namespace's `shaders` the fragment files are read from.
const FOLDER: &str = "shaders/pipeline";

/// The function a pipeline's file defines.
const FUNCTION: &str = "pipeline_fragment";

/// What a pipeline's file can use, before it in the shader. Names starting `horizon_` are the
/// renderer's own.
const PRELUDE_TYPES: &str = "\
// What `pipeline_fragment` is given for each fragment.
struct PipelineInput {
    // The quad's texture coordinate here, as its corners gave it.
    uv: vec2<f32>,
    // The quad's colour in linear light; alpha is coverage.
    color: vec4<f32>,
    // This point in blocks, relative to the camera.
    position: vec3<f32>,
}
// The frame's values, the same for every fragment.
struct PipelineFrame {
    // The world picture's size in pixels.
    viewport: vec2<f32>,
    // Seconds of game time, smooth between ticks, wrapping to 0 every hour.
    time: f32,
}
@group(0) @binding(0) var<uniform> horizon_pipeline_view: mat4x4<f32>;
@group(0) @binding(1) var<uniform> frame: PipelineFrame;
// The values the draw came with (`WorldDrawContext::pipeline_quads_with`); 0 where it gave none.
@group(0) @binding(2) var<uniform> pipeline_params: array<vec4<f32>, 16>;
";

/// What a textured pipeline's file can use as well ([`RenderPipeline::textured`]): its texture,
/// bound by the renderer in group 1, and the function that samples it.
const TEXTURE_PRELUDE: &str = "\
@group(1) @binding(0) var horizon_pipeline_texture: texture_2d<f32>;
@group(1) @binding(1) var horizon_pipeline_sampler: sampler;
// Where the sprite lies in the atlas: [u0, v0, u1, v1].
@group(1) @binding(2) var<uniform> horizon_pipeline_rect: vec4<f32>;
// The pipeline's sprite at `uv`: 0 to 1 spans it once and beyond that it repeats. One texel by
// integer coordinates inside the sprite's rect at mip 0 (`repeat_texel` is the same arithmetic),
// in linear light, with its alpha.
fn pipeline_texture(uv: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(horizon_pipeline_texture, 0));
    let origin = round(horizon_pipeline_rect.xy * size);
    let extent = max(round(horizon_pipeline_rect.zw * size) - origin, vec2<f32>(1.0));
    let local = clamp(floor((uv - floor(uv)) * extent), vec2<f32>(0.0), extent - 1.0);
    let texel = textureLoad(horizon_pipeline_texture, vec2<i32>(origin + local), 0);
    return vec4<f32>(horizon_decode(texel.rgb), texel.a);
}
";

/// How a pipeline's file names an image it samples: `//!texture example:textures/noise.png`.
const IMAGE_LINE: &str = "//!texture";

/// The images one pipeline can name.
const MAX_IMAGES: usize = 2;

/// The most texels a side of a named image can have.
const MAX_IMAGE_SIDE: u32 = 4096;

/// What a file that names images can use as well, bound by the renderer in group 2.
const IMAGE_PRELUDE: &str = "\
@group(2) @binding(0) var horizon_image_0: texture_2d<f32>;
@group(2) @binding(1) var horizon_image_sampler_0: sampler;
@group(2) @binding(2) var horizon_image_1: texture_2d<f32>;
@group(2) @binding(3) var horizon_image_sampler_1: sampler;
// The file's image `index` (0 or 1) at `uv`, its texels as stored: a colour takes
// `horizon_decode_rgba` to be the light the other functions give.
fn pipeline_image(index: u32, uv: vec2<f32>) -> vec4<f32> {
    if index == 0u {
        return textureSampleLevel(horizon_image_0, horizon_image_sampler_0, uv, 0.0);
    }
    return textureSampleLevel(horizon_image_1, horizon_image_sampler_1, uv, 0.0);
}
// That image's size in texels.
fn pipeline_image_size(index: u32) -> vec2<f32> {
    if index == 0u {
        return vec2<f32>(textureDimensions(horizon_image_0, 0));
    }
    return vec2<f32>(textureDimensions(horizon_image_1, 0));
}
";

/// The images a pipeline's file names, in order.
fn image_names(text: &str) -> Result<Vec<Identifier>, String> {
    let names = text
        .lines()
        .enumerate()
        .filter_map(|(at, line)| Some((at + 1, line.trim().strip_prefix(IMAGE_LINE)?.trim())))
        .map(|(line, name)| {
            Identifier::parse(name)
                .map_err(|_| format!("line {line}: {name:?} is not the id of a texture file"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if names.len() > MAX_IMAGES {
        return Err(format!(
            "it names {} images; a pipeline samples up to {MAX_IMAGES}",
            names.len()
        ));
    }
    Ok(names)
}

/// The image `id` names (`minecraft:textures/environment/clouds.png`) in the active resources,
/// with the filter and edge its `.mcmeta` sets.
fn load_image(
    source: &crate::resource_source::ResourceSource,
    id: &Identifier,
) -> Result<BuiltImage, String> {
    let file = format!("assets/{}/{}", id.namespace(), id.path());
    let bytes = source.read(&file).map_err(|e| format!("{file}: {e}"))?;
    if let Some((width, height)) = crate::hud::png_bytes_size(&bytes)
        && width.max(height) > MAX_IMAGE_SIDE
    {
        return Err(format!(
            "{file}: {width}x{height} is over {MAX_IMAGE_SIDE} texels a side"
        ));
    }
    let (width, height, rgba) =
        crate::hud::decode_bytes(&bytes).map_err(|e| format!("{file}: {e}"))?;
    let flags = source
        .read_to_string(&format!("{file}.mcmeta"))
        .ok()
        .as_deref()
        .and_then(crate::hud::TextureFlags::from_mcmeta)
        .unwrap_or_default();
    Ok(BuiltImage {
        size: [width, height],
        rgba,
        flags,
    })
}

/// `pipeline_texture`'s texel arithmetic, for testing without a GPU: the integer texel of an
/// atlas `size` texels wide and high that `uv` picks inside the sprite at `rect` (`[u0, v0, u1,
/// v1]`). The fraction of `uv` (negative values wrap) spans the rect once; the texel is always
/// one of the rect's own, its far edge excluded.
pub fn repeat_texel(uv: [f32; 2], rect: [f32; 4], size: [u32; 2]) -> [u32; 2] {
    std::array::from_fn(|axis| {
        let size = size[axis] as f32;
        let origin = (rect[axis] * size).round();
        let extent = ((rect[axis + 2] * size).round() - origin).max(1.0);
        let f = uv[axis] - uv[axis].floor();
        let local = (f * extent).floor().clamp(0.0, extent - 1.0);
        (origin + local) as u32
    })
}

/// The entry points, after the pipeline's file: the vertex stage, and a fragment stage that
/// hands the mod linear light and stores its answer as the frame holds colour.
const ENTRIES: &str = "
struct HorizonPipelineVertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) position: vec3<f32>,
}
@vertex fn horizon_vs_pipeline(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>) -> HorizonPipelineVertex {
    var out: HorizonPipelineVertex;
    out.clip = horizon_pipeline_view * vec4<f32>(position, 1.0);
    out.uv = uv;
    out.color = color;
    out.position = position;
    return out;
}
@fragment fn horizon_fs_pipeline(in: HorizonPipelineVertex) -> @location(0) vec4<f32> {
    let result = pipeline_fragment(PipelineInput(in.uv, horizon_decode_rgba(in.color), in.position));
    // Coverage only: no light rides in the frame's alpha, and NaN covers nothing.
    let coverage = clamp(select(0.0, result.a, result.a > 0.0), 0.0, 1.0);
    return vec4<f32>(horizon_encode(result.rgb), coverage);
}
";

/// The renderer's entry points in a built pipeline's shader.
pub const VERTEX_ENTRY: &str = "horizon_vs_pipeline";
pub const FRAGMENT_ENTRY: &str = "horizon_fs_pipeline";

static REGISTERED: OnceLock<Vec<RenderPipeline>> = OnceLock::new();

/// Publish the mods' registrations once at startup, as `register_render_pipelines` left them:
/// each id once, in a namespace its mod owns. A pipeline's place in the list is its slot.
pub fn register(pipelines: Vec<RenderPipeline>) {
    if REGISTERED.set(pipelines).is_err() {
        log::warn!("Render pipelines already registered; keeping the first list");
    }
}

/// The ids of the pipelines [`register`] published, in slot order.
pub fn registered_pipeline_ids() -> Vec<Identifier> {
    registered().iter().map(|p| p.id.clone()).collect()
}

/// The registered pipelines; none until registration publishes them.
fn registered() -> &'static [RenderPipeline] {
    REGISTERED.get().map_or(&[], Vec::as_slice)
}

/// A registered pipeline one resource load built: a shader that compiles and its fixed state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    /// The owning mod, not necessarily the pipeline namespace.
    pub owner: String,
    /// The pipeline's id, for the log.
    pub id: Identifier,
    /// The whole shader: prelude, the mod's file, entry points.
    pub shader: String,
    pub blend: PipelineBlend,
    pub depth: WorldDepth,
    /// The stencil state it draws with; only ever `Some` when the main target has stencil.
    pub stencil: Option<PipelineStencil>,
    /// Whether the load may go on without it ([`RenderPipeline::optional()`]).
    pub optional: bool,
    /// What its shader samples, if anything.
    pub texture: Option<BuiltTexture>,
    /// The images its file names, for `pipeline_image`.
    pub images: Vec<BuiltImage>,
    /// What its GUI draws make ([`RenderPipeline::gui_draw_mode`]).
    pub gui_mode: PipelineDrawMode,
}

/// A textured pipeline's texture as a load found it ([`PipelineTexture`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuiltTexture {
    /// A sprite of the 2D atlas, by its name there (`block/stone`, `powah:block/energy_charge`),
    /// looked up when the renderer builds the pipeline.
    Sprite(String),
}

/// An image a pipeline's file names, as a load decoded it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltImage {
    pub size: [u32; 2],
    /// Its texels as stored.
    pub rgba: Vec<u8>,
    pub flags: crate::hud::TextureFlags,
}

/// The registered pipelines as one resource load built them, by slot. An optional pipeline the
/// load refused has no shader here and resolves to [`RenderPipelineError::Invalid`].
#[derive(Clone, Debug, Default)]
pub struct Pipelines {
    ids: Vec<Identifier>,
    built: Vec<Option<Built>>,
    /// The render assets' generation this set was loaded for; 0 for none.
    generation: u64,
    invalid: std::sync::Arc<std::sync::Mutex<Vec<usize>>>,
}

impl Pipelines {
    /// Build every registered pipeline from `source`, for the load of `generation`. An optional
    /// pipeline whose file is missing or refused is logged with its reason and the others build;
    /// a required one fails the load, naming every required pipeline refused and why.
    pub fn load(
        source: &crate::resource_source::ResourceSource,
        generation: u64,
    ) -> Result<Self, String> {
        Self::build_for(
            registered(),
            generation,
            crate::main_target::format(),
            |file| source.read_to_string(file).map_err(|e| e.to_string()),
            |image| load_image(source, image),
        )
    }

    /// Build every registered pipeline, reading fragment files with `read`, with no image to
    /// name. A pipeline's texture is named here; its sprite is looked up when the renderer
    /// builds it.
    #[cfg(test)]
    pub(crate) fn build(
        registered: &[RenderPipeline],
        generation: u64,
        read: impl Fn(&str) -> Result<String, String>,
    ) -> Result<Self, String> {
        Self::build_for(
            registered,
            generation,
            crate::main_target::format(),
            read,
            |image| Err(format!("no image {image}")),
        )
    }

    /// [`Self::build`] for a main target whose depth attachment is `main_depth`: a pipeline
    /// that declares stencil state is refused, naming why, unless that format has a stencil.
    /// `image` answers the images the files name.
    pub(crate) fn build_for(
        registered: &[RenderPipeline],
        generation: u64,
        main_depth: wgpu::TextureFormat,
        read: impl Fn(&str) -> Result<String, String>,
        image: impl Fn(&Identifier) -> Result<BuiltImage, String>,
    ) -> Result<Self, String> {
        let mut required = Vec::new();
        let built = registered
            .iter()
            .map(|pipeline| {
                let mut file = fragment_file(&pipeline.fragment);
                let loaded =
                    crate::main_target::check_stencil(pipeline.stencil.is_some(), main_depth)
                        .and_then(|()| read(&file))
                        .and_then(|text| {
                            let shader = compose_with(&text, pipeline.texture.is_some())?;
                            let images = image_names(&text)?;
                            let images = images.iter().map(&image).collect::<Result<_, _>>()?;
                            Ok((shader, images))
                        })
                        .and_then(|(shader, images)| {
                            let texture = match &pipeline.texture {
                                None => None,
                                Some(texture) => Some(load_texture(texture).map_err(|cause| {
                                    file = "its texture".into();
                                    texture_refusal(cause)
                                })?),
                            };
                            Ok((shader, texture, images))
                        });
                match loaded {
                    Ok((shader, texture, images)) => Some(Built {
                        owner: pipeline.owner().to_owned(),
                        id: pipeline.id.clone(),
                        shader,
                        blend: pipeline.blend,
                        depth: pipeline.depth,
                        stencil: pipeline.stencil,
                        optional: pipeline.optional,
                        texture,
                        images,
                        gui_mode: pipeline.gui_draw_mode(),
                    }),
                    Err(reason) => {
                        let refusal = format!(
                            "render pipeline {} from mod {} refused: {file}: {reason}",
                            pipeline.id,
                            pipeline.owner()
                        );
                        if pipeline.optional {
                            log::warn!("Horizon: {refusal}");
                        } else {
                            required.push(format!("required {refusal}"));
                        }
                        None
                    }
                }
            })
            .collect();
        if !required.is_empty() {
            return Err(required.join("; "));
        }
        Ok(Self {
            ids: registered.iter().map(|p| p.id.clone()).collect(),
            built,
            generation,
            invalid: Default::default(),
        })
    }

    /// Marks `slot` as one the GPU refused; false when it already was, so it is reported once.
    pub(crate) fn invalidate(&self, slot: usize) -> bool {
        let mut invalid = self.invalid.lock().unwrap_or_else(|e| e.into_inner());
        let fresh = !invalid.contains(&slot);
        if fresh {
            invalid.push(slot);
        }
        fresh
    }

    /// Makes `slot` usable again: a renderer that built it took the refusal of another over.
    pub(crate) fn revalidate(&self, slot: usize) {
        self.invalid
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|&invalid| invalid != slot);
    }

    /// The load this set belongs to: a renderer holding another builds its pipelines again.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Every slot in order, with what the load built for it.
    pub fn built(&self) -> &[Option<Built>] {
        &self.built
    }

    /// The handle of the registered pipeline `id` in this load.
    pub fn resolve(&self, id: &Identifier) -> Result<RenderPipelineRef, RenderPipelineError> {
        let slot = self
            .ids
            .iter()
            .position(|registered| registered == id)
            .ok_or(RenderPipelineError::Unknown)?;
        if self.built[slot].is_none()
            || self
                .invalid
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .contains(&slot)
        {
            return Err(RenderPipelineError::Invalid);
        }
        Ok(mod_api::__private::built::render_pipeline_ref(
            self.generation,
            slot as u32,
        ))
    }

    /// `DrawContext::pipeline_vertices` on `batch`, moved by `[dx, dy]`: the handle resolves,
    /// the count is whole shapes of the pipeline's GUI draw mode and every value is finite, or
    /// nothing is drawn.
    pub fn draw_gui(
        &self,
        batch: &mut crate::hud::HudBatch,
        pipeline: RenderPipelineRef,
        vertices: &[GuiPipelineVertex],
        [dx, dy]: [f32; 2],
    ) -> Result<(), PipelineDrawError> {
        let slot = self.slot(pipeline).map_err(PipelineDrawError::Pipeline)?;
        let mode = self.built[slot as usize]
            .as_ref()
            .ok_or(PipelineDrawError::Pipeline(RenderPipelineError::Invalid))?
            .gui_mode;
        if vertices.len() % mode.vertices() != 0 {
            return Err(PipelineDrawError::IncompleteShape);
        }
        let vertices: Vec<_> = vertices
            .iter()
            .map(|v| {
                let [a, r, g, b] = v.color.to_be_bytes();
                let pos = [v.pos[0] + dx, v.pos[1] + dy];
                (pos, v.uv, crate::hud::rgba(r, g, b, a))
            })
            .collect();
        if !vertices
            .iter()
            .flat_map(|(pos, uv, _)| pos.iter().chain(uv))
            .all(|c| c.is_finite())
        {
            return Err(PipelineDrawError::NonFinite);
        }
        batch.pipeline_vertices(slot, self.generation, mode, &vertices);
        Ok(())
    }

    /// The slot a handle draws with, checked once when a batch is submitted.
    pub fn slot(&self, pipeline: RenderPipelineRef) -> Result<u32, RenderPipelineError> {
        use mod_api::__private::game::Fields;
        let fields = pipeline.fields();
        if fields.generation != self.generation {
            return Err(RenderPipelineError::Stale);
        }
        if self
            .invalid
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&(fields.slot as usize))
        {
            return Err(RenderPipelineError::Invalid);
        }
        match self.built.get(fields.slot as usize) {
            Some(Some(_)) => Ok(fields.slot),
            Some(None) => Err(RenderPipelineError::Invalid),
            None => Err(RenderPipelineError::Unknown),
        }
    }

    /// Whether the pipeline in `slot` samples a texture (`pipeline_texture`).
    pub fn textured(&self, slot: u32) -> bool {
        matches!(self.built.get(slot as usize), Some(Some(built)) if built.texture.is_some())
    }
}

/// `mymod:beam/glow` is `assets/mymod/shaders/pipeline/beam/glow.wgsl`.
fn fragment_file(fragment: &Identifier) -> String {
    format!(
        "assets/{}/{FOLDER}/{}.wgsl",
        fragment.namespace(),
        fragment.path()
    )
}

/// `texture` as a load finds it, or its named refusal.
fn load_texture(texture: &PipelineTexture) -> Result<BuiltTexture, PipelineTextureError> {
    match texture {
        PipelineTexture::Sprite(id) => {
            // A file's path or name is not a sprite key.
            let path = id.path();
            if path.starts_with("textures/") || path.ends_with(".png") {
                return Err(PipelineTextureError::NotASpriteKey);
            }
            // Named as the 2D atlas names the blocks and items atlases' sprites.
            Ok(BuiltTexture::Sprite(match id.namespace() {
                "minecraft" => path.to_owned(),
                _ => id.to_string(),
            }))
        }
        // A texture kind a later API adds is one this game has no route for yet.
        _ => Err(PipelineTextureError::NoSuchTextureFile),
    }
}

/// The diagnostics line of a refused texture: its named cause, then what it means.
pub fn texture_refusal(cause: PipelineTextureError) -> String {
    format!("{cause:?}: {cause}")
}

/// The prelude a pipeline's file follows.
fn prelude(textured: bool, images: bool) -> String {
    format!(
        "{PRELUDE_TYPES}{}{}{}",
        if textured { TEXTURE_PRELUDE } else { "" },
        if images { IMAGE_PRELUDE } else { "" },
        horizon_shader_api::stages::COLOR_HELPERS
    )
}

/// The whole shader of an untextured pipeline whose file is `text` ([`compose_with`]).
pub fn compose(text: &str) -> Result<String, String> {
    compose_with(text, false)
}

/// The whole shader of a pipeline whose file is `text`, with `pipeline_texture` when it is
/// `textured`, or why the file is refused, with the file's own line where there is one.
pub fn compose_with(text: &str, textured: bool) -> Result<String, String> {
    let images = !image_names(text)?.is_empty();
    let prelude = prelude(textured, images);
    let mut shader = format!("{prelude}{text}\n");
    let located = |at: Option<usize>, message: String| match at
        .and_then(|at| at.checked_sub(prelude.len()))
        .filter(|at| *at <= text.len())
    {
        Some(at) => format!(
            "line {}: {message}",
            text.as_bytes()[..at]
                .iter()
                .filter(|b| **b == b'\n')
                .count()
                + 1
        ),
        None => message,
    };
    // First without the entry points, so a missing or mistyped function is reported as such
    // rather than as a call that doesn't resolve.
    let module = naga::front::wgsl::parse_str(&shader).map_err(|e| {
        let at = e
            .labels()
            .next()
            .and_then(|(span, _)| span.to_range())
            .map(|range| range.start);
        let mut message = e.message().to_owned();
        if !textured && text.contains("pipeline_texture") {
            message += " (`pipeline_texture` needs a texture: RenderPipeline::textured)";
        }
        if !images && text.contains("pipeline_image") {
            message += " (`pipeline_image` needs a line `//!texture <namespace>:<path>.png`)";
        }
        located(at, message)
    })?;
    for (_, function) in module.functions.iter() {
        if let Some((expr_handle, _)) = function.expressions.iter().find(|(_, expression)| {
            matches!(
                expression,
                naga::Expression::GlobalVariable(handle)
                    if module.global_variables[*handle].name.as_deref() == Some("horizon_pipeline_view")
            )
        }) {
            let at = function
                .expressions
                .get_span(expr_handle)
                .to_range()
                .map(|range| range.start);
            return Err(located(at, "horizon_pipeline_view is vertex-only".into()));
        }
    }
    if let Some((handle, _)) = module.overrides.iter().next() {
        let at = module
            .overrides
            .get_span(handle)
            .to_range()
            .map(|range| range.start);
        return Err(located(
            at,
            "override declarations are not supported".into(),
        ));
    }
    signature(&module).map_err(|(at, message)| located(at, message))?;
    if let Some(entry) = module.entry_points.first() {
        let at = entry
            .function
            .body
            .span_iter()
            .next()
            .and_then(|(_, span)| span.to_range())
            .map(|range| range.start);
        return Err(located(
            at,
            "it declares an entry point; the game supplies both stages".into(),
        ));
    }
    let expected_bindings = 3 + if textured { 3 } else { 0 } + if images { 4 } else { 0 };
    if module
        .global_variables
        .iter()
        .filter(|(_, variable)| variable.binding.is_some())
        .count()
        != expected_bindings
    {
        let at = module
            .global_variables
            .iter()
            .filter(|(_, variable)| variable.binding.is_some())
            .find_map(|(handle, _)| {
                module
                    .global_variables
                    .get_span(handle)
                    .to_range()
                    .map(|range| range.start)
                    .filter(|&start| start >= prelude.len())
            });
        return Err(located(
            at,
            "it declares a binding; a pipeline reads only `frame` and its input".into(),
        ));
    }
    shader.push_str(ENTRIES);
    let module = naga::front::wgsl::parse_str(&shader).map_err(|e| {
        let at = e
            .labels()
            .next()
            .and_then(|(span, _)| span.to_range())
            .map(|range| range.start);
        located(at, e.message().to_owned())
    })?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::default())
        .validate(&module)
        .map_err(|e| {
            let at = e
                .spans()
                .next()
                .and_then(|(span, _)| span.to_range())
                .map(|range| range.start);
            let mut message = e.as_inner().to_string();
            let mut source = std::error::Error::source(e.as_inner());
            while let Some(inner) = source {
                message += &format!(": {inner}");
                source = inner.source();
            }
            located(at, message)
        })?;
    let (expressions, texture_reads) = horizon_shader_api::check::cost(&module);
    if expressions > horizon_shader_api::check::MAX_EXPRESSIONS {
        return Err(format!(
            "{expressions} expressions in the composed shader (including prelude); a pipeline shader may hold {}",
            horizon_shader_api::check::MAX_EXPRESSIONS
        ));
    }
    if texture_reads > horizon_shader_api::check::MAX_TEXTURE_READS {
        return Err(format!(
            "{texture_reads} texture reads in the composed shader (including prelude); a pipeline shader may write {}",
            horizon_shader_api::check::MAX_TEXTURE_READS
        ));
    }
    contain_backend_translation(|| horizon_shader_api::check::translate_backends(&module, &info))?;
    Ok(shader)
}

fn contain_backend_translation(f: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    match crate::crash::contain(f) {
        Ok(result) => result,
        Err(panic) => Err(format!("translator panicked: {panic}")),
    }
}

/// `fn pipeline_fragment(input: PipelineInput) -> vec4<f32>`, or what the file has instead.
fn signature(module: &naga::Module) -> Result<(), (Option<usize>, String)> {
    let expected = format!("expected `fn {FUNCTION}(input: PipelineInput) -> vec4<f32>`");
    let (handle, function) = module
        .functions
        .iter()
        .find(|(_, function)| function.name.as_deref() == Some(FUNCTION))
        .ok_or_else(|| (None, format!("no function `{FUNCTION}`: {expected}")))?;
    let takes_input = matches!(
        function.arguments.as_slice(),
        [argument] if module.types[argument.ty].name.as_deref() == Some("PipelineInput")
    );
    let returns_color = function.result.as_ref().is_some_and(|result| {
        matches!(
            module.types[result.ty].inner,
            naga::TypeInner::Vector {
                size: naga::VectorSize::Quad,
                scalar: naga::Scalar::F32,
            }
        )
    });
    if takes_input && returns_color {
        Ok(())
    } else {
        let at = module
            .functions
            .get_span(handle)
            .to_range()
            .map(|range| range.start);
        Err((
            at,
            format!("`{FUNCTION}` has another signature: {expected}"),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragment_cannot_read_vertex_uniform() {
        assert!(compose("fn pipeline_fragment(input: PipelineInput) -> vec4<f32> { return horizon_pipeline_view * input.color; }").unwrap_err().contains("horizon_pipeline_view"));
    }

    #[test]
    fn overrides_without_defaults_are_refused() {
        assert!(compose("override strength: f32; fn pipeline_fragment(input: PipelineInput) -> vec4<f32> { return input.color * strength; }").unwrap_err().contains("override"));
    }

    const GLOW: &str = "\
fn pipeline_fragment(input: PipelineInput) -> vec4<f32> {
    return vec4<f32>(input.color.rgb * (1.0 + sin(frame.time)), input.color.a * input.uv.y);
}
";

    fn pipeline(id: &str, fragment: &str) -> RenderPipeline {
        RenderPipeline::new(
            Identifier::parse(id).unwrap(),
            Identifier::parse(fragment).unwrap(),
            PipelineBlend::Additive,
            WorldDepth::ThroughWalls,
        )
    }
    fn id(text: &str) -> Identifier {
        Identifier::parse(text).unwrap()
    }

    #[test]
    fn a_file_with_the_function_composes_into_a_shader_with_both_entry_points() {
        let shader = compose(GLOW).unwrap();
        let module = naga::front::wgsl::parse_str(&shader).unwrap();
        let entries: Vec<_> = module
            .entry_points
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(entries, [VERTEX_ENTRY, FRAGMENT_ENTRY]);
    }

    #[test]
    fn a_refused_file_says_what_is_wrong_and_where() {
        let refused = |text: &str| compose(text).unwrap_err();
        assert!(refused("").starts_with("no function `pipeline_fragment`"));
        assert!(
            refused("fn pipeline_fragment(uv: vec2<f32>) -> vec4<f32> { return vec4<f32>(1.0); }")
                .contains("another signature")
        );
        assert!(
            refused(
                "fn pipeline_fragment(input: PipelineInput) -> vec3<f32> { return input.position; }"
            )
            .contains("another signature")
        );
        // A syntax error is reported on the file's own line, not the composed shader's.
        let broken = "// a comment\nfn pipeline_fragment(input: PipelineInput) -> vec4<f32> {\n    return vec4<f32>(1.0)\n}\n";
        let message = refused(broken);
        assert!(
            message.starts_with("line 3:") || message.starts_with("line 4:"),
            "{message}"
        );
        // A type error is found by validation, with the file's line too.
        let mistyped = "fn pipeline_fragment(input: PipelineInput) -> vec4<f32> {\n    let x: f32 = input.uv;\n    return vec4<f32>(x);\n}\n";
        assert!(
            refused(mistyped).starts_with("line 2:"),
            "{}",
            refused(mistyped)
        );
        assert!(
            refused(&format!(
                "@group(0) @binding(2) var<uniform> mine: vec4<f32>;\n{GLOW}"
            ))
            .contains("declares a binding")
        );
        assert!(
            refused(&format!(
                "{GLOW}@fragment fn mine() -> @location(0) vec4<f32> {{ return vec4<f32>(1.0); }}\n"
            ))
            .contains("declares an entry point")
        );
    }

    #[test]
    fn an_optional_pipeline_that_fails_leaves_the_others_drawing_and_refuses_its_own_use() {
        let registered = [
            pipeline("example:glow", "example:glow"),
            pipeline("example:broken", "example:broken").optional(),
            pipeline("example:missing", "example:nested/missing").optional(),
            pipeline("example:driver", "example:glow").optional(),
        ];
        let read = |file: &str| match file {
            "assets/example/shaders/pipeline/glow.wgsl" => Ok(GLOW.to_owned()),
            "assets/example/shaders/pipeline/broken.wgsl" => Ok("fn nothing() {}".to_owned()),
            "assets/example/shaders/pipeline/nested/missing.wgsl" => Err("not found".to_owned()),
            other => panic!("read {other}"),
        };
        let set = Pipelines::build(&registered, 7, read).unwrap();

        let glow = set.resolve(&id("example:glow")).unwrap();
        assert_eq!(set.slot(glow), Ok(0));
        let built = set.built()[0].as_ref().unwrap();
        assert_eq!(
            (built.blend, built.depth),
            (PipelineBlend::Additive, WorldDepth::ThroughWalls)
        );
        assert_eq!(
            set.resolve(&id("example:broken")),
            Err(RenderPipelineError::Invalid)
        );
        assert_eq!(
            set.resolve(&id("example:missing")),
            Err(RenderPipelineError::Invalid)
        );
        assert_eq!(
            set.resolve(&id("example:never")),
            Err(RenderPipelineError::Unknown)
        );

        // The GPU turns down a pipeline the load built: it is reported once, a handle taken
        // before is refused, and the rest still draw.
        let driver = set.resolve(&id("example:driver")).unwrap();
        assert!(set.invalidate(3));
        assert!(!set.invalidate(3));
        assert_eq!(set.slot(driver), Err(RenderPipelineError::Invalid));
        assert_eq!(
            set.resolve(&id("example:driver")),
            Err(RenderPipelineError::Invalid)
        );
        assert_eq!(set.slot(glow), Ok(0));
    }

    #[test]
    fn stencil_state_validates_over_a_stencil_main_target_and_is_refused_otherwise() {
        use crate::main_target::{PLAIN_DEPTH, STENCIL_DEPTH};
        let masked = pipeline("example:mask", "example:glow")
            .with_stencil(mod_api::PipelineStencil::test_equal(1));
        let read = |_: &str| Ok(GLOW.to_owned());
        let none = |image: &Identifier| Err(format!("no image {image}"));
        let set = Pipelines::build_for(std::slice::from_ref(&masked), 1, STENCIL_DEPTH, read, none)
            .unwrap();
        let built = set.built()[0].as_ref().unwrap();
        assert_eq!(built.stencil, masked.stencil);

        let error = Pipelines::build_for(std::slice::from_ref(&masked), 1, PLAIN_DEPTH, read, none)
            .unwrap_err();
        assert!(
            error.contains("example:mask") && error.contains("no mod asked"),
            "{error}"
        );
        // An optional one is left out and resolves as invalid; a plain pipeline is unaffected.
        let set = Pipelines::build_for(
            &[masked.optional(), pipeline("example:glow", "example:glow")],
            1,
            PLAIN_DEPTH,
            read,
            none,
        )
        .unwrap();
        assert_eq!(
            set.resolve(&id("example:mask")),
            Err(RenderPipelineError::Invalid)
        );
        assert!(set.resolve(&id("example:glow")).is_ok());
    }

    /// A GUI draw with a mod pipeline reaches the GUI draw list as that pipeline's run, its
    /// vertices grouped by the pipeline's GUI draw mode, or is refused whole.
    #[test]
    fn a_gui_draw_with_a_mod_pipeline_reaches_the_gui_draw_list_in_its_draw_mode() {
        use crate::hud::{Blend, HudBatch};
        use mod_api::{GuiPipelineVertex as V, PipelineDrawError as E};
        let registered = [
            pipeline("example:glow", "example:glow"),
            pipeline("example:tris", "example:glow")
                .with_draw_mode(PipelineDrawMode::Triangles)
                .with_use_pipeline_draw_mode_for_gui(true),
        ];
        let set = Pipelines::build(&registered, 7, |_| Ok(GLOW.to_owned())).unwrap();
        let (quads, tris) = (
            set.resolve(&id("example:glow")).unwrap(),
            set.resolve(&id("example:tris")).unwrap(),
        );
        let mut batch = HudBatch::scratch([320, 240]);
        let vertex = |x: f32, y: f32| V::new([x, y], [0.5, 1.0], 0x80FF0000);
        let triangle = [vertex(0.0, 0.0), vertex(0.0, 8.0), vertex(8.0, 8.0)];
        set.draw_gui(&mut batch, tris, &triangle, [10.0, 20.0])
            .unwrap();
        // The triangle as given, moved, in vanilla's RGBA order, padded to a whole six.
        let first = &batch.vertices[0];
        assert_eq!((first.pos, first.uv), ([10.0, 20.0], [0.5, 1.0]));
        assert_eq!(first.color, crate::hud::rgba(255, 0, 0, 0x80));
        assert_eq!(batch.vertices[2].pos, [18.0, 28.0]);
        let run = |slot, mode| Blend::ModPipeline {
            slot,
            generation: 7,
            mode,
            clip: None,
        };
        assert_eq!(batch.blends, [(0..6, run(1, PipelineDrawMode::Triangles))]);

        // Without the flag the same three vertices are not whole quads; nothing is drawn.
        assert_eq!(
            set.draw_gui(&mut batch, quads, &triangle, [0.0; 2]),
            Err(E::IncompleteShape)
        );
        let bad = [vertex(f32::NAN, 0.0), vertex(0.0, 8.0), vertex(8.0, 8.0)];
        assert_eq!(
            set.draw_gui(&mut batch, tris, &bad, [0.0; 2]),
            Err(E::NonFinite)
        );
        assert_eq!(batch.vertices.len(), 6);
        set.draw_gui(
            &mut batch,
            quads,
            &[triangle[0], triangle[1], triangle[2], vertex(8.0, 0.0)],
            [0.0; 2],
        )
        .unwrap();
        assert_eq!(batch.blends[1], (6..12, run(0, PipelineDrawMode::Quads)));

        let reloaded = Pipelines::build(&registered, 8, |_| Ok(GLOW.to_owned())).unwrap();
        assert_eq!(
            reloaded.draw_gui(&mut batch, tris, &triangle, [0.0; 2]),
            Err(E::Pipeline(RenderPipelineError::Stale))
        );
    }

    #[test]
    fn a_required_pipeline_that_fails_fails_the_load_by_name() {
        let registered = [
            pipeline("example:glow", "example:glow"),
            pipeline("example:beam", "example:beam"),
            pipeline("example:extra", "example:extra").optional(),
        ];
        let before = Pipelines::build(&registered, 7, |_| Ok(GLOW.to_owned())).unwrap();
        let handle = before.resolve(&id("example:beam")).unwrap();

        // A pack broke the required beam and the optional extra: the load fails naming the
        // required one only, so nothing of it is published and the previous load still draws.
        let error = Pipelines::build(&registered, 8, |file| match file {
            "assets/example/shaders/pipeline/glow.wgsl" => Ok(GLOW.to_owned()),
            _ => Ok("garbage".to_owned()),
        })
        .unwrap_err();
        assert!(
            error.starts_with(
                "required render pipeline example:beam from mod  refused: assets/example/shaders/pipeline/beam.wgsl: "
            ),
            "{error}"
        );
        assert!(!error.contains("example:glow"), "{error}");
        assert!(!error.contains("example:extra"), "{error}");
        assert_eq!(before.slot(handle), Ok(1));
    }

    #[test]
    fn initial_required_failure_has_a_literal_message() {
        let registered = [pipeline("example:glow", "example:glow")];
        let error = Pipelines::build(&registered, 7, |_| Err("not found".to_owned())).unwrap_err();
        assert_eq!(
            error,
            "required render pipeline example:glow from mod  refused: assets/example/shaders/pipeline/glow.wgsl: not found"
        );
    }

    #[test]
    fn a_reload_makes_old_handles_stale_and_can_fix_or_break_a_pipeline() {
        let registered = [pipeline("example:glow", "example:glow").optional()];
        let before = Pipelines::build(&registered, 7, |_| Ok(GLOW.to_owned())).unwrap();
        let handle = before.resolve(&id("example:glow")).unwrap();

        // A pack replaced the file with one that doesn't compile: the pipeline is invalid in
        // the new load, and the old handle is stale there, not silently redirected.
        let broken = Pipelines::build(&registered, 8, |_| Ok("garbage".to_owned())).unwrap();
        assert_eq!(broken.slot(handle), Err(RenderPipelineError::Stale));
        assert_eq!(
            broken.resolve(&id("example:glow")),
            Err(RenderPipelineError::Invalid)
        );

        let fixed = Pipelines::build(&registered, 9, |_| Ok(GLOW.to_owned())).unwrap();
        assert_eq!(fixed.slot(handle), Err(RenderPipelineError::Stale));
        let again = fixed.resolve(&id("example:glow")).unwrap();
        assert_eq!(fixed.slot(again), Ok(0));
    }

    /// A textured pipeline's file can call `pipeline_texture`; an untextured one is told why
    /// it can't, and neither may declare a binding of its own.
    #[test]
    fn only_a_textured_pipeline_samples_and_neither_binds_its_own() {
        let sample = "fn pipeline_fragment(input: PipelineInput) -> vec4<f32> { return pipeline_texture(input.uv) * input.color; }";
        let shader = compose_with(sample, true).unwrap();
        assert!(shader.contains("@group(1) @binding(0) var horizon_pipeline_texture"));
        assert!(
            compose(sample)
                .unwrap_err()
                .contains("RenderPipeline::textured")
        );
        let own = "@group(1) @binding(3) var<uniform> mine: f32;
fn pipeline_fragment(input: PipelineInput) -> vec4<f32> { return pipeline_texture(input.uv) * mine; }";
        assert!(
            compose_with(own, true)
                .unwrap_err()
                .contains("declares a binding")
        );
        // Untextured pipelines compose as before: no group 1.
        assert!(!compose(GLOW).unwrap().contains("@group(1)"));
    }

    /// A file names up to two images of the active resources, with the filter and edge of their
    /// `.mcmeta`; a missing one refuses the pipeline, and no name leaves it without the functions.
    #[test]
    fn a_file_names_the_images_it_samples() {
        use crate::resource_source::{Resource, ResourceSource};
        const SAMPLE: &str = "fn pipeline_fragment(input: PipelineInput) -> vec4<f32> {
    return pipeline_image(1u, input.uv / pipeline_image_size(0u)) * pipeline_params[15];
}";
        let names = "  //!texture minecraft:textures/environment/clouds.png\n//!texture example:textures/noise.png\n";
        assert!(
            compose(SAMPLE)
                .unwrap_err()
                .contains("needs a line `//!texture")
        );
        let three = format!("{names}//!texture example:textures/more.png\n{SAMPLE}");
        assert!(compose(&three).unwrap_err().contains("names 3 images"));
        let bad = format!("// noise\n//!texture No Id\n{SAMPLE}");
        assert!(compose(&bad).unwrap_err().starts_with("line 2: "));

        let file = |name: &str, bytes: &[u8]| (name.to_owned(), Resource::bytes(bytes.to_vec()));
        let grey = crate::hud::grey_png;
        let source = |noise: &str| {
            ResourceSource::indexed(std::collections::BTreeMap::from([
                file(
                    "assets/example/shaders/pipeline/glow.wgsl",
                    format!("{names}{SAMPLE}").as_bytes(),
                ),
                file(
                    "assets/minecraft/textures/environment/clouds.png",
                    &grey(4, 2),
                ),
                file(noise, &grey(1, 1)),
                file(
                    "assets/example/textures/noise.png.mcmeta",
                    br#"{"texture":{"blur":true}}"#,
                ),
            ]))
        };
        let load = |source: ResourceSource| {
            Pipelines::build_for(
                &[pipeline("example:glow", "example:glow")],
                1,
                crate::main_target::format(),
                |file| source.read_to_string(file).map_err(|e| e.to_string()),
                |image| load_image(&source, image),
            )
        };
        let set = load(source("assets/example/textures/noise.png")).unwrap();
        let images = &set.built()[0].as_ref().unwrap().images;
        let seen: Vec<_> = images.iter().map(|i| (i.size, i.flags.blur)).collect();
        assert_eq!(seen, [([4, 2], false), ([1, 1], true)]);
        assert_eq!(images[0].rgba[..4], [128, 128, 128, 255]);
        let error = load(source("assets/example/textures/other.png")).unwrap_err();
        assert!(
            error.contains("assets/example/textures/noise.png"),
            "{error}"
        );
    }

    /// Sprites are named as the 2D atlas names them; an id naming a file is refused by name,
    /// and a required pipeline's refusal fails the load with the named cause.
    #[test]
    fn a_textured_pipeline_names_its_sprite_and_refuses_a_file_path() {
        use mod_api::PipelineTexture;
        let pipeline = |id: &str| {
            let name = Identifier::parse("test:glow").unwrap();
            RenderPipeline::new(
                name.clone(),
                name,
                PipelineBlend::Additive,
                WorldDepth::Tested,
            )
            .textured(PipelineTexture::Sprite(Identifier::parse(id).unwrap()))
        };
        let shader = |_: &str| Ok(GLOW.to_owned());
        let built = |id| {
            Pipelines::build(&[pipeline(id)], 1, shader)
                .map(|set| set.built()[0].as_ref().unwrap().texture.clone().unwrap())
        };
        assert_eq!(
            built("minecraft:block/stone"),
            Ok(BuiltTexture::Sprite("block/stone".into()))
        );
        assert_eq!(
            built("powah:block/energy_charge"),
            Ok(BuiltTexture::Sprite("powah:block/energy_charge".into()))
        );
        assert_eq!(
            load_texture(&PipelineTexture::Sprite(
                Identifier::parse("test:textures/glow").unwrap()
            )),
            Err(PipelineTextureError::NotASpriteKey)
        );
        assert_eq!(
            built("test:effect/glow.png"),
            Err("required render pipeline test:glow from mod  refused: its texture: NotASpriteKey: the id names a file, not a sprite key".into())
        );
    }

    /// `pipeline_texture`'s texel arithmetic: `uv` 0 to 1 spans the sprite's rect once, the far
    /// edge and every repeat (negative too) land back inside it, never on a neighbour's texel.
    #[test]
    fn the_repeat_picks_integer_texels_inside_the_rect_for_any_uv() {
        // A 16 x 16 sprite at texel (32, 16) of a 64 x 64 atlas.
        let rect = [0.5, 0.25, 0.75, 0.5];
        let at = |u: f32, v: f32| repeat_texel([u, v], rect, [64, 64]);
        assert_eq!(at(0.0, 0.0), [32, 16], "the near corner");
        assert_eq!(at(0.5, 0.5), [40, 24]);
        assert_eq!(
            at(0.999_999, 0.999_999),
            [47, 31],
            "just inside the far edge"
        );
        assert_eq!(at(1.0, 1.0), [32, 16], "the far edge repeats to the start");
        assert_eq!(at(2.5, 3.0625), [40, 17], "repeated");
        assert_eq!(
            at(-0.0625, -0.25),
            [47, 28],
            "negative wraps from the far side"
        );
        assert_eq!(at(-1.0, -2.0), [32, 16]);
        // So small a negative that its fraction rounds to 1.0 still stays inside.
        assert_eq!(at(-1.0e-9, -1.0e-9), [47, 31]);
        assert_eq!(at(-1000.5, 1000.75), [40, 28]);
        // The 2x1 atlas's right half: always its one texel.
        for u in [0.0, 0.25, 0.999, 1.0, -0.5, 7.75] {
            assert_eq!(
                repeat_texel([u, u], [0.5, 0.0, 1.0, 1.0], [2, 1]),
                [1, 0],
                "{u}"
            );
        }
        // The left half: never the right's.
        for u in [0.0, 0.999, -0.001, 3.5] {
            assert_eq!(
                repeat_texel([u, 0.0], [0.0, 0.0, 0.5, 1.0], [2, 1]),
                [0, 0],
                "{u}"
            );
        }
    }

    #[test]
    fn over_cap_shaders_are_refused() {
        // Exceed MAX_EXPRESSIONS: each `x = x + 1.0;` emits several naga expressions.
        let mut big = String::from(
            "fn pipeline_fragment(input: PipelineInput) -> vec4<f32> {\n    var x = input.color.r;\n",
        );
        for _ in 0..horizon_shader_api::check::MAX_EXPRESSIONS / 2 {
            big.push_str("    x = x + 1.0;\n");
        }
        big.push_str("    return vec4<f32>(x, input.color.gba);\n}\n");
        let err = compose(&big).unwrap_err();
        assert!(
            err.contains("expressions")
                && err.contains(&horizon_shader_api::check::MAX_EXPRESSIONS.to_string()),
            "{err}"
        );

        // Exceed MAX_TEXTURE_READS (64): 65 direct texture samples on the pipeline's texture.
        let mut many_reads = String::from(
            "fn pipeline_fragment(input: PipelineInput) -> vec4<f32> {\n    var acc = vec4<f32>(0.0);\n",
        );
        for _ in 0..=horizon_shader_api::check::MAX_TEXTURE_READS {
            many_reads.push_str(
                "    acc += textureSample(horizon_pipeline_texture, horizon_pipeline_sampler, input.uv);\n",
            );
        }
        many_reads.push_str("    return acc;\n}\n");
        let err = compose_with(&many_reads, true).unwrap_err();
        assert!(
            err.contains("texture reads")
                && err.contains(&horizon_shader_api::check::MAX_TEXTURE_READS.to_string()),
            "{err}"
        );
    }

    #[test]
    fn semantic_refusals_report_the_files_own_line() {
        let view = "// header\nfn pipeline_fragment(input: PipelineInput) -> vec4<f32> {\n    return horizon_pipeline_view * input.color;\n}\n";
        let err = compose(view).unwrap_err();
        assert!(
            err.starts_with("line 3:") && err.contains("horizon_pipeline_view"),
            "{err}"
        );

        let ov = "// header\n\noverride strength: f32 = 1.0;\nfn pipeline_fragment(input: PipelineInput) -> vec4<f32> {\n    return input.color * strength;\n}\n";
        let err = compose(ov).unwrap_err();
        assert!(
            err.starts_with("line 3:") && err.contains("override"),
            "{err}"
        );

        let sig = "// header\nfn pipeline_fragment(uv: vec2<f32>) -> vec4<f32> {\n    return vec4<f32>(1.0);\n}\n";
        let err = compose(sig).unwrap_err();
        assert!(
            err.starts_with("line 2:") && err.contains("another signature"),
            "{err}"
        );

        let binding = "// header\n@group(0) @binding(2) var<uniform> mine: vec4<f32>;\nfn pipeline_fragment(input: PipelineInput) -> vec4<f32> {\n    return input.color * mine;\n}\n";
        let err = compose(binding).unwrap_err();
        assert!(
            err.starts_with("line 2:") && err.contains("declares a binding"),
            "{err}"
        );

        let entry = format!(
            "{GLOW}\n@fragment fn mine() -> @location(0) vec4<f32> {{\n    return vec4<f32>(1.0);\n}}\n"
        );
        let err = compose(&entry).unwrap_err();
        assert!(
            err.starts_with("line 6:") && err.contains("declares an entry point"),
            "{err}"
        );
    }

    #[test]
    fn backend_writer_panics_are_contained_as_refusals() {
        let err = contain_backend_translation(|| panic!("simulated backend ICE"))
            .expect_err("panic should produce a refusal message");
        assert!(
            err.contains("translator panicked") && err.contains("simulated backend ICE"),
            "{err}"
        );
    }
}
