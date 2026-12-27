//! Terrain sections as mods change them while they come in (`Hooks::terrain_sections`): what
//! each answer changes, and the pipelines that draw it.
//!
//! A frame with a changed section draws the terrain from the CPU's section lists through copies
//! of the terrain pipelines whose instances also carry a transform, a visibility and a colour.
//! Their shader is terrain.wgsl with a few lines replaced ([`shader`]), so the stock one stays as it
//! is. Where another program shades the terrain (a shader pack, improved transparency), the
//! instance the stock pipelines read carries the visibility and the translation alone.
use super::section_fade::{section_instance, section_visibility};
use super::{Renderer, SectionKey, SolidPipeline, TERRAIN_ATTRIBUTES, world_views};
use crate::fast_hash::FxHashMap;
use std::time::Instant;

/// What a mod changes of a section that is coming in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionLook {
    /// How much of it shows, at any distance; none leaves vanilla's.
    pub visibility: Option<f32>,
    /// The colour it comes out of (`0xRRGGBB`); none is the fog's.
    pub mix: Option<u32>,
    /// A row-major 3x4 matrix in blocks from the section's origin.
    pub transform: [f32; 12],
}

impl SectionLook {
    /// The instance the stock terrain pipelines draw it with, `vanilla` its own visibility.
    pub(super) fn instance(&self, origin: [f32; 3], fade: u32, vanilla: f32) -> [f32; 4] {
        let moved = std::array::from_fn(|axis| origin[axis] + self.transform[axis * 4 + 3]);
        section_instance(moved, fade, self.visibility.unwrap_or(vanilla))
    }
}

/// A section still coming in, for the mods to answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YoungSection {
    pub key: SectionKey,
    /// Its lowest corner, in blocks.
    pub origin: [i32; 3],
    /// Seconds since its first upload.
    pub age: f32,
    /// Vanilla's visibility now.
    pub visibility: f32,
}

/// The sections still coming in, with the mods' last answers. `looks` is none until a mod asks.
#[derive(Default)]
pub(super) struct Young {
    looks: Option<FxHashMap<SectionKey, Option<SectionLook>>>,
    changed: bool,
}

impl Young {
    /// A section was uploaded for the first time.
    pub(super) fn uploaded(&mut self, key: SectionKey) {
        if let Some(looks) = &mut self.looks {
            looks.insert(key, None);
        }
    }
    /// Whether any section draws otherwise than vanilla's.
    pub(super) fn changed(&self) -> bool {
        self.changed
    }
    pub(super) fn look(&self, key: SectionKey) -> Option<&SectionLook> {
        self.looks.as_ref()?.get(&key)?.as_ref()
    }
    /// The sections to ask about, those gone since (not in `uploaded`) left out.
    fn ask(
        &mut self,
        uploaded: &FxHashMap<SectionKey, Instant>,
        fade_ms: u64,
        min_y: i32,
        now: Instant,
    ) -> Vec<YoungSection> {
        let looks = self.looks.get_or_insert_default();
        looks.retain(|key, _| uploaded.contains_key(key));
        looks
            .keys()
            .map(|&key| YoungSection {
                key,
                origin: [key.0 * 16, min_y + key.1 * 16, key.2 * 16],
                age: now.saturating_duration_since(uploaded[&key]).as_secs_f32(),
                visibility: section_visibility(uploaded.get(&key), fade_ms, now),
            })
            .collect()
    }
    /// The answers: a section's look, and whether it is done.
    fn answer(&mut self, answers: impl Iterator<Item = (SectionKey, Option<SectionLook>, bool)>) {
        let looks = self.looks.get_or_insert_default();
        self.changed = false;
        for (key, look, done) in answers {
            if done {
                looks.remove(&key);
            } else {
                looks.insert(key, look);
                self.changed |= look.is_some();
            }
        }
    }
}

/// One section's instance for [`Pipelines`]: the stock one, then the rows of its transform, then
/// its colour (`0xFFRRGGBB`, 0 for the fog's) and its visibility (below 0 for vanilla's).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Instance {
    stock: [f32; 4],
    rows: [f32; 12],
    look: [u32; 4],
}

