//! Terrain sections as mods change them while they come in (`Hooks::terrain_sections`), and the
//! functions a mod gives the terrain's shader (`set_terrain_shader`): what each changes, and the
//! pipelines that draw it.
//!
//! A frame with a changed section or a mod's functions draws the terrain from the CPU's section lists through copies
//! of the terrain pipelines whose instances also carry a transform, a visibility and a colour.
//! Their shader is terrain.wgsl with a few lines replaced ([`shader`]), so the stock one stays as it
//! is. Once no section in view is coming in, functions that leave whole sections where they are
//! ([`shades_whole`]) shade them through pipelines that read the stock instance ([`Draws::Whole`]),
//! so GPU culling goes on. Where another program shades the terrain (a shader pack, improved transparency), the
//! instance the stock pipelines read carries the visibility and the translation alone.
use super::section_fade::{section_instance, section_visibility};
use super::{Renderer, SectionKey, SolidPipeline, TERRAIN_ATTRIBUTES, world_views};
use crate::fast_hash::FxHashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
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
    /// What `answer` changes of a section given with vanilla's visibility; none when nothing.
    fn of(given: f32, answer: &mod_api::TerrainSection) -> Option<Self> {
        let finite =
            answer.visibility.is_finite() && answer.transform.iter().all(|v| v.is_finite());
        let same = answer.visibility == given
            && answer.mix.is_none()
            && answer.transform == mod_api::TerrainSection::IN_PLACE;
        (finite && !same).then(|| Self {
            visibility: (answer.visibility != given).then(|| answer.visibility.clamp(0.0, 1.0)),
            mix: answer.mix,
            transform: answer.transform,
        })
    }
    /// The instance the stock terrain pipelines draw it with, `vanilla` its own visibility.
    pub(super) fn instance(&self, origin: [f32; 3], fade: u32, vanilla: f32) -> [f32; 4] {
        let moved = std::array::from_fn(|axis| origin[axis] + self.transform[axis * 4 + 3]);
        section_instance(moved, fade, self.visibility.unwrap_or(vanilla))
    }
}

/// A section still coming in.
struct YoungSection {
    uploaded: Instant,
    /// When it was first in view.
    seen: Option<Instant>,
    /// Vanilla's visibility, as the mods were told it.
    given: f32,
    /// The mods' last answer; none leaves vanilla's.
    look: Option<SectionLook>,
}

/// The sections still coming in: thousands wait to be seen, in caves and behind the player, so
/// a frame walks them once to ask and once to take the answers. `looks` is none until a mod asks.
#[derive(Default)]
pub(super) struct Young {
    looks: Option<FxHashMap<SectionKey, YoungSection>>,
    /// The list the mods get, kept for its memory.
    list: Vec<mod_api::TerrainSection>,
    changed: bool,
}

