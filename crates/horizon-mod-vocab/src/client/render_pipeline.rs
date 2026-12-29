//! Render pipelines a client mod registers as plain data, and the quads it draws with them.
use crate::{Identifier, WorldDepth};

/// A pipeline registered by `Hooks::register_render_pipelines`: a fragment shader from the
/// mod's assets and the fixed state it draws with. This is a restricted form: the mod supplies
/// the fragment stage and the host fixes the rest. Vanilla requires a vertex shader; this API
/// fixes it. The engine builds every GPU object.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct RenderPipeline {
    owner: String,
    /// The pipeline's own name (`mymod:glow`), in a namespace the mod owns.
    pub id: Identifier,
    /// The fragment shader (`mymod:glow` is `assets/mymod/shaders/pipeline/glow.wgsl`), as the
    /// mod's assets or a resource pack supply it.
    pub fragment: Identifier,
    /// What the pipeline's draws are made of.
    pub vertex_format: PipelineVertexFormat,
    /// How the shader's result joins the frame.
    pub blend: PipelineBlend,
    /// Whether nearer world surfaces hide the draw. No pipeline writes depth.
    pub depth: WorldDepth,
    /// Whether a resource load may go on without this pipeline (NeoForge's
    /// `registerOptionalPipeline`). A required pipeline (NeoForge's `registerPipeline`, the
    /// default) that a load cannot build fails the load: the game does not start, and a reload
    /// fails and keeps the previous resources. An optional one is logged once by id and resolves
    /// to [`RenderPipelineError::Invalid`] while the other pipelines draw.
    pub optional: bool,
    /// What the shader samples with `pipeline_texture(uv)`, if anything ([`Self::textured`]).
    /// `None`, the default, binds no texture: the shader reads only its input and `frame`.
    pub texture: Option<PipelineTexture>,
    /// Stencil state, for a pipeline that reads or writes the main target's stencil
    /// ([`Self::with_stencil`]). `None`, the default, leaves the stencil alone. A pipeline that
    /// has it is refused unless a mod asked for stencil ([`crate::MainTargetRequest::Stencil`]).
    pub stencil: Option<PipelineStencil>,
    /// What the pipeline's vertices make (the mode of vanilla's `withVertexFormat`), where a
    /// draw takes the pipeline's own mode: GUI draws with
    /// [`use_pipeline_draw_mode_for_gui`](Self::use_pipeline_draw_mode_for_gui) set. World
    /// draws ([`crate::WorldDrawContext::pipeline_quads`]) are quads whatever it says.
    pub draw_mode: PipelineDrawMode,
    /// Whether GUI draws ([`crate::DrawContext::pipeline_vertices`]) take
    /// [`draw_mode`](Self::draw_mode) (Fabric's `FabricRenderPipeline.usePipelineDrawModeForGui`).
    /// False, the default, groups their vertices as quads, as vanilla's `GuiRenderer` draws
    /// every GUI element.
    pub use_pipeline_draw_mode_for_gui: bool,
}
impl RenderPipeline {
    /// Describe a required pipeline that draws [`PipelineVertexFormat::PositionTexColor`]
    /// geometry.
    pub fn new(
        id: Identifier,
        fragment: Identifier,
        blend: PipelineBlend,
        depth: WorldDepth,
    ) -> Self {
        Self {
            owner: String::new(),
            id,
            fragment,
            vertex_format: PipelineVertexFormat::PositionTexColor,
            blend,
            depth,
            optional: false,
            texture: None,
            stencil: None,
            draw_mode: PipelineDrawMode::Quads,
            use_pipeline_draw_mode_for_gui: false,
        }
    }
    /// The owning mod, assigned by the host after registration.
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// Let a resource load that cannot build this pipeline go on without it (NeoForge's
    /// `registerOptionalPipeline`).
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }

    /// Draw with stencil state: the pipeline tests against and writes the main target's stencil
    /// as `stencil` says. It needs [`crate::MainTargetRequest::Stencil`]; a load refuses the
    /// pipeline, naming it, when no mod asked or the device has no stencil format.
    pub fn with_stencil(mut self, stencil: PipelineStencil) -> Self {
        self.stencil = Some(stencil);
        self
    }

    /// Let the shader sample `texture` with `pipeline_texture(uv)` (vanilla's `Sampler0`, as
    /// `RenderPipeline.withSampler` declares it). A texture the load refuses
    /// ([`PipelineTextureError`]) refuses the pipeline as a missing shader does: a required one
    /// fails the load, an optional one is logged with the named cause and resolves to
    /// [`RenderPipelineError::Invalid`].
    pub fn textured(mut self, texture: PipelineTexture) -> Self {
        self.texture = Some(texture);
        self
    }

    /// Make the pipeline's vertices `mode` ([`draw_mode`](Self::draw_mode)).
    pub fn with_draw_mode(mut self, mode: PipelineDrawMode) -> Self {
        self.draw_mode = mode;
        self
    }

    /// Fabric's `FabricRenderPipeline.Builder.withUsePipelineDrawModeForGui`: whether GUI draws
    /// take the pipeline's [`draw_mode`](Self::draw_mode). `false` is
    /// `withoutUsePipelineDrawModeForGui`, which with no snippet to inherit from is the default.
    pub fn with_use_pipeline_draw_mode_for_gui(mut self, use_it: bool) -> Self {
        self.use_pipeline_draw_mode_for_gui = use_it;
        self
    }

    /// What a GUI draw with this pipeline groups its vertices into: its
    /// [`draw_mode`](Self::draw_mode) when it
    /// [uses it for the GUI](Self::use_pipeline_draw_mode_for_gui), otherwise quads.
    pub fn gui_draw_mode(&self) -> PipelineDrawMode {
        if self.use_pipeline_draw_mode_for_gui {
            self.draw_mode
        } else {
            PipelineDrawMode::Quads
        }
    }
}