/// How many stock instances one [`Instance`] takes in the instance buffer.
pub(super) const INSTANCE_UNITS: u64 = (std::mem::size_of::<Instance>() / 16) as u64;

impl Instance {
    pub(super) fn new(stock: [f32; 4], look: Option<&SectionLook>) -> Self {
        let visibility = look.and_then(|l| l.visibility).unwrap_or(-1.0);
        let mix = look.and_then(|l| l.mix);
        Self {
            stock,
            rows: look.map_or(mod_api::TerrainSection::IN_PLACE, |l| l.transform),
            look: [
                mix.map_or(0, |rgb| 0xFF00_0000 | rgb),
                visibility.to_bits(),
                0,
                0,
            ],
        }
    }
}

/// What the shader's copy adds to terrain.wgsl.
const ADDED: &str = "
// A section's instance past the stock one, set by the vertex entry points.
struct HorizonSection { x: vec4<f32>, y: vec4<f32>, z: vec4<f32>, look: vec4<u32> }
var<private> horizon_section: HorizonSection;
// Its `look`, in the fragment stage.
var<private> horizon_look: vec4<u32>;
fn horizon_position(position: vec3<f32>, origin: vec3<f32>) -> vec3<f32> {
    let p = vec4(position, 1.0);
    return origin + vec3(dot(horizon_section.x, p), dot(horizon_section.y, p),
        dot(horizon_section.z, p));
}
fn horizon_visibility(vanilla: f32) -> f32 {
    let given = bitcast<f32>(horizon_section.look.y);
    return select(given, vanilla, given < 0.0);
}
fn horizon_fade(in: TerrainOut, color: vec4<f32>) -> vec4<f32> {
    var out_of = globals.fog_color.rgb;
    if horizon_look.x != 0u { out_of = unpack4x8unorm(horizon_look.x).bgr; }
    return vec4(mix(out_of, color.rgb, in.visibility), color.a);
}
";

/// terrain.wgsl's lines that [`shader`] replaces: how often each is there, and what takes its
/// place.
const REPLACED: [(&str, usize, &str); 6] = [
    (
        "@location(5) origin: vec4<f32>) -> TerrainWire {",
        6,
        "@location(5) origin: vec4<f32>, @location(6) horizon_x: vec4<f32>,
    @location(7) horizon_y: vec4<f32>, @location(8) horizon_z: vec4<f32>,
    @location(9) horizon_look: vec4<u32>) -> TerrainWire {
    horizon_section = HorizonSection(horizon_x, horizon_y, horizon_z, horizon_look);",
    ),
    (
        "let pos = position + origin;",
        1,
        "let pos = horizon_position(position, origin);",
    ),
    (
        "@location(4) @interpolate(flat) e: vec4<u32>,",
        1,
        "@location(4) @interpolate(flat) e: vec4<u32>,
    @location(5) @interpolate(flat) f: vec4<u32>,",
    ),
    (
        "w.b = vec4(o.local, o.visibility);",
        1,
        "w.b = vec4(o.local, horizon_visibility(o.visibility));
    w.f = horizon_section.look;",
    ),
    (
        "o.emissive_layer = w.e.w;",
        1,
        "o.emissive_layer = w.e.w;
    horizon_look = w.f;",
    ),
    (
        "color = mix(globals.fog_color * vec4(1.0, 1.0, 1.0, color.a), color, in.visibility);",
        3,
        "color = horizon_fade(in, color);",
    ),
];

/// The terrain shader whose sections carry an [`Instance`].
fn shader() -> String {
    let mut source = super::terrain_shader();
    for (line, count, new) in REPLACED {
        debug_assert_eq!(source.matches(line).count(), count, "{line}");
        source = source.replace(line, new);
    }
    source + ADDED
}

/// The terrain pipelines that read an [`Instance`], for the CPU's section lists.
pub(super) struct Pipelines {
    pub(super) solid: SolidPipeline,
    pub(super) translucent: wgpu::RenderPipeline,
    pub(super) flipped: world_views::Flipped,
}