impl Young {
    /// A section was uploaded for the first time.
    pub(super) fn uploaded(&mut self, key: SectionKey, now: Instant) {
        if let Some(looks) = &mut self.looks {
            let section = YoungSection {
                uploaded: now,
                seen: None,
                given: 0.0,
                look: None,
            };
            looks.insert(key, section);
        }
    }
    /// The sections `kept` turns down are gone.
    pub(super) fn keep(&mut self, kept: impl Fn(&SectionKey) -> bool) {
        if let Some(looks) = &mut self.looks {
            looks.retain(|key, _| kept(key));
        }
    }
    pub(super) fn gone(&mut self, key: SectionKey) {
        if let Some(looks) = &mut self.looks {
            looks.remove(&key);
        }
    }
    /// A frame sees the sections `sees` takes: whether one of them is still coming in. All of
    /// those are seen from now on, so that each can be done.
    pub(super) fn look_at(&mut self, sees: impl Fn(SectionKey) -> bool, now: Instant) -> bool {
        let mut coming = false;
        for (&key, section) in self.looks.iter_mut().flatten() {
            if sees(key) {
                section.seen.get_or_insert(now);
                coming = true;
            }
        }
        coming
    }
    /// Whether any section is still coming in, in view or not.
    pub(super) fn any(&self) -> bool {
        self.looks.as_ref().is_some_and(|looks| !looks.is_empty())
    }
    /// Whether any section draws otherwise than vanilla's.
    pub(super) fn changed(&self) -> bool {
        self.changed
    }
    fn section(&self, key: SectionKey) -> Option<&YoungSection> {
        self.looks.as_ref()?.get(&key)
    }
    pub(super) fn look(&self, key: SectionKey) -> Option<&SectionLook> {
        self.section(key)?.look.as_ref()
    }
    /// Seconds since a section still coming in was first in view, 0 before; [`OLD`] for others.
    pub(super) fn seen(&self, key: Option<SectionKey>, now: Instant) -> f32 {
        match key.and_then(|key| self.section(key)) {
            Some(section) => section.seen.map_or(0.0, |at| age(Some(&at), now)),
            None => OLD,
        }
    }
    /// The sections to ask about.
    fn ask(&mut self, fade_ms: u64, min_y: i32, now: Instant) -> Vec<mod_api::TerrainSection> {
        let looks = self.looks.get_or_insert_default();
        // With none left nobody answers, so what the gone ones changed ends here.
        self.changed = false;
        let mut list = std::mem::take(&mut self.list);
        list.clear();
        list.extend(looks.iter_mut().map(|(key, section)| {
            self.changed |= section.look.is_some();
            section.given = section_visibility(Some(&section.uploaded), fade_ms, now);
            mod_api::TerrainSection::new(
                [key.0 * 16, min_y + key.1 * 16, key.2 * 16],
                age(Some(&section.uploaded), now),
                section.given,
                section.given >= 1.0,
            )
        }));
        list
    }
    /// The answers, in the order [`Self::ask`] gave the sections: those done are not kept.
    fn answer(&mut self, answers: Vec<mod_api::TerrainSection>) {
        self.changed = false;
        let mut given = answers.iter();
        if let Some(looks) = &mut self.looks {
            looks.retain(|_, section| {
                // A list cut short answers nothing for the sections it lost.
                let answer = given.next();
                section.look = answer.and_then(|answer| SectionLook::of(section.given, answer));
                self.changed |= section.look.is_some();
                !answer.map_or(section.given >= 1.0, |answer| answer.done)
            });
        }
        self.list = answers;
    }
}

/// One section's instance for [`Pipelines`]: the stock one, then the rows of its transform, then
/// its colour (`0xFFRRGGBB`, 0 for the fog's), its visibility (below 0 for vanilla's), the
/// seconds since its first upload and its coordinates ([`section_bits`]), then the seconds since
/// it was first in view ([`Young::seen`]) and nothing thrice.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Instance {
    stock: [f32; 4],
    rows: [f32; 12],
    look: [u32; 4],
    seen: [f32; 4],
}

/// How many stock instances one [`Instance`] takes in the instance buffer.
pub(super) const INSTANCE_UNITS: u64 = (std::mem::size_of::<Instance>() / 16) as u64;

/// A section's coordinates for the shader, each from 0 to 1023 and over again.
fn section_bits((x, y, z): SectionKey) -> u32 {
    let low = |at: i32| at as u32 & 1023;
    low(x) | low(y) << 10 | low(z) << 20
}

impl Instance {
    pub(super) fn new(
        stock: [f32; 4],
        look: Option<&SectionLook>,
        [age, seen]: [f32; 2],
        key: Option<SectionKey>,
    ) -> Self {
        let visibility = look.and_then(|l| l.visibility).unwrap_or(-1.0);
        let mix = look.and_then(|l| l.mix);
        Self {
            stock,
            rows: look.map_or(mod_api::TerrainSection::IN_PLACE, |l| l.transform),
            look: [
                mix.map_or(0, |rgb| 0xFF00_0000 | rgb),
                visibility.to_bits(),
                age.min(OLD).to_bits(),
                key.map_or(0, section_bits),
            ],
            seen: [seen.min(OLD), 0.0, 0.0, 0.0],
        }
    }
}

/// The age of a section that has none, an hour: far terrain, or one that took its place.
const OLD: f32 = 3600.0;

/// The seconds since a section was first uploaded.
pub(super) fn age(uploaded: Option<&Instant>, now: Instant) -> f32 {
    uploaded.map_or(OLD, |at| now.saturating_duration_since(*at).as_secs_f32())
}