/// What a pipeline's vertices make ([`RenderPipeline::draw_mode`]), from vanilla's
/// `VertexFormat.Mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum PipelineDrawMode {
    /// Four vertices a quad, corners in order round it (`QUADS`).
    Quads,
    /// Three vertices a triangle (`TRIANGLES`).
    Triangles,
    /// Two vertices a line one pixel wide (`DEBUG_LINES`).
    Lines,
}
impl PipelineDrawMode {
    /// How many vertices make one of its shapes.
    pub fn vertices(self) -> usize {
        match self {
            Self::Quads => 4,
            Self::Triangles => 3,
            Self::Lines => 2,
        }
    }
}

/// A vertex of a GUI draw with a mod pipeline ([`crate::DrawContext::pipeline_vertices`]).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct GuiPipelineVertex {
    /// Where it is in GUI pixels; the shader's `input.position` is `(x, y, 0)`.
    pub pos: [f32; 2],
    /// Its texture coordinate, handed to the shader as given.
    pub uv: [f32; 2],
    /// Packed 0xAARRGGBB colour in vanilla's space; the shader reads it as linear light.
    pub color: u32,
}
impl GuiPipelineVertex {
    /// Describe a vertex; the draw context validates it when drawing.
    pub fn new(pos: [f32; 2], uv: [f32; 2], color: u32) -> Self {
        Self { pos, uv, color }
    }
}