impl Pipelines {
    fn new(r: &Renderer) -> Result<Self, String> {
        let device = &r.device;
        // A backend may turn the shader down where it takes the stock one: the sections then
        // draw through that.
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Mod terrain"),
            source: wgpu::ShaderSource::Wgsl(shader().into()),
        });
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Mod terrain"),
                bind_group_layouts: groups,
                ..Default::default()
            })
        };
        let plain = layout(&[Some(&r.terrain_layout)]);
        let pulled = r
            .flat
            .as_ref()
            .map(|f| layout(&[Some(&r.terrain_layout), Some(&f.draw_layout)]));
        let attributes = wgpu::vertex_attr_array![5=>Float32x4,6=>Float32x4,7=>Float32x4,8=>Float32x4,9=>Uint32x4];
        let vertices = Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<super::TerrainVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &TERRAIN_ATTRIBUTES,
        });
        let instances = Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &attributes,
        });
        let frame = &r.output.frame;
        // As the stock pipelines: the solid ones read the arena page themselves where flat
        // draws' page groups are, the translucent one only where that one does.
        let build = |fragment: &str, pulls: bool, hdr: bool, cull, blend, samples| {
            let (layout, vertex, buffers) = match &pulled {
                Some(layout) if pulls => (layout, "vs_section", [None, instances.clone()]),
                _ => (&plain, "vs_terrain", [vertices.clone(), instances.clone()]),
            };
            let mut constants = vec![
                ("SPRITE_ARRAYS", r.terrain_sprites[0]),
                ("SPRITE_SPLIT", r.terrain_sprites[1]),
            ];
            if !hdr {
                constants.push(("HDR_LIGHTING", 0.0));
            }
            constants.extend(super::linear_blend::frame_constants(
                frame.format,
                frame.linear_light,
            ));
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Mod terrain"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(cull),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::main_target::format(),
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: super::msaa::state(samples),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &constants,
                        ..Default::default()
                    },
                    targets: &[Some(wgpu::ColorTargetState {
                        format: frame.format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let solid = |cull| {
            let pair = |fragment, samples| SolidPipeline {
                plain: build(fragment, true, false, cull, None, samples),
                hdr: r
                    .output
                    .hdr_frame_supported
                    .then(|| build(fragment, true, true, cull, None, samples)),
                msaa: None,
            };
            SolidPipeline {
                msaa: (r.msaa.built() && cull == wgpu::Face::Back)
                    .then(|| Box::new(pair("fs_solid_msaa", super::msaa::SAMPLES))),
                ..pair("fs_solid", 1)
            }
        };
        let translucent = |cull, pulls| {
            let blend = Some(wgpu::BlendState::ALPHA_BLENDING);
            build("fs_translucent", pulls, true, cull, blend, 1)
        };
        let built = Self {
            solid: solid(wgpu::Face::Back),
            translucent: translucent(wgpu::Face::Back, r.translucent_pulled()),
            flipped: world_views::Flipped {
                solid: solid(wgpu::Face::Front),
                translucent: translucent(wgpu::Face::Front, false),
            },
        };
        let internal = pollster::block_on(internal.pop());
        let validation = pollster::block_on(validation.pop());
        match internal.or(validation) {
            None => Ok(built),
            Some(error) => Err(error.to_string()),
        }
    }
}

/// What a renderer keeps for the mods' changes to its terrain.
#[derive(Default)]
pub(super) struct ModTerrain {
    pub(super) young: Young,
    /// Built with the first question to the mods; the inner none is a device that refused them.
    pipelines: Option<Option<Pipelines>>,
    /// This frame's terrain draws through them.
    pub(super) on: bool,
}

impl ModTerrain {
    pub(super) fn built(&self) -> bool {
        matches!(self.pipelines, Some(Some(_)))
    }
    /// This frame's pipelines; none where the stock ones draw.
    pub(super) fn pipelines(&self) -> Option<&Pipelines> {
        self.pipelines.as_ref()?.as_ref().filter(|_| self.on)
    }
}

impl Renderer {
    /// The sections still coming in, for the mods to change with [`Self::set_section_looks`]
    /// before the frame is drawn. The first call begins to keep them: without one no section is.
    pub fn young_sections(&mut self, fade_seconds: f32) -> Vec<YoungSection> {
        // A frame export has every new section whole at once.
        if self.frame_export.is_some() {
            self.mod_terrain.young = Young::default();
            return Vec::new();
        }
        if self.mod_terrain.pipelines.is_none() {
            let built = Pipelines::new(self);
            if let Err(error) = &built {
                log::warn!(
                    "Horizon: sections mods change draw without their colour, turn or scale: {error}"
                );
            }
            self.mod_terrain.pipelines = Some(built.ok());
        }
        let fade_ms = self.chunk_fade_millis(fade_seconds);
        self.mod_terrain.young.ask(
            &self.section_uploaded,
            fade_ms,
            self.layout.min_y(),
            Instant::now(),
        )
    }
    /// The mods' answers: a section's look (none for vanilla's), and whether it is done.
    pub fn set_section_looks(
        &mut self,
        answers: impl Iterator<Item = (SectionKey, Option<SectionLook>, bool)>,
    ) {
        self.mod_terrain.young.answer(answers);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// The copy of the terrain shader compiles, with every line it replaces where terrain.wgsl
    /// has it and none of them left.
    #[test]
    fn the_shader_validates() {
        let stock = super::super::terrain_shader();
        for (line, count, _) in REPLACED {
            assert_eq!(stock.matches(line).count(), count, "{line}");
        }
        let source = shader();
        assert!(!source.contains("let pos = position + origin;"));
        let module = naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{e}"));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{e:?}"));
    }

    const LOOK: SectionLook = SectionLook {
        visibility: Some(0.25),
        mix: Some(0x11_2233),
        transform: [2.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -8.0, 0.0, 0.0, 1.0, 0.5],
    };

    /// The stock pipelines get a changed section's visibility and translation, in place of
    /// vanilla's; the copies get the stock instance, the whole transform and the colour.
    #[test]
    fn a_look_is_in_both_instances() {
        let origin = [16.0, 32.0, -48.0];
        assert_eq!(
            LOOK.instance(origin, 0, 0.75),
            section_instance([17.0, 24.0, -47.5], 0, 0.25)
        );
        let moved = SectionLook {
            visibility: None,
            ..LOOK
        };
        assert_eq!(
            moved.instance(origin, 0, 0.75),
            section_instance([17.0, 24.0, -47.5], 0, 0.75)
        );
        assert_eq!((std::mem::size_of::<Instance>(), INSTANCE_UNITS), (80, 5));
        let stock = section_instance(origin, 0, 0.75);
        let given = Instance::new(stock, Some(&LOOK));
        assert_eq!((given.stock, given.rows), (stock, LOOK.transform));
        assert_eq!(given.look, [0xFF11_2233, 0.25_f32.to_bits(), 0, 0]);
        let whole = Instance::new(stock, None);
        assert_eq!(whole.look, [0, (-1.0_f32).to_bits(), 0, 0]);
        assert_eq!(whole.rows, mod_api::TerrainSection::IN_PLACE);
    }

    /// Nothing is kept before a mod asks. Then a section is asked about from its first upload
    /// until it is done or gone, with vanilla's visibility: half at 375 of the default 750 ms.
    #[test]
    fn sections_are_asked_about_until_done() {
        let start = Instant::now();
        let (a, b) = ((1, 4, -2), (0, 0, 0));
        let mut uploaded = FxHashMap::default();
        let mut young = Young::default();
        young.uploaded(a);
        assert!(young.looks.is_none());
        assert!(young.ask(&uploaded, 750, -64, start).is_empty());
        for key in [a, b] {
            uploaded.insert(key, start);
            young.uploaded(key);
        }
        let now = start + Duration::from_millis(375);
        let asked = young.ask(&uploaded, 750, -64, now);
        assert_eq!(asked.len(), 2);
        let first = asked.iter().find(|s| s.key == a).unwrap();
        assert_eq!(
            (first.origin, first.age, first.visibility),
            ([16, 0, -32], 0.375, 0.5)
        );
        young.answer([(a, Some(LOOK), false), (b, None, true)].into_iter());
        assert!(young.changed() && young.look(a) == Some(&LOOK) && young.look(b).is_none());
        assert_eq!(young.ask(&uploaded, 750, -64, now).len(), 1);
        // Its column gone, it is forgotten; and an answer of vanilla's own changes nothing.
        uploaded.remove(&a);
        assert!(young.ask(&uploaded, 750, -64, now).is_empty());
        young.answer([(b, None, false)].into_iter());
        assert!(!young.changed());
    }
}