/// What the shader's copy adds to terrain.wgsl.
const ADDED: &str = "
// A section's instance past the stock one, set by the vertex entry points.
struct HorizonSection { x: vec4<f32>, y: vec4<f32>, z: vec4<f32>, look: vec4<u32> }
var<private> horizon_section: HorizonSection;
// Seconds since the section was first in view, in both stages.
var<private> horizon_seen: f32;
// Its `look`, in the fragment stage.
var<private> horizon_look: vec4<u32>;
// The point's place from the camera, in both stages.
var<private> horizon_at: vec3<f32>;
struct TerrainPoint {
    // From the camera, in blocks, along the world's axes.
    position: vec3<f32>,
    // From the section's lowest corner, in blocks.
    block: vec3<f32>,
    // How much of the section shows here, 0 to 1, and the colour it comes out of.
    visibility: f32,
    fade: vec3<f32>,
    // Seconds since the section's first mesh came, at most 3600.
    age: f32,
    // Seconds since the section was first in view: 0 before that, 3600 once it is done.
    seen: f32,
    // Seconds of game time, from 0 again every 1200.
    time: f32,
    // The section's coordinates, each from 0 to 1023 and over again; 0 for far terrain.
    section: vec3<f32>,
}
fn horizon_point(block: vec3<f32>, visibility: f32, look: vec4<u32>) -> TerrainPoint {
    var fade = globals.fog_color.rgb;
    if look.x != 0u { fade = unpack4x8unorm(look.x).bgr; }
    return TerrainPoint(horizon_at, block, visibility, fade, bitcast<f32>(look.z), horizon_seen,
        globals.time.x * 1200.0, vec3<f32>(vec3(look.w, look.w >> 10u, look.w >> 20u) & vec3(1023u)));
}
fn horizon_position(position: vec3<f32>, origin: vec3<f32>, w: f32) -> vec3<f32> {
    let p = vec4(position, 1.0);
    horizon_at = origin + vec3(dot(horizon_section.x, p), dot(horizon_section.y, p),
        dot(horizon_section.z, p));
    horizon_at = terrain_position(horizon_point(position,
        horizon_visibility(instance_visibility(w)), horizon_section.look));
    return horizon_at;
}
fn horizon_visibility(vanilla: f32) -> f32 {
    let given = bitcast<f32>(horizon_section.look.y);
    return select(given, vanilla, given < 0.0);
}
fn horizon_fade(in: TerrainOut, color: vec4<f32>) -> vec4<f32> {
    return terrain_color(horizon_point(in.local, in.visibility, horizon_look), color);
}
fn horizon_fog(in: TerrainOut, color: vec4<f32>) -> vec4<f32> {
    let f = max(linear_fog(in.spherical, globals.fog.x, globals.fog.y),
        linear_fog(in.cylindrical, globals.fog.z, globals.fog.w));
    return vec4(terrain_fog(horizon_point(in.local, in.visibility, horizon_look), color.rgb,
        vec4(globals.fog_color.rgb, f * globals.fog_color.a)), color.a);
}
// The sky's colour behind the point: its disc and sunrise, or the fog's where neither draws.
fn terrain_sky(point: TerrainPoint) -> vec3<f32> {
    if globals.sky_color.a == 0.0 { return globals.fog_color.rgb; }
    return sky_along_ray(normalize(point.position));
}
";

/// The functions a mod can give in [`ADDED`]'s place for them, as vanilla has them: each its
/// name, then the whole of it.
const FUNCTIONS: [(&str, &str); 3] = [
    (
        "terrain_position",
        "
fn terrain_position(point: TerrainPoint) -> vec3<f32> { return point.position; }
",
    ),
    (
        "terrain_color",
        "
fn terrain_color(point: TerrainPoint, color: vec4<f32>) -> vec4<f32> {
    return vec4(mix(point.fade, color.rgb, point.visibility), color.a);
}
",
    ),
    (
        "terrain_fog",
        "
fn terrain_fog(point: TerrainPoint, color: vec3<f32>, fog: vec4<f32>) -> vec3<f32> {
    return mix(color, fog.rgb, fog.a);
}
",
    ),
];