/// The stencil state of a pipeline ([`RenderPipeline::with_stencil`]): a fragment passes when
/// `reference` compares as `compare` against the stored value; the operations run on a stencil
/// failure, a depth failure and a pass. All 8 stencil bits are read and written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct PipelineStencil {
    /// The value compared against the stored stencil, and written by [`StencilOp::Replace`].
    pub reference: u8,
    /// How `reference` compares with the stored value.
    pub compare: StencilCompare,
    /// What happens to the stored value when the stencil comparison fails.
    pub fail_op: StencilOp,
    /// What happens when the stencil comparison passes and the depth test fails.
    pub depth_fail_op: StencilOp,
    /// What happens when both pass.
    pub pass_op: StencilOp,
}
impl PipelineStencil {
    /// Pass where the stencil equals `reference`, leaving it unchanged (a mask test).
    pub fn test_equal(reference: u8) -> Self {
        Self::new(
            reference,
            StencilCompare::Equal,
            StencilOp::Keep,
            StencilOp::Keep,
            StencilOp::Keep,
        )
    }
    /// Always pass and write `reference` where the fragment passes depth (a mask write).
    pub fn write(reference: u8) -> Self {
        Self::new(
            reference,
            StencilCompare::Always,
            StencilOp::Keep,
            StencilOp::Keep,
            StencilOp::Replace,
        )
    }
    /// Describe stencil state from its five parts.
    pub fn new(
        reference: u8,
        compare: StencilCompare,
        fail_op: StencilOp,
        depth_fail_op: StencilOp,
        pass_op: StencilOp,
    ) -> Self {
        Self {
            reference,
            compare,
            fail_op,
            depth_fail_op,
            pass_op,
        }
    }
}

/// How a stencil reference compares with the stored value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum StencilCompare {
    /// Never passes.
    Never,
    /// Passes when the reference is less than the stored value.
    Less,
    /// Passes when they are equal.
    Equal,
    /// Passes when the reference is less than or equal to the stored value.
    LessEqual,
    /// Passes when the reference is greater than the stored value.
    Greater,
    /// Passes when they differ.
    NotEqual,
    /// Passes when the reference is greater than or equal to the stored value.
    GreaterEqual,
    /// Always passes.
    Always,
}

/// What a stencil operation does to the stored value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum StencilOp {
    /// Leave the stored value.
    Keep,
    /// Set it to 0.
    Zero,
    /// Set it to the reference.
    Replace,
    /// Flip every bit.
    Invert,
    /// Add 1, stopping at 255.
    IncrementClamp,
    /// Subtract 1, stopping at 0.
    DecrementClamp,
    /// Add 1, wrapping 255 to 0.
    IncrementWrap,
    /// Subtract 1, wrapping 0 to 255.
    DecrementWrap,
}

/// A texture a pipeline's shader samples ([`RenderPipeline::textured`]): a rectangle of the atlas
/// the host binds, unless a draw names another
/// ([`crate::WorldDrawContext::pipeline_quads_textured`]). `pipeline_texture(uv)` maps `fract(uv)`
/// into that rectangle and loads one texel by integer coordinates at mip level 0 (nearest, no
/// filtering, so no neighbouring sprite's texel enters): `uv` 0 to 1 spans it once and beyond
/// that it repeats. It returns linear light (the mod render colour rule) with the texel's alpha.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum PipelineTexture {
    /// A sprite of the game's block or item atlas, by its texture id: `powah:block/energy_charge`
    /// is `assets/powah/textures/block/energy_charge.png` as the `minecraft:blocks` atlas holds
    /// it, `minecraft:item/diamond` an item sprite. An animated sprite animates. A sprite in
    /// neither atlas refuses the pipeline ([`PipelineTextureError::NoSuchSprite`]). A texture
    /// file of the mod's own, packed into the runtime atlas's slot pool (arismoko/horizon#4438) and drawn the
    /// same way, follows once that pool exists.
    Sprite(Identifier),
}

/// Why a pipeline's texture was refused: the named cause its refusal is logged with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum PipelineTextureError {
    /// No sprite of that id in the block or item atlas.
    NoSuchSprite,
    /// No texture file of that id in the mod's assets or a resource pack.
    NoSuchTextureFile,
    /// The id names a file (a `textures/` path or a `.png` name), not a sprite key.
    NotASpriteKey,
    /// A texture file over the pool's cap of 1024 x 1024 pixels.
    OverCap,
    /// A texture file that isn't an image the game can decode.
    Undecodable,
    /// No free atlas slot, or over the mod's image budget.
    NoSlot,
}