/// terrain.wgsl's lines that [`shader`] replaces: how often each is there, and what takes its
/// place.
const REPLACED: [(&str, usize, &str); 9] = [
    (
        "@location(5) origin: vec4<f32>) -> TerrainWire {",
        6,
        "@location(5) origin: vec4<f32>, @location(6) horizon_x: vec4<f32>,
    @location(7) horizon_y: vec4<f32>, @location(8) horizon_z: vec4<f32>,
    @location(9) horizon_look: vec4<u32>, @location(10) seen: f32) -> TerrainWire {
    horizon_seen = seen;
    horizon_section = HorizonSection(horizon_x, horizon_y, horizon_z, horizon_look);",
    ),
    (
        "let pos = position + origin;",
        1,
        "let pos = horizon_position(position, origin, w);",
    ),
    (
        "@location(4) @interpolate(flat) e: vec4<u32>,",
        1,
        "@location(4) @interpolate(flat) e: vec4<u32>,
    @location(5) @interpolate(flat) f: vec4<u32>,
    @location(6) g: vec4<f32>,",
    ),
    (
        "w.b = vec4(o.local, o.visibility);",
        1,
        "w.b = vec4(o.local, horizon_visibility(o.visibility));
    w.f = horizon_section.look;
    w.g = vec4(horizon_at, horizon_seen);",
    ),
    (
        "o.emissive_layer = w.e.w;",
        1,
        "o.emissive_layer = w.e.w;
    horizon_look = w.f;
    horizon_at = w.g.xyz;
    horizon_seen = w.g.w;",
    ),
    (
        "color = mix(globals.fog_color * vec4(1.0, 1.0, 1.0, color.a), color, in.visibility);",
        3,
        "color = horizon_fade(in, color);",
    ),
    (
        "return apply_fog(vec4(lit, emissive), in.spherical, in.cylindrical);",
        1,
        "return horizon_fog(in, vec4(lit, emissive));",
    ),
    (
        "return apply_fog(vec4(mix(lit, mask.rgb, mask.a), mix(emissive, hdr_mark(3u, 1.0), mask.a)), in.spherical, in.cylindrical);",
        1,
        "return horizon_fog(in, vec4(mix(lit, mask.rgb, mask.a), mix(emissive, hdr_mark(3u, 1.0), mask.a)));",
    ),
    (
        "let finished = apply_fog(color, in.spherical, in.cylindrical);",
        1,
        "let finished = horizon_fog(in, color);",
    ),
];

/// What stands for [`REPLACED`]'s first line where every section is whole and in its place: the
/// instance is the stock one.
const WHOLE: &str = "@location(5) origin: vec4<f32>) -> TerrainWire {
    horizon_seen = 3600.0;
    horizon_section = HorizonSection(vec4(1.0, 0.0, 0.0, 0.0), vec4(0.0, 1.0, 0.0, 0.0),
        vec4(0.0, 0.0, 1.0, 0.0), vec4(0u, bitcast<u32>(-1.0), bitcast<u32>(3600.0), 0u));";

/// Whether a mod's `functions` can shade whole sections from the stock instance: they move no
/// corner, so culling stays right, and read nothing that instance lacks.
// shortcut: found by their text, so a comment inside `point.age` hides it; parse it if one does.
fn shades_whole(functions: &str) -> bool {
    let text: String = functions.split_whitespace().collect();
    !["fnterrain_position(", ".age", ".seen", ".section"]
        .iter()
        .any(|name| text.contains(name))
}

/// The terrain shader with a mod's `functions`, whose sections carry an [`Instance`], or the
/// stock one where they are `whole`.
fn shader(functions: Option<&str>, whole: bool) -> String {
    let mut source = super::terrain_shader();
    for (i, (line, count, new)) in REPLACED.into_iter().enumerate() {
        debug_assert_eq!(source.matches(line).count(), count, "{line}");
        let new = if whole && i == 0 { WHOLE } else { new };
        source = source.replace(line, new);
    }
    source += ADDED;
    let functions = functions.unwrap_or_default();
    // Vanilla's stands for each one the mod left out: a name used before its parenthesis.
    for (name, vanilla) in FUNCTIONS {
        if !functions.contains(&format!("fn {name}(")) {
            source += vanilla;
        }
    }
    source + functions
}