impl std::fmt::Display for PipelineTextureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoSuchSprite => "no such sprite in the block or item atlas",
            Self::NoSuchTextureFile => "no such texture file",
            Self::NotASpriteKey => "the id names a file, not a sprite key",
            Self::OverCap => "the texture file is over 1024 x 1024 pixels",
            Self::Undecodable => "the texture file cannot be decoded",
            Self::NoSlot => "no free atlas slot, or over the mod's image budget",
        })
    }
}

impl std::error::Error for PipelineTextureError {}

/// The vertex data a pipeline's draws carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum PipelineVertexFormat {
    /// A position, a texture coordinate and a colour: what [`PipelineQuad`] gives.
    PositionTexColor,
}

/// How a pipeline's fragments join the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum PipelineBlend {
    /// Laid over the frame by the fragment's alpha, as [`crate::WorldQuad`] is.
    Translucent,
    /// Added to the frame, scaled by the fragment's alpha.
    Additive,
}

/// A registered pipeline as the current resources built it, resolved through
/// [`crate::RenderAssets::render_pipeline`]. Retain it between frames; resolve it again after a
/// successful resource reload.
// no wire: decoding from_parts rejects generation zero (an unpublished pipeline handle).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
// exhaustive: private fields; only the engine resolves pipeline handles
pub struct RenderPipelineRef(pub(crate) u64, pub(crate) u32);

impl RenderPipelineRef {
    pub(crate) fn from_parts(generation: u64, slot: u32) -> Result<Self, &'static str> {
        if generation == 0 {
            return Err("unpublished pipeline generation");
        }
        Ok(Self(generation, slot))
    }
}

/// Why a pipeline could not be resolved or drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum RenderPipelineError {
    /// No mod registered a pipeline of this id.
    Unknown,
    /// The pipeline is registered, but the current resources give it no usable shader. The log
    /// names the pipeline and the reason.
    Invalid,
    /// A successful resource reload superseded the handle's generation.
    Stale,
}

/// A two-sided quad drawn by a mod pipeline. Corners run top left, bottom left, bottom right,
/// top right as seen from the front.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct PipelineQuad {
    /// Four world-space corners in blocks, before camera subtraction.
    pub corners: [[f64; 3]; 4],
    /// Each corner's texture coordinate, handed to the shader as given.
    pub uv: [[f32; 2]; 4],
    /// Packed 0xAARRGGBB colour in vanilla's space; the shader reads it as linear light.
    pub color: u32,
}
impl PipelineQuad {
    /// Describe a quad; the draw context validates it when submitting the batch.
    pub fn new(corners: [[f64; 3]; 4], uv: [[f32; 2]; 4], color: u32) -> Self {
        Self { corners, uv, color }
    }
    /// A quad whose texture coordinates span 0 to 1: (0, 0) at the top left corner and (1, 1)
    /// at the bottom right.
    pub fn spanning(corners: [[f64; 3]; 4], color: u32) -> Self {
        Self::new(
            corners,
            [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
            color,
        )
    }
}

/// Why a whole pipeline batch was refused; nothing from that batch was appended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum PipelineDrawError {
    /// The handle is stale, or names no usable pipeline.
    Pipeline(RenderPipelineError),
    /// A coordinate is not finite, or a camera-relative coordinate overflows f32.
    NonFinite,
    /// The batch would exceed this view's quad capacity, which pipeline quads share with
    /// [`crate::WorldDrawContext::quads`].
    CapacityExceeded,
    /// A GUI draw's vertex count is not a whole number of the pipeline's GUI shapes
    /// ([`RenderPipeline::gui_draw_mode`]).
    IncompleteShape,
}

/// What `owner` added to `pipelines` in `register_render_pipelines`, checked as it returns: a
/// pipeline outside the mod's namespaces or whose id an earlier registration took is logged
/// with the mod and dropped.
pub(crate) fn validate_render_pipelines(
    owner: &str,
    previous: &[RenderPipeline],
    pipelines: &mut Vec<RenderPipeline>,
) {
    validate_in(owner, previous, pipelines, &|namespace| {
        crate::parts::owns_namespace(owner, namespace)
    });
}