/// Whether [`shader`] takes a mod's `functions`, or why not, by the line of theirs.
fn check(functions: &str) -> Result<(), String> {
    if !FUNCTIONS
        .iter()
        .any(|(name, _)| functions.contains(&format!("fn {name}(")))
    {
        return Err(
            "none of `fn terrain_position(`, `fn terrain_color(` and `fn terrain_fog(` in it"
                .into(),
        );
    }
    let source = shader(Some(functions), false);
    let before = source.len() - functions.len();
    let located =
        |at: Option<usize>, message: String| match at.and_then(|at| at.checked_sub(before)) {
            Some(at) => format!(
                "line {}: {message}",
                functions[..at].matches('\n').count() + 1
            ),
            None => message,
        };
    let start = |span: naga::Span| span.to_range().map(|range| range.start);
    let module = naga::front::wgsl::parse_str(&source).map_err(|e| {
        let at = e.labels().next().and_then(|(span, _)| start(span));
        located(at, e.message().to_owned())
    })?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map(drop)
    .map_err(|e| {
        let at = e.spans().next().and_then(|(span, _)| start(*span));
        let mut message = e.as_inner().to_string();
        let mut source = std::error::Error::source(e.as_inner());
        while let Some(inner) = source {
            message += &format!(": {inner}");
            source = inner.source();
        }
        located(at, message)
    })
}

/// The mod whose functions the terrain draws with, and them.
type Given = (Option<String>, Arc<str>);
static GIVEN: Mutex<Option<Given>> = Mutex::new(None);
/// Goes up each time [`GIVEN`] changes, so a renderer sees that its pipelines are old.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Mod `owner` gives the terrain's shader its functions, or takes them back with `None`. Refused
/// with nothing changed: ones that do not compile, and any while another mod's are there.
pub fn set_terrain_shader(owner: Option<&str>, functions: Option<&str>) -> Result<(), String> {
    if let Some(functions) = functions {
        check(functions)?;
    }
    let mut given = GIVEN.lock().unwrap_or_else(PoisonError::into_inner);
    change(&mut given, owner, functions).map(|changed| {
        if changed {
            GENERATION.fetch_add(1, Ordering::Relaxed);
        }
    })
}

/// [`set_terrain_shader`] on `given`: whether it changed.
fn change(
    given: &mut Option<Given>,
    owner: Option<&str>,
    functions: Option<&str>,
) -> Result<bool, String> {
    match (&*given, functions) {
        (Some((other, _)), Some(_)) if other.as_deref() != owner => {
            return Err(format!(
                "the terrain already draws with the functions of {}",
                other.as_deref().unwrap_or("the game")
            ));
        }
        (Some((other, _)), None) if other.as_deref() != owner => return Ok(false),
        (Some((_, old)), Some(new)) if **old == *new => return Ok(false),
        (None, None) => return Ok(false),
        _ => {}
    }
    *given = functions.map(|text| (owner.map(Into::into), text.into()));
    Ok(true)
}

/// The terrain pipelines that read an [`Instance`], for the CPU's section lists, or the stock
/// instance (`whole`), for GPU culling's too.
pub(super) struct Pipelines {
    pub(super) solid: SolidPipeline,
    pub(super) translucent: wgpu::RenderPipeline,
    pub(super) flipped: world_views::Flipped,
}