fn validate_in(
    owner: &str,
    previous: &[RenderPipeline],
    pipelines: &mut Vec<RenderPipeline>,
    owns: &dyn Fn(&str) -> bool,
) {
    let added = pipelines.split_off(previous.len().min(pipelines.len()));
    for mut pipeline in added {
        let refusal = if !owns(pipeline.id.namespace()) {
            Some("its id is outside the mod's namespaces")
        } else if pipelines.iter().any(|kept| kept.id == pipeline.id) {
            Some("an earlier registration has that id")
        } else {
            None
        };
        match refusal {
            Some(reason) => log::warn!(
                "register_render_pipelines: mod {owner}: pipeline {} refused: {reason}",
                pipeline.id
            ),
            None => {
                pipeline.owner = owner.to_owned();
                pipelines.push(pipeline);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pipeline(id: &str) -> RenderPipeline {
        let id = Identifier::parse(id).unwrap();
        RenderPipeline::new(
            id.clone(),
            id,
            PipelineBlend::Translucent,
            WorldDepth::Tested,
        )
    }
    fn ids(pipelines: &[RenderPipeline]) -> Vec<String> {
        pipelines.iter().map(|p| p.id.to_string()).collect()
    }

    #[test]
    fn a_mod_keeps_only_new_pipelines_in_its_own_namespace() {
        let previous = vec![pipeline("other:glow")];
        let mut pipelines = previous.clone();
        pipelines.extend([
            pipeline("mine:glow"),
            pipeline("other:beam"),
            pipeline("mine:glow"),
            pipeline("mine:beam"),
        ]);
        validate_in("owning_mod", &previous, &mut pipelines, &|namespace| {
            namespace == "mine"
        });
        assert_eq!(ids(&pipelines), ["other:glow", "mine:glow", "mine:beam"]);
        assert_eq!(pipelines[1].owner(), "owning_mod");
    }

    #[test]
    fn gui_draws_are_quads_unless_the_pipeline_uses_its_draw_mode_for_the_gui() {
        let lines = pipeline("mine:lines").with_draw_mode(PipelineDrawMode::Lines);
        assert_eq!(pipeline("mine:plain").draw_mode, PipelineDrawMode::Quads);
        assert_eq!(lines.gui_draw_mode(), PipelineDrawMode::Quads);
        let lines = lines.with_use_pipeline_draw_mode_for_gui(true);
        assert_eq!(lines.gui_draw_mode(), PipelineDrawMode::Lines);
        assert_eq!(lines.gui_draw_mode().vertices(), 2);
        let lines = lines.with_use_pipeline_draw_mode_for_gui(false);
        assert_eq!(lines.gui_draw_mode(), PipelineDrawMode::Quads);
    }

    #[test]
    fn a_mod_cannot_take_an_id_registered_before_it() {
        let previous = vec![pipeline("shared:glow")];
        let mut pipelines = previous.clone();
        pipelines.push(pipeline("shared:glow"));
        validate_in("late", &previous, &mut pipelines, &|_| true);
        assert_eq!(pipelines, previous);
    }

    #[test]
    fn a_mod_can_register_more_than_vanillas_pipeline_count() {
        let mut pipelines: Vec<_> = (0..131).map(|i| pipeline(&format!("mine:p{i}"))).collect();
        validate_in("mine", &[], &mut pipelines, &|_| true);
        assert_eq!(pipelines.len(), 131);
        assert_eq!(pipelines.last().unwrap().id.to_string(), "mine:p130");

        let previous = pipelines.clone();
        pipelines.push(pipeline("next:glow"));
        validate_in("next", &previous, &mut pipelines, &|_| true);
        assert_eq!(pipelines.len(), 132);
    }
}