impl Pipelines {
    fn new(r: &Renderer, functions: Option<&str>, whole: bool) -> Result<Self, String> {
        let device = &r.device;
        // A backend may turn the shader down where it takes the stock one: the sections then
        // draw through that.
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Mod terrain"),
            source: wgpu::ShaderSource::Wgsl(shader(functions, whole).into()),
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
        let attributes = wgpu::vertex_attr_array![5=>Float32x4,6=>Float32x4,7=>Float32x4,8=>Float32x4,9=>Uint32x4,10=>Float32];
        let (stride, attributes) = if whole {
            (16, &attributes[..1])
        } else {
            (std::mem::size_of::<Instance>(), &attributes[..])
        };
        let vertices = Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<super::TerrainVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &TERRAIN_ATTRIBUTES,
        });
        let instances = Some(wgpu::VertexBufferLayout {
            array_stride: stride as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes,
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

/// What a frame's terrain draws through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Draws {
    /// The stock pipelines.
    #[default]
    Stock,
    /// A mod's functions, every section whole: the stock pipelines' instances and lists.
    Whole,
    /// The pipelines that read an [`Instance`], from the CPU's lists.
    Changed,
}

/// What a renderer keeps for the mods' changes to its terrain.
#[derive(Default)]
pub(super) struct ModTerrain {
    pub(super) young: Young,
    /// Built with the first question to the mods or their first functions; the inner none is a
    /// device that refused them.
    pipelines: Option<Option<Pipelines>>,
    /// The mod's functions for whole sections, where they can shade those ([`shades_whole`]).
    whole: Option<Pipelines>,
    /// The [`GENERATION`] the pipelines were built for.
    generation: u64,
    /// They have a mod's functions in them.
    pub(super) functions: bool,
    pub(super) draws: Draws,
}

impl ModTerrain {
    pub(super) fn built(&self) -> bool {
        matches!(self.pipelines, Some(Some(_)))
    }
    /// What a frame that may draw through them does, `coming` one with a section still coming in,
    /// `looks` one that a mod changes.
    pub(super) fn choose(&self, coming: bool, looks: bool) -> Draws {
        match self.built() && (looks || self.functions) {
            false => Draws::Stock,
            true if !coming && self.whole.is_some() => Draws::Whole,
            true => Draws::Changed,
        }
    }
    /// This frame's pipelines; none where the stock ones draw.
    pub(super) fn pipelines(&self) -> Option<&Pipelines> {
        match self.draws {
            Draws::Stock => None,
            Draws::Whole => self.whole.as_ref(),
            Draws::Changed => self.pipelines.as_ref()?.as_ref(),
        }
    }
}

impl Renderer {
    /// Builds the terrain's pipelines again when a mod gave its shader functions or took them
    /// back, before a frame draws with them.
    pub(super) fn follow_terrain_shader(&mut self) {
        let generation = GENERATION.load(Ordering::Relaxed);
        if self.mod_terrain.generation == generation {
            return;
        }
        self.mod_terrain.generation = generation;
        let given = GIVEN.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if given.is_some() || self.mod_terrain.pipelines.is_some() {
            self.build_mod_terrain(given);
        }
    }
    /// Builds them, without the mod's functions where the device refuses those.
    fn build_mod_terrain(&mut self, given: Option<Given>) {
        // A backend's shader translator can panic where it should refuse.
        let build = |functions: Option<&str>, whole: bool| {
            crate::crash::contain(|| Pipelines::new(self, functions, whole))
                .unwrap_or_else(|panic| Err(format!("translator panicked: {panic}")))
        };
        let mut whole = None;
        let with = given.and_then(|(owner, text)| match build(Some(&*text), false) {
            Ok(built) => {
                // Refused, the others shade the whole sections too.
                whole = shades_whole(&text)
                    .then(|| build(Some(&*text), true))
                    .and_then(|built| {
                        built
                            .inspect_err(|error| {
                                log::warn!("Horizon: a mod's terrain shader shades whole sections the slow way: {error}")
                            })
                            .ok()
                    });
                Some(built)
            }
            Err(error) => {
                let owner = owner.as_deref().unwrap_or("the game");
                log::warn!(
                    "Horizon: the terrain draws without {owner}'s shader functions: {error}"
                );
                None
            }
        });
        let functions = with.is_some();
        let built = with.or_else(|| match build(None, false) {
            Ok(built) => Some(built),
            Err(error) => {
                log::warn!(
                    "Horizon: sections mods change draw without their colour, turn or scale: {error}"
                );
                None
            }
        });
        self.mod_terrain.pipelines = Some(built);
        self.mod_terrain.whole = whole;
        self.mod_terrain.functions = functions;
    }
    /// The sections still coming in, for the mods to change with [`Self::set_section_looks`]
    /// before the frame is drawn. The first call begins to keep them: without one no section is.
    pub fn young_sections(&mut self, fade_seconds: f32) -> Vec<mod_api::TerrainSection> {
        // A frame export has every new section whole at once.
        if self.frame_export.is_some() {
            self.mod_terrain.young = Young::default();
            return Vec::new();
        }
        if self.mod_terrain.pipelines.is_none() {
            self.build_mod_terrain(None);
        }
        let fade_ms = self.chunk_fade_millis(fade_seconds);
        let min_y = self.layout.min_y();
        self.mod_terrain.young.ask(fade_ms, min_y, Instant::now())
    }
    /// Seconds since the section at `origin`, still coming in, was first in view.
    pub fn section_seen(&self, origin: [i32; 3]) -> Option<f32> {
        let [x, y, z] = origin;
        let key = (x >> 4, (y - self.layout.min_y()) >> 4, z >> 4);
        let seen = self.mod_terrain.young.section(key)?.seen;
        seen.map(|at| at.elapsed().as_secs_f32())
    }
    /// The mods' answers: what [`Self::young_sections`] gave, in its order, as they left it.
    pub fn set_section_looks(&mut self, answers: Vec<mod_api::TerrainSection>) {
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
        assert!(!shader(None, false).contains("let pos = position + origin;"));
        // Vanilla's own functions, given as a mod would.
        let vanilla = FUNCTIONS.map(|(_, text)| text).concat();
        assert_eq!(check(&vanilla), Ok(()));
    }

    const CURVED: &str = "fn terrain_position(point: TerrainPoint) -> vec3<f32> {
    let flat = point.position;
    return flat - vec3(0.0, dot(flat.xz, flat.xz) / 512.0, 0.0);
}
";

    /// Either function alone is enough; what does not compile is refused by the mod's own line.
    #[test]
    fn a_mods_functions_are_checked() {
        assert_eq!(check(CURVED), Ok(()));
        let lined = "fn terrain_color(point: TerrainPoint, color: vec4<f32>) -> vec4<f32> {
    let shown = fract(point.block.y * 2.0) < min(point.age, 1.0) + point.section.x * point.time;
    return vec4(select(point.fade, color.rgb, shown), color.a);
}
";
        assert_eq!(check(lined), Ok(()));
        assert_eq!(check(&(CURVED.to_owned() + lined)), Ok(()));
        let sky =
            "fn terrain_fog(point: TerrainPoint, color: vec3<f32>, fog: vec4<f32>) -> vec3<f32> {
    return mix(color, terrain_sky(point), fog.a);
}
";
        assert_eq!(check(sky), Ok(()));
        let wrong = check(&CURVED.replace("512.0", "nothing")).unwrap_err();
        assert!(wrong.starts_with("line 3: "), "{wrong}");
        // The right name with another type is no vanilla function's.
        assert!(check("fn terrain_position(p: vec3<f32>) -> vec3<f32> { return p; }").is_err());
        let other = check("fn position(point: TerrainPoint) -> f32 { return 1.0; }").unwrap_err();
        assert!(other.contains("terrain_position"), "{other}");
    }

    /// Functions that move no corner and read only what the stock instance has shade whole
    /// sections from it: that shader compiles too, and takes no more of an instance.
    #[test]
    fn whole_sections_are_shaded_from_the_stock_instance() {
        let sky =
            "fn terrain_fog(point: TerrainPoint, color: vec3<f32>, fog: vec4<f32>) -> vec3<f32> {
    return mix(color, terrain_sky(point) * point.visibility, fog.a);
}
";
        assert!(shades_whole(sky) && !shades_whole(CURVED));
        for read in ["point\n    .age", "point.seen", "point.section.x"] {
            assert!(!shades_whole(&sky.replace("point.visibility", read)));
        }
        let source = shader(Some(sky), true);
        assert!(!source.contains("@location(6) horizon_x") && check(sky) == Ok(()));
        let module = naga::front::wgsl::parse_str(&source).unwrap();
        let (flags, able) = (
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        naga::valid::Validator::new(flags, able)
            .validate(&module)
            .unwrap();
    }

    /// One mod's functions at a time: another's are refused until the first takes them back.
    #[test]
    fn one_mods_functions_draw_at_a_time() {
        let mut given = None;
        assert_eq!(change(&mut given, Some("a"), None), Ok(false));
        assert_eq!(change(&mut given, Some("a"), Some("one")), Ok(true));
        assert_eq!(change(&mut given, Some("a"), Some("one")), Ok(false));
        assert!(
            change(&mut given, Some("b"), Some("two"))
                .unwrap_err()
                .ends_with("of a")
        );
        assert_eq!(change(&mut given, Some("b"), None), Ok(false));
        assert_eq!(change(&mut given, Some("a"), Some("two")), Ok(true));
        assert_eq!(given.as_ref().map(|(_, text)| &**text), Some("two"));
        assert_eq!(change(&mut given, Some("a"), None), Ok(true));
        assert!(given.is_none());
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
        assert_eq!((std::mem::size_of::<Instance>(), INSTANCE_UNITS), (96, 6));
        let stock = section_instance(origin, 0, 0.75);
        let given = Instance::new(stock, Some(&LOOK), [1.5, 0.5], Some((1, 4, -2)));
        assert_eq!((given.stock, given.rows), (stock, LOOK.transform));
        assert_eq!(given.seen, [0.5, 0.0, 0.0, 0.0]);
        assert_eq!(
            given.look,
            [
                0xFF11_2233,
                0.25_f32.to_bits(),
                1.5_f32.to_bits(),
                1 | 4 << 10 | 1022 << 20
            ]
        );
        let whole = Instance::new(stock, None, [f32::MAX; 2], None);
        assert_eq!(whole.look, [0, (-1.0_f32).to_bits(), OLD.to_bits(), 0]);
        assert_eq!(whole.rows, mod_api::TerrainSection::IN_PLACE);
    }

    /// Nothing is kept before a mod asks. Then a section is asked about from its first upload
    /// until it is done or gone, with vanilla's visibility: half at 375 of the default 750 ms.
    #[test]
    fn sections_are_asked_about_until_done() {
        let start = Instant::now();
        let (a, b) = ((1, 4, -2), (0, 0, 0));
        let mut young = Young::default();
        young.uploaded(a, start);
        assert!(young.looks.is_none());
        assert!(young.ask(750, -64, start).is_empty());
        for key in [a, b] {
            young.uploaded(key, start);
        }
        let now = start + Duration::from_millis(375);
        let mut asked = young.ask(750, -64, now);
        assert_eq!(asked.len(), 2);
        let first = asked.iter_mut().find(|s| s.origin == [16, 0, -32]).unwrap();
        assert_eq!(
            (first.age, first.visibility, first.done),
            (0.375, 0.5, false)
        );
        first.visibility = 0.25;
        asked
            .iter_mut()
            .find(|s| s.origin == [0, -64, 0])
            .unwrap()
            .done = true;
        young.answer(asked);
        let look = young.look(a).unwrap();
        assert_eq!((look.visibility, look.mix), (Some(0.25), None));
        assert!(young.changed() && young.look(b).is_none());
        // Only its first frame in view counts, and one that is done is not kept.
        assert!(!young.look_at(|key| key == b, now) && young.section(a).unwrap().seen.is_none());
        assert_eq!(young.seen(Some(a), now), 0.0);
        for at in [now, now + Duration::from_secs(1)] {
            assert!(young.look_at(|_| true, at) && young.any());
        }
        assert_eq!(young.section(a).unwrap().seen, Some(now));
        let later = now + Duration::from_millis(1500);
        assert_eq!(young.seen(Some(a), later), 1.5);
        assert_eq!([Some(b), None].map(|key| young.seen(key, later)), [OLD; 2]);
        assert!(young.section(b).is_none());
        assert_eq!(young.ask(750, -64, now).len(), 1);
        assert!(young.changed(), "it keeps its look until answered again");
        // A list cut short answers nothing.
        young.answer(vec![]);
        assert!(!young.changed() && young.any());
        // Its column gone, it is forgotten.
        young.keep(|key| *key != a);
        assert!(young.ask(750, -64, now).is_empty());
        assert!(!young.any() && !young.look_at(|_| true, now));
    }

    /// A section left alone keeps vanilla's fade-in; a change is drawn, held to 0 to 1, and a
    /// value that is no number changes nothing.
    #[test]
    fn an_answer_is_what_changed() {
        let mut answer = mod_api::TerrainSection::new([16, 64, -16], 0.375, 0.5, true);
        assert_eq!(SectionLook::of(0.5, &answer), None);
        answer.transform[7] = -8.0;
        let look = SectionLook::of(0.5, &answer).unwrap();
        assert_eq!((look.visibility, look.mix), (None, None));
        assert_eq!(look.transform[7], -8.0);
        answer.visibility = 1.5;
        let look = SectionLook::of(0.5, &answer).unwrap();
        assert_eq!(look.visibility, Some(1.0));
        answer.transform[0] = f32::NAN;
        assert_eq!(SectionLook::of(0.5, &answer), None);
    }
}
