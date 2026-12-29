//! Mods' render pipelines on the GPU (`Hooks::register_render_pipelines`): the pipelines built
//! from a resource load's checked shaders (`crate::mod_pipelines`), and the quads a frame draws
//! with them. They draw with the world primitives, at their stages and into the same targets,
//! so they take the world's reversed depth, its draw resolution and TAA's jitter. Pipelines are
//! built with the renderer a load is applied with ([`super::Renderer::build_mod_pipelines`]),
//! never while quads are being submitted, so a required pipeline the GPU refuses fails that
//! load's renderer and the reload with it.

use super::world_primitives::Upload;
use crate::mod_pipelines::{
    Built, BuiltImage, BuiltTexture, FRAGMENT_ENTRY, Pipelines, VERTEX_ENTRY,
};
use glam::Mat4;
use mod_api::{PipelineBlend, WorldDepth};

/// One corner of a pipeline quad, camera-relative.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PipelineVertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    /// Red in the low byte, then green, blue and alpha, as vanilla encodes them.
    pub color: u32,
}

/// Quads that follow each other in a frame's vertices and draw with one pipeline at one stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PipelineRun {
    /// The pipeline's slot in the frame's [`Pipelines`].
    pub slot: u32,
    /// The stage it draws at (`RenderLevelStage::ALL`'s index).
    pub stage: u32,
    pub quads: u32,
    /// Its place in the frame's [`Batch::params`], from 1; 0 for a draw that gave none.
    pub params: u32,
    /// Its place in the frame's [`Batch::textures`], from 1; 0 for the pipeline's own.
    pub texture: u32,
}

/// What a draw samples in place of its pipeline's own texture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawTexture {
    /// The `[u0, v0, u1, v1]` part of the 2D atlas.
    Atlas([f32; 4]),
    /// The picture of this id, which has a texture of its own (`hud::pictures`).
    Picture(u64),
}

/// The values one draw gives its shader (`pipeline_params`).
pub type Params = [[f32; 4]; 16];

/// A frame's pipeline quads, as the game queued them: 4 vertices a quad, in the runs' order.
#[derive(Clone, Copy, Debug, Default)]
pub struct Batch<'a> {
    /// The pipelines of the resources the frame draws with; `None` draws nothing.
    pub set: Option<&'a Pipelines>,
    pub vertices: &'a [PipelineVertex],
    pub runs: &'a [PipelineRun],
    /// The values the runs' draws came with ([`PipelineRun::params`]).
    pub params: &'a [Params],
    /// The textures the runs' draws named ([`PipelineRun::texture`]).
    pub textures: &'a [DrawTexture],
    /// `PipelineFrame.time`.
    pub time: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameUniform {
    viewport: [f32; 2],
    time: f32,
    _pad: f32,
}

/// A run as uploaded: where its quads start in the vertex buffer.
struct Run {
    slot: usize,
    stage: usize,
    quads: std::ops::Range<u32>,
    /// Where its values start in the params buffer.
    params: u32,
    /// [`PipelineRun::texture`].
    texture: usize,
}

/// Where textured pipelines' textures come from when the renderer builds them
/// ([`mod_api::RenderPipeline::textured`]).
#[derive(Clone, Copy)]
pub struct TextureSources<'a> {
    /// Uploads the images the files name.
    pub queue: &'a wgpu::Queue,
    /// The 2D atlas the blocks and items atlases' sprites are drawn from.
    pub atlas: &'a wgpu::TextureView,
    /// A sprite's `[u0, v0, u1, v1]` in `atlas`, by its name there; `None` for no such sprite.
    pub sprite: &'a dyn Fn(&str) -> Option<[f32; 4]>,
}

/// A built pipeline, with the bind groups of what it samples and their indices (its texture's 1,
/// its images' 2), and for the GUI its variant that also writes HUD coverage when the HUD has it.
type Compiled = (
    wgpu::RenderPipeline,
    Vec<(u32, wgpu::BindGroup)>,
    Option<wgpu::RenderPipeline>,
);

/// The pipelines and the buffer that draw a [`Batch`].
pub struct ModPipelines {
    color_format: wgpu::TextureFormat,
    /// Group 0: the view, the frame and the draw's values.
    group_layout: wgpu::BindGroupLayout,
    /// Group 1: a texture, its sampler and where it lies in what is bound.
    texture_layout: wgpu::BindGroupLayout,
    /// Group 2: two images and their samplers.
    image_layout: wgpu::BindGroupLayout,
    /// The atlas's one sampler binding; `pipeline_texture` loads integer texels itself.
    sampler: wgpu::Sampler,
    group: wgpu::BindGroup,
    view: wgpu::Buffer,
    frame: wgpu::Buffer,
    /// Zeros for the draws that give no values, then the frame's [`Batch::params`].
    params: wgpu::Buffer,
    vertices: wgpu::Buffer,
    /// The load `pipelines` was built from; 0 before any.
    generation: u64,
    /// By slot; `None` for a pipeline the load refused.
    pipelines: Vec<Option<Compiled>>,
    /// By slot: the stencil reference a pipeline that declared stencil state draws with.
    stencil_refs: Vec<Option<u32>>,
    runs: Vec<Run>,
    /// The frame's [`Batch::textures`], and what binds each ([`Self::bind_textures`]).
    textures: Vec<DrawTexture>,
    texture_groups: Vec<Option<(DrawTexture, wgpu::TextureView, wgpu::BindGroup)>>,
    /// For the GUI ([`Self::gui`]): whether the HUD writes coverage. `None` draws world quads.
    gui: Option<bool>,
    /// By slot: the shapes a GUI pipeline was built to draw.
    gui_modes: Vec<Option<mod_api::PipelineDrawMode>>,
}

/// The depth-stencil state of a mod pipeline over a main depth of `format`: depth is never
/// written; stencil is the pipeline's own where it declared one and the format has a stencil
/// aspect, otherwise off (compare always, keep), which leaves a stencil buffer untouched.
pub(crate) fn depth_stencil_state(
    format: wgpu::TextureFormat,
    depth: WorldDepth,
    stencil: Option<mod_api::PipelineStencil>,
) -> wgpu::DepthStencilState {
    use mod_api::{StencilCompare as C, StencilOp as O};
    let op = |op| match op {
        O::Zero => wgpu::StencilOperation::Zero,
        O::Replace => wgpu::StencilOperation::Replace,
        O::Invert => wgpu::StencilOperation::Invert,
        O::IncrementClamp => wgpu::StencilOperation::IncrementClamp,
        O::DecrementClamp => wgpu::StencilOperation::DecrementClamp,
        O::IncrementWrap => wgpu::StencilOperation::IncrementWrap,
        O::DecrementWrap => wgpu::StencilOperation::DecrementWrap,
        _ => wgpu::StencilOperation::Keep,
    };
    let compare = |compare| match compare {
        C::Never => wgpu::CompareFunction::Never,
        C::Less => wgpu::CompareFunction::Less,
        C::Equal => wgpu::CompareFunction::Equal,
        C::LessEqual => wgpu::CompareFunction::LessEqual,
        C::Greater => wgpu::CompareFunction::Greater,
        C::NotEqual => wgpu::CompareFunction::NotEqual,
        C::GreaterEqual => wgpu::CompareFunction::GreaterEqual,
        _ => wgpu::CompareFunction::Always,
    };
    let stencil = match stencil.filter(|_| format.has_stencil_aspect()) {
        Some(s) => {
            let face = wgpu::StencilFaceState {
                compare: compare(s.compare),
                fail_op: op(s.fail_op),
                depth_fail_op: op(s.depth_fail_op),
                pass_op: op(s.pass_op),
            };
            wgpu::StencilState {
                front: face,
                back: face,
                read_mask: 0xff,
                write_mask: 0xff,
            }
        }
        None => wgpu::StencilState::default(),
    };
    wgpu::DepthStencilState {
        format,
        depth_write_enabled: Some(false),
        depth_compare: Some(match depth {
            WorldDepth::ThroughWalls => wgpu::CompareFunction::Always,
            _ => wgpu::CompareFunction::GreaterEqual,
        }),
        stencil,
        bias: Default::default(),
    }
}

impl ModPipelines {
    /// Storage for pipelines drawing into `color_format` over a reversed Depth32Float depth.
    pub fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {
        let uniform = |binding, visibility, has_dynamic_offset| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset,
                min_binding_size: None,
            },
            count: None,
        };
        let group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Mod pipelines"),
            entries: &[
                uniform(0, wgpu::ShaderStages::VERTEX, false),
                uniform(1, wgpu::ShaderStages::FRAGMENT, false),
                uniform(2, wgpu::ShaderStages::FRAGMENT, true),
            ],
        });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let filtering = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Mod pipeline texture"),
            entries: &[
                texture(0),
                filtering(1),
                uniform(2, wgpu::ShaderStages::FRAGMENT, false),
            ],
        });
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Mod pipeline images"),
            entries: &[texture(0), filtering(1), texture(2), filtering(3)],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Mod pipeline texture"),
            ..Default::default()
        });
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let view = buffer("Mod pipeline view", 64, wgpu::BufferUsages::UNIFORM);
        let frame = buffer(
            "Mod pipeline frame",
            std::mem::size_of::<FrameUniform>() as u64,
            wgpu::BufferUsages::UNIFORM,
        );
        // A new buffer holds zeros, which is what a draw without values reads.
        let params = buffer(
            "Mod pipeline params",
            PARAMS_BYTES,
            wgpu::BufferUsages::UNIFORM,
        );
        let group = bind_frame(device, &group_layout, [&view, &frame, &params]);
        Self {
            color_format,
            group_layout,
            texture_layout,
            image_layout,
            sampler,
            group,
            view,
            frame,
            params,
            vertices: buffer("Mod pipeline quads", 0, wgpu::BufferUsages::VERTEX),
            generation: 0,
            pipelines: Vec::new(),
            stencil_refs: Vec::new(),
            runs: Vec::new(),
            textures: Vec::new(),
            texture_groups: Vec::new(),
            gui: None,
            gui_modes: Vec::new(),
        }
    }

    /// Storage for pipelines drawing GUI vertices (`DrawContext::pipeline_vertices`) from the
    /// HUD's vertex buffer into its target of `format`, with no depth, each with the topology of
    /// its GUI draw mode; `coverage` also builds the variants that write HUD coverage.
    pub fn gui(device: &wgpu::Device, format: wgpu::TextureFormat, coverage: bool) -> Self {
        Self {
            gui: Some(coverage),
            ..Self::new(device, format)
        }
    }

    /// One load's pipeline: its checked shader with the fixed state it registered, and its
    /// texture's bind group when it has one, or the GPU's error.
    fn pipeline(
        &self,
        device: &wgpu::Device,
        built: &Built,
        textures: Option<TextureSources<'_>>,
    ) -> Result<Compiled, String> {
        let mut groups = Vec::new();
        if let Some(texture) = &built.texture {
            let textures = textures.ok_or("no texture can be bound here")?;
            groups.push((1, self.texture_group(device, texture, textures)?));
        }
        if !built.images.is_empty() {
            let textures = textures.ok_or("no image can be bound here")?;
            groups.push((2, self.image_group(device, &built.images, textures.queue)?));
        }
        let layouts = [
            Some(&self.group_layout),
            built.texture.is_some().then_some(&self.texture_layout),
            Some(&self.image_layout),
        ];
        // Up to the last group this pipeline has: groups 1 and 2 are optional.
        let last = groups.last().map_or(0, |(group, _)| *group as usize);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Mod pipeline"),
            bind_group_layouts: &layouts[..=last],
            ..Default::default()
        });
        // The shader text is a mod's or a pack's: a backend failing to compile it is an
        // internal error, and neither kind may reach the device's uncaptured handler.
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Mod pipeline"),
            source: wgpu::ShaderSource::Wgsl(built.shader.as_str().into()),
        });
        let attributes = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x2,2=>Unorm8x4];
        // A GUI vertex is the HUD's: position (z filled with 0), uv and colour come first.
        let gui_attributes = wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Unorm8x4];
        let vertex_buffer = match self.gui {
            None => wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<PipelineVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            },
            Some(_) => wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<crate::hud::HudVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &gui_attributes,
            },
        };
        let topology = match (self.gui, built.gui_mode) {
            (Some(_), mod_api::PipelineDrawMode::Lines) => wgpu::PrimitiveTopology::LineList,
            _ => wgpu::PrimitiveTopology::TriangleList,
        };
        // No depth is written. Reversed depth: nearer is greater. The GUI has none.
        let depth_stencil = self
            .gui
            .is_none()
            .then(|| depth_stencil_state(crate::main_target::format(), built.depth, built.stencil));
        // Blending happens in the frame's storage, as every vanilla draw's does. Neither mode
        // writes the frame's alpha past what covering it means.
        let blend = match built.blend {
            PipelineBlend::Additive => wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            _ => wgpu::BlendState::ALPHA_BLENDING,
        };
        let buffers = [Some(vertex_buffer)];
        let targets = [Some(wgpu::ColorTargetState {
            format: self.color_format,
            blend: Some(blend),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let desc = wgpu::RenderPipelineDescriptor {
            label: Some("Mod pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(VERTEX_ENTRY),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology,
                // Two-sided, as world quads are.
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(FRAGMENT_ENTRY),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        };
        let pipeline = device.create_render_pipeline(&desc);
        let coverage = match self.gui {
            Some(true) => super::hud_coverage::pipeline(
                device,
                &desc,
                wgpu::ShaderSource::Wgsl(built.shader.as_str().into()),
            )
            .map(Some)
            .ok_or("no HUD coverage output"),
            _ => Ok(None),
        };
        let internal = pollster::block_on(internal.pop());
        let validation = pollster::block_on(validation.pop());
        match internal.or(validation) {
            None => Ok((pipeline, groups, coverage?)),
            Some(error) => Err(error.to_string()),
        }
    }

    /// The bind group of a pipeline's texture: the atlas and its sprite's rect. Made when the
    /// pipeline is built, never in a frame; a sprite the atlas lacks is refused by name.
    fn texture_group(
        &self,
        device: &wgpu::Device,
        texture: &BuiltTexture,
        sources: TextureSources<'_>,
    ) -> Result<wgpu::BindGroup, String> {
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let BuiltTexture::Sprite(name) = texture;
        let Some(rect) = (sources.sprite)(name) else {
            drop(pollster::block_on(validation.pop()));
            return Err(format!(
                "its texture sprite {name}: {}",
                crate::mod_pipelines::texture_refusal(mod_api::PipelineTextureError::NoSuchSprite)
            ));
        };
        let group = self.bind_texture(device, sources.atlas, rect);
        match pollster::block_on(validation.pop()) {
            None => Ok(group),
            Some(error) => Err(format!("its texture: {error}")),
        }
    }

    /// Group 1 for the `[u0, v0, u1, v1]` part of `view`.
    fn bind_texture(
        &self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        rect: [f32; 4],
    ) -> wgpu::BindGroup {
        use wgpu::util::DeviceExt;
        let rect = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Mod pipeline texture rect"),
            contents: bytemuck::cast_slice(&rect),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Mod pipeline texture"),
            layout: &self.texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: rect.as_entire_binding(),
                },
            ],
        })
    }

    /// Binds the textures the prepared runs' draws named: parts of `atlas`, or a picture's by its
    /// id. A run whose texture is missing draws nothing. Those of the frame before are kept.
    pub(super) fn bind_textures<'v>(
        &mut self,
        device: &wgpu::Device,
        atlas: Option<&'v wgpu::TextureView>,
        picture: impl Fn(u64) -> Option<&'v wgpu::TextureView>,
    ) {
        let mut kept = std::mem::take(&mut self.texture_groups);
        for &texture in &self.textures {
            let (view, rect) = match texture {
                DrawTexture::Atlas(rect) => (atlas, rect),
                DrawTexture::Picture(id) => (picture(id), [0.0, 0.0, 1.0, 1.0]),
            };
            let group = view.map(|view| {
                kept.iter_mut()
                    .find_map(|old| old.take_if(|(of, bound, _)| *of == texture && bound == view))
                    .unwrap_or_else(|| {
                        let group = self.bind_texture(device, view, rect);
                        (texture, view.clone(), group)
                    })
            });
            self.texture_groups.push(group);
        }
    }

    /// The bind group of the images a pipeline's file names; one that names a single image has it
    /// as both. Made when the pipeline is built, never in a frame.
    fn image_group(
        &self,
        device: &wgpu::Device,
        images: &[BuiltImage],
        queue: &wgpu::Queue,
    ) -> Result<wgpu::BindGroup, String> {
        use wgpu::util::DeviceExt;
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let bound: Vec<_> = images
            .iter()
            .map(|image| {
                let texture = device.create_texture_with_data(
                    queue,
                    &wgpu::TextureDescriptor {
                        label: Some("Mod pipeline image"),
                        size: wgpu::Extent3d {
                            width: image.size[0],
                            height: image.size[1],
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                    Default::default(),
                    &image.rgba,
                );
                let edge = if image.flags.clamp {
                    wgpu::AddressMode::ClampToEdge
                } else {
                    wgpu::AddressMode::Repeat
                };
                let filter = if image.flags.blur {
                    wgpu::FilterMode::Linear
                } else {
                    wgpu::FilterMode::Nearest
                };
                let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("Mod pipeline image"),
                    address_mode_u: edge,
                    address_mode_v: edge,
                    mag_filter: filter,
                    min_filter: filter,
                    ..Default::default()
                });
                (texture.create_view(&Default::default()), sampler)
            })
            .collect();
        let (first, last) = (&bound[0], &bound[bound.len() - 1]);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Mod pipeline images"),
            layout: &self.image_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&first.0),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&first.1),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&last.0),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&last.1),
                },
            ],
        });
        match pollster::block_on(validation.pop()) {
            None => Ok(group),
            Some(error) => Err(format!("its images: {error}")),
        }
    }

    /// Builds the pipelines of `set` unless they are built already. A required pipeline the GPU
    /// refuses is the error, by id, and leaves this renderer and `set` as they were; an optional
    /// one is logged once, draws nothing and resolves invalid.
    /// A textured pipeline whose texture can't be bound (`textures`) is refused the same way.
    fn build(
        &mut self,
        device: &wgpu::Device,
        set: &Pipelines,
        textures: Option<TextureSources<'_>>,
    ) -> Result<(), String> {
        self.build_with(set, |this, built| this.pipeline(device, built, textures))
    }

    fn build_with(
        &mut self,
        set: &Pipelines,
        compile: impl Fn(&Self, &Built) -> Result<Compiled, String>,
    ) -> Result<(), String> {
        if set.generation() == self.generation {
            return Ok(());
        }
        let mut refused = Vec::new();
        let pipelines: Vec<_> = set
            .built()
            .iter()
            .enumerate()
            .map(|(slot, built)| {
                let built = built.as_ref()?;
                compile(self, built)
                    .map_err(|error| refused.push((slot, built, error)))
                    .ok()
            })
            .collect();
        let required: Vec<_> = refused
            .iter()
            .filter(|(_, built, _)| !built.optional)
            .map(|(_, built, error)| format!("required {}", gpu_refusal(built, error)))
            .collect();
        if !required.is_empty() {
            return Err(required.join("; "));
        }
        for (slot, built, error) in refused {
            if set.invalidate(slot) {
                log::warn!("Horizon: {}", gpu_refusal(built, &error));
            }
        }
        for (slot, pipeline) in pipelines.iter().enumerate() {
            if pipeline.is_some() {
                set.revalidate(slot);
            }
        }
        self.generation = set.generation();
        self.stencil_refs = set
            .built()
            .iter()
            .map(|built| built.as_ref()?.stencil.map(|s| u32::from(s.reference)))
            .collect();
        self.gui_modes = set
            .built()
            .iter()
            .map(|built| Some(built.as_ref()?.gui_mode))
            .collect();
        self.pipelines = pipelines;
        Ok(())
    }

    /// Stages a GUI instance's uniforms for a HUD frame: GUI pixels to clip space for a target
    /// `size` pixels big at `scale` target pixels a GUI pixel, and `PipelineFrame` of `time`.
    pub fn prepare_gui(
        &self,
        mut upload: impl FnMut(&wgpu::Buffer, &[u8]),
        size: [u32; 2],
        scale: f32,
        time: f32,
    ) {
        let [w, h] = size.map(|v| v as f32);
        let view = Mat4::from_translation(glam::Vec3::new(-1.0, 1.0, 0.0))
            * Mat4::from_scale(glam::Vec3::new(2.0 * scale / w, -2.0 * scale / h, 1.0));
        upload(&self.view, bytemuck::cast_slice(&view.to_cols_array()));
        upload(
            &self.frame,
            bytemuck::bytes_of(&FrameUniform {
                viewport: [w, h],
                time,
                _pad: 0.0,
            }),
        );
    }

    /// Draws HUD vertices `range` (the bound vertex buffer's) with the GUI pipeline in `slot`
    /// of the load of `generation`, which must make `mode`'s shapes; false, drawing nothing,
    /// for a pipeline this instance has not built so. Leaves the pass with its own pipeline and
    /// bind group 0, and bind group 1 after a textured pipeline.
    pub fn draw_gui(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        (slot, generation, mode): (u32, u64, mod_api::PipelineDrawMode),
        range: std::ops::Range<u32>,
        coverage: bool,
    ) -> bool {
        let slot = slot as usize;
        let Some(Some((plain, groups, with_coverage))) = self.pipelines.get(slot) else {
            return false;
        };
        let pipeline = if coverage {
            with_coverage.as_ref()
        } else {
            Some(plain)
        };
        let Some(pipeline) = pipeline else {
            return false;
        };
        if generation != self.generation || self.gui_modes.get(slot) != Some(&Some(mode)) {
            return false;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.group, &[0]);
        for (index, group) in groups {
            pass.set_bind_group(*index, group, &[]);
        }
        pass.draw(range, 0..1);
        true
    }

    /// Uploads the frame's quads, drawn with `view_proj` into a frame `viewport` pixels big. The
    /// number of quads to draw: the caller's quad indices must reach that far. A set this
    /// renderer was not built with draws nothing.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        upload: Upload<'_>,
        batch: &Batch<'_>,
        view_proj: Mat4,
        viewport: [u32; 2],
    ) -> u32 {
        self.runs.clear();
        self.textures.clear();
        if batch
            .set
            .is_none_or(|set| set.generation() != self.generation)
        {
            return 0;
        }
        let mut next = 0;
        for run in batch.runs {
            let quads = next..next + run.quads;
            next = quads.end;
            // A run past the vertices or the values given, or of a pipeline this load has none
            // for, has nothing to draw with.
            if quads.end as usize * 4 > batch.vertices.len()
                || run.params as usize > batch.params.len()
                || !matches!(self.pipelines.get(run.slot as usize), Some(Some(_)))
            {
                continue;
            }
            self.runs.push(Run {
                slot: run.slot as usize,
                stage: run.stage as usize,
                quads,
                params: run.params * PARAMS_BYTES as u32,
                texture: run.texture as usize,
            });
        }
        self.textures.extend_from_slice(batch.textures);
        let Some(last) = self.runs.last() else {
            return 0;
        };
        let quads = last.quads.end;
        let bytes: &[u8] = bytemuck::cast_slice(&batch.vertices[..quads as usize * 4]);
        if self.vertices.size() < bytes.len() as u64 {
            self.vertices = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Mod pipeline quads"),
                size: (bytes.len() as u64).next_power_of_two(),
                usage: self.vertices.usage(),
                mapped_at_creation: false,
            });
        }
        upload(&self.vertices, bytes);
        if !batch.params.is_empty() {
            let mut params = vec![Params::default()];
            params.extend_from_slice(batch.params);
            let bytes: &[u8] = bytemuck::cast_slice(&params);
            if self.params.size() < bytes.len() as u64 {
                self.params = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Mod pipeline params"),
                    size: (bytes.len() as u64).next_power_of_two(),
                    usage: self.params.usage(),
                    mapped_at_creation: false,
                });
                self.group = bind_frame(
                    device,
                    &self.group_layout,
                    [&self.view, &self.frame, &self.params],
                );
            }
            upload(&self.params, bytes);
        }
        upload(&self.view, bytemuck::cast_slice(&view_proj.to_cols_array()));
        upload(
            &self.frame,
            bytemuck::bytes_of(&FrameUniform {
                viewport: [viewport[0] as f32, viewport[1] as f32],
                time: batch.time,
                _pad: 0.0,
            }),
        );
        quads
    }

    /// Draws the prepared runs of stages `first..=last` in the order queued, with `indices`
    /// (6 a quad, `u32`). Leaves the pass with its own pipeline, bind group 0 and buffers, and
    /// bind group 1 after a textured pipeline.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        indices: &wgpu::Buffer,
        first: usize,
        last: usize,
    ) {
        let mut bound = false;
        for run in &self.runs {
            if run.stage < first || run.stage > last {
                continue;
            }
            let Some(Some((pipeline, groups, _))) = self.pipelines.get(run.slot) else {
                continue;
            };
            // The texture this draw named, for its pipeline's own.
            let named = match run.texture.checked_sub(1) {
                None => None,
                Some(at) => match self.texture_groups.get(at) {
                    Some(Some((_, _, group))) => Some(group),
                    _ => continue,
                },
            };
            if !bound {
                bound = true;
                pass.set_vertex_buffer(0, self.vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            }
            pass.set_pipeline(pipeline);
            if let Some(Some(reference)) = self.stencil_refs.get(run.slot) {
                pass.set_stencil_reference(*reference);
            }
            pass.set_bind_group(0, &self.group, &[run.params]);
            for (index, group) in groups {
                let group = named.filter(|_| *index == 1).unwrap_or(group);
                pass.set_bind_group(*index, group, &[]);
            }
            pass.draw_indexed(run.quads.start * 6..run.quads.end * 6, 0, 0..1);
        }
    }
}

/// The bytes of one draw's values, which is also the alignment a dynamic offset needs.
const PARAMS_BYTES: u64 = std::mem::size_of::<Params>() as u64;

/// Group 0: the view, the frame and, at a dynamic offset, one draw's values.
fn bind_frame(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    [view, frame, params]: [&wgpu::Buffer; 3],
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Mod pipelines"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: view.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: frame.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: params,
                    offset: 0,
                    size: wgpu::BufferSize::new(PARAMS_BYTES),
                }),
            },
        ],
    })
}

fn gpu_refusal(built: &Built, error: &str) -> String {
    format!(
        "render pipeline {} from mod {} refused by the GPU: {error}",
        built.id, built.owner
    )
}

impl super::Renderer {
    /// Builds the mods' pipelines of the load this renderer is made for, before the load is
    /// published: the required ones the GPU refuses are the error, by id. A textured pipeline's
    /// sprite is looked up with `sprite` (its `[u0, v0, u1, v1]` in the entity atlas, the 2D
    /// atlas world primitives draw from), and a sprite it doesn't find refuses that pipeline.
    pub fn build_mod_pipelines(
        &mut self,
        set: &Pipelines,
        sprite: &dyn Fn(&str) -> Option<[f32; 4]>,
    ) -> Result<(), String> {
        let textures = TextureSources {
            queue: &self.queue,
            atlas: &self.entity_atlas,
            sprite,
        };
        // The GUI's first, so the world's verdict on a slot is the one that stands.
        let hud = &mut self.hud;
        hud.mod_pipelines
            .get_or_insert_with(|| ModPipelines::gui(&self.device, hud.format, hud.coverage))
            .build(&self.device, set, Some(textures))?;
        self.world_primitives
            .pipelines
            .build(&self.device, set, Some(textures))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_stencil_pipeline_follows_the_main_depth_format() {
        use crate::main_target::{PLAIN_DEPTH, STENCIL_DEPTH};
        let stencil = mod_api::PipelineStencil::write(7);
        let on = depth_stencil_state(STENCIL_DEPTH, WorldDepth::Tested, Some(stencil));
        assert_eq!(on.format, STENCIL_DEPTH);
        assert_eq!(on.stencil.front.pass_op, wgpu::StencilOperation::Replace);
        assert_eq!(on.stencil.front.compare, wgpu::CompareFunction::Always);
        assert_eq!((on.stencil.read_mask, on.stencil.write_mask), (0xff, 0xff));
        // No stencil format, or no stencil declared: stencil off, which keeps vanilla's state.
        let plain = depth_stencil_state(PLAIN_DEPTH, WorldDepth::Tested, Some(stencil));
        assert_eq!(plain.format, PLAIN_DEPTH);
        assert_eq!(plain.stencil, wgpu::StencilState::default());
        let none = depth_stencil_state(STENCIL_DEPTH, WorldDepth::Tested, None);
        assert_eq!(none.stencil, wgpu::StencilState::default());
        assert_eq!(none.depth_write_enabled, Some(false));
    }

    use super::*;
    use crate::gfx::world_primitives::{self, STAGES, WorldPrimitives};
    use glam::Vec3;
    use mod_api::{Identifier, RenderPipeline};

    const SIZE: u32 = 64;
    /// The frame before any quad: a quarter grey, stored as 64 in 8 bits.
    const CLEAR: f64 = 64.0 / 255.0;

    const PASS: &str =
        "fn pipeline_fragment(input: PipelineInput) -> vec4<f32> { return input.color; }";
    const HALF: &str = "fn pipeline_fragment(input: PipelineInput) -> vec4<f32> { return vec4<f32>(vec3<f32>(0.5), 1.0); }";
    const INPUTS: &str = "fn pipeline_fragment(input: PipelineInput) -> vec4<f32> {
    return vec4<f32>(step(0.5, input.uv.x), frame.time, step(0.5, input.uv.y), 1.0);
}";

    fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = crate::gfx::test_gpu::instance();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        pollster::block_on(adapter.request_device(&Default::default())).ok()
    }

    /// The load of `generation` with one optional pipeline for each shader, in slot order.
    fn load(generation: u64, shaders: &[(&str, PipelineBlend, WorldDepth)]) -> Pipelines {
        let registered: Vec<_> = (0..shaders.len())
            .map(|slot| {
                let id = Identifier::parse(&format!("test:p{slot}")).unwrap();
                RenderPipeline::new(id.clone(), id, shaders[slot].1, shaders[slot].2).optional()
            })
            .collect();
        Pipelines::build(&registered, generation, |file| {
            let slot: usize = file
                .strip_prefix("assets/test/shaders/pipeline/p")
                .and_then(|rest| rest.strip_suffix(".wgsl"))
                .unwrap()
                .parse()
                .unwrap();
            Ok(shaders[slot].0.to_owned())
        })
        .unwrap()
    }

    fn view_proj() -> Mat4 {
        crate::gfx::world_projection(70.0, 1.0, 512.0)
    }

    /// A quad facing the camera `z` blocks ahead of it, over the pixels `x0..x1`, `y0..y1` of
    /// the frame (y down), its texture coordinates spanning 0 to 1 and `color` as stored bytes.
    fn quad([x0, y0, x1, y1]: [f32; 4], z: f32, color: [u8; 4]) -> [PipelineVertex; 4] {
        let depth = view_proj().project_point3(Vec3::new(0.0, 0.0, -z)).z;
        let inverse = view_proj().inverse();
        let at = |x: f32, y: f32, uv: [f32; 2]| PipelineVertex {
            pos: inverse
                .project_point3(Vec3::new(
                    x / SIZE as f32 * 2.0 - 1.0,
                    1.0 - y / SIZE as f32 * 2.0,
                    depth,
                ))
                .to_array(),
            uv,
            color: u32::from_le_bytes(color),
        };
        [
            at(x0, y0, [0.0, 0.0]),
            at(x0, y1, [0.0, 1.0]),
            at(x1, y1, [1.0, 1.0]),
            at(x1, y0, [1.0, 0.0]),
        ]
    }

    /// Draws `batch`'s stages up to `last` over the cleared frame of `format`, behind a wall
    /// 5 blocks ahead, and reads the frame back as RGBA floats.
    fn render(
        (device, queue): &(wgpu::Device, wgpu::Queue),
        primitives: &mut WorldPrimitives,
        format: wgpu::TextureFormat,
        batch: Batch<'_>,
        last: usize,
    ) -> impl Fn(u32, u32) -> [f32; 4] + use<> {
        render_sampling((device, queue), primitives, format, batch, last, None)
    }

    /// [`render`] with `atlas` as the 2D atlas and as picture 5, the only one there is.
    fn render_sampling(
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        primitives: &mut WorldPrimitives,
        format: wgpu::TextureFormat,
        batch: Batch<'_>,
        last: usize,
        atlas: Option<&wgpu::TextureView>,
    ) -> impl Fn(u32, u32) -> [f32; 4] + use<> {
        let texture = |size: u32, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let color = texture(
            SIZE,
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let depth = texture(
            SIZE,
            crate::main_target::format(),
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let empty = texture(
            1,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let atlas = atlas.unwrap_or(&empty);
        let wall = view_proj().project_point3(Vec3::new(0.0, 0.0, -5.0)).z;
        if let Some(set) = batch.set {
            primitives.pipelines.build(device, set, None).unwrap();
        }
        let drawn = primitives.prepare(
            device,
            &mut |buffer, bytes| queue.write_buffer(buffer, 0, bytes),
            &world_primitives::Batch {
                pipelines: batch,
                ..Default::default()
            },
            view_proj(),
            [SIZE, SIZE],
            atlas,
        );
        primitives.bind_images(device, |id| (id == 5).then_some(atlas));
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let color_view = color.create_view(&Default::default());
            let depth_view = depth.create_view(&Default::default());
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: CLEAR,
                            g: CLEAR,
                            b: CLEAR,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(crate::main_target::attachment(
                    &depth_view,
                    wgpu::LoadOp::Clear(wall),
                    wgpu::StoreOp::Store,
                )),
                ..Default::default()
            });
            if drawn {
                primitives.draw_through(&mut pass, &mut 0, last);
            }
        }
        let float = format == wgpu::TextureFormat::Rgba16Float;
        let texel = if float { 8 } else { 4 };
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(SIZE * SIZE * texel),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            color.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * texel),
                    rows_per_image: None,
                },
            },
            color.size(),
        );
        queue.submit([encoder.finish()]);
        readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let bytes = readback.slice(..).get_mapped_range().unwrap().to_vec();
        move |x: u32, y: u32| {
            let i = ((y * SIZE + x) * texel) as usize;
            std::array::from_fn(|channel| {
                if float {
                    let at = i + channel * 2;
                    half::f16::from_le_bytes([bytes[at], bytes[at + 1]]).to_f32()
                } else {
                    f32::from(bytes[i + channel])
                }
            })
        }
    }

    /// A stencil request makes the main depth a stencil format and mod pipelines draw over it:
    /// one writes the stencil over the left half, one passes only where it is set. Runs in a
    /// process of its own, as the main target's format is the process's.
    #[test]
    fn a_stencil_request_gives_a_stencil_main_target_that_mod_pipelines_mask_over() {
        const CHILD: &str = "HORIZON_STENCIL_MAIN_TARGET_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "gfx::mod_pipelines::tests::a_stencil_request_gives_a_stencil_main_target_that_mod_pipelines_mask_over",
                    "--nocapture",
                ])
                .env(CHILD, "1")
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        use crate::main_target;
        assert_eq!(main_target::format(), main_target::PLAIN_DEPTH);
        main_target::register(&[mod_api::MainTargetRequest::Stencil]);
        let instance = crate::gfx::test_gpu::instance();
        let Some(adapter) = pollster::block_on(instance.request_adapter(&Default::default()))
            .ok()
            .filter(|a| a.features().contains(wgpu::Features::DEPTH32FLOAT_STENCIL8))
        else {
            eprintln!("no adapter with depth32float-stencil8: skipped");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: main_target::wanted_features(adapter.features()),
            ..Default::default()
        }))
        .unwrap();
        main_target::device_opened(device.features());
        assert_eq!(main_target::format(), main_target::STENCIL_DEPTH);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);

        let registered: Vec<_> = [
            mod_api::PipelineStencil::write(7),
            mod_api::PipelineStencil::test_equal(7),
        ]
        .into_iter()
        .enumerate()
        .map(|(slot, stencil)| {
            let id = Identifier::parse(&format!("test:p{slot}")).unwrap();
            RenderPipeline::new(
                id.clone(),
                id,
                PipelineBlend::Translucent,
                WorldDepth::Tested,
            )
            .with_stencil(stencil)
        })
        .collect();
        let set = Pipelines::build(&registered, 1, |_| Ok(PASS.to_owned())).unwrap();
        assert!(
            set.built().iter().all(Option::is_some),
            "stencil pipelines refused"
        );
        let grey = [128, 128, 128, 255];
        let white = [255; 4];
        let vertices = [
            quad([0.0, 0.0, 32.0, 64.0], 2.0, grey),
            quad([0.0, 0.0, 64.0, 64.0], 2.0, white),
        ]
        .concat();
        let run = |slot, quads| PipelineRun {
            slot,
            stage: 0,
            quads,
            params: 0,
            texture: 0,
        };
        let runs = [run(0, 1), run(1, 1)];
        let batch = Batch {
            set: Some(&set),
            vertices: &vertices,
            runs: &runs,
            params: &[],
            textures: &[],
            time: 0.0,
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut primitives = WorldPrimitives::new(&device, (format, false));
        let at = render(
            &(device.clone(), queue),
            &mut primitives,
            format,
            batch,
            STAGES - 1,
        );
        assert_near(
            at(16, 32),
            [255.0; 4],
            1.0,
            "where the stencil is set the masked quad draws",
        );
        assert_near(
            at(48, 32),
            [64.0, 64.0, 64.0, 255.0],
            0.0,
            "elsewhere it is masked out",
        );
        assert!(
            pollster::block_on(validation.pop()).is_none(),
            "validation error"
        );
    }

    fn assert_near(got: [f32; 4], expected: [f32; 4], tolerance: f32, what: &str) {
        assert!(
            got.iter()
                .zip(expected)
                .all(|(got, expected)| (got - expected).abs() <= tolerance),
            "{what}: got {got:?}, expected {expected:?}"
        );
    }

    /// One frame with every part of a pipeline's contract in its own corner. Expected bytes
    /// are vanilla's 2.2 encoding worked out by hand: linear 0.5 is 0.5^(1/2.2) = 0.7297,
    /// stored as 186.
    #[test]
    fn gpu_validation_failure_is_contained_and_invalidates_handle() {
        let _gpu = crate::gfx::test_gpu::lock();
        let Some((device, _)) = device() else {
            return;
        };
        let set = load(
            41,
            &[(PASS, PipelineBlend::Translucent, WorldDepth::Tested)],
        );
        let id = Identifier::parse("test:p0").unwrap();
        let handle = set.resolve(&id).unwrap();
        let renderer = ModPipelines::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let mut broken = set.built()[0].clone().unwrap();
        broken.owner = "owning_mod".into();
        assert_eq!(
            gpu_refusal(&broken, "compiler refusal"),
            "render pipeline test:p0 from mod owning_mod refused by the GPU: compiler refusal"
        );
        broken.shader = "not wgsl".into();
        assert!(renderer.pipeline(&device, &broken, None).is_err());
        assert!(set.invalidate(0));
        assert_eq!(set.resolve(&id), Err(mod_api::RenderPipelineError::Invalid));
        assert_eq!(set.slot(handle), Err(mod_api::RenderPipelineError::Invalid));
    }

    #[test]
    fn optional_gpu_refusal_is_published_only_once() {
        let _gpu = crate::gfx::test_gpu::lock();
        let Some((device, _)) = device() else {
            return;
        };
        let set = load(
            41,
            &[(PASS, PipelineBlend::Translucent, WorldDepth::Tested)],
        );
        let id = Identifier::parse("test:p0").unwrap();
        let handle = set.resolve(&id).unwrap();
        let mut renderer = ModPipelines::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        renderer
            .build_with(&set, |_, _| Err("injected refusal".into()))
            .unwrap();
        assert_eq!(renderer.generation, 41);
        assert!(renderer.pipelines[0].is_none());
        assert_eq!(set.slot(handle), Err(mod_api::RenderPipelineError::Invalid));
        assert!(!set.invalidate(0));
        renderer
            .build_with(&set, |_, _| panic!("already compiled"))
            .unwrap();
    }

    #[test]
    fn a_later_successful_build_makes_a_refused_slot_usable_again() {
        let _gpu = crate::gfx::test_gpu::lock();
        let Some((device, _)) = device() else {
            return;
        };
        let set = load(
            41,
            &[(PASS, PipelineBlend::Translucent, WorldDepth::Tested)],
        );
        let id = Identifier::parse("test:p0").unwrap();
        let handle = set.resolve(&id).unwrap();
        let mut refusing = ModPipelines::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        refusing
            .build_with(&set, |_, _| Err("injected refusal".into()))
            .unwrap();
        assert_eq!(set.slot(handle), Err(mod_api::RenderPipelineError::Invalid));
        let mut recovered = ModPipelines::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        recovered.build(&device, &set, None).unwrap();
        assert!(recovered.pipelines[0].is_some());
        assert_eq!(set.slot(handle), Ok(0));
        assert!(set.resolve(&id).is_ok());
    }

    #[test]
    fn required_gpu_failure_does_not_publish_and_mixed_success_does() {
        let _gpu = crate::gfx::test_gpu::lock();
        let Some((device, _)) = device() else {
            return;
        };
        let set = load(
            41,
            &[(PASS, PipelineBlend::Translucent, WorldDepth::Tested)],
        );
        let mut renderer = ModPipelines::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        renderer.build(&device, &set, None).unwrap();
        let shaders = [
            (PASS, PipelineBlend::Translucent, WorldDepth::Tested),
            (PASS, PipelineBlend::Translucent, WorldDepth::Tested),
        ];
        let mut registered: Vec<_> = (0..shaders.len())
            .map(|slot| {
                let id = Identifier::parse(&format!("test:p{slot}")).unwrap();
                RenderPipeline::new(id.clone(), id, shaders[slot].1, shaders[slot].2).optional()
            })
            .collect();
        registered[0].optional = false;
        let next = Pipelines::build(&registered, 42, |_| Ok(PASS.to_owned())).unwrap();
        let id = Identifier::parse("test:p0").unwrap();
        let handle = next.resolve(&id).unwrap();
        let error = renderer
            .build_with(&next, |_, _| Err("injected refusal".into()))
            .unwrap_err();
        assert_eq!(
            error,
            "required render pipeline test:p0 from mod  refused by the GPU: injected refusal"
        );
        assert_eq!(renderer.generation, 41);
        assert_eq!(renderer.pipelines.len(), 1);
        assert_eq!(next.slot(handle), Ok(0));
        assert!(next.resolve(&Identifier::parse("test:p1").unwrap()).is_ok());
        renderer.build(&device, &next, None).unwrap();
        assert_eq!(renderer.generation, 42);
        assert_eq!(renderer.pipelines.len(), 2);
        assert!(renderer.pipelines.iter().all(Option::is_some));
    }

    #[test]
    fn pipelines_convert_colour_both_ways_and_keep_their_blend_depth_and_stage() {
        let _gpu = crate::gfx::test_gpu::lock();
        let Some(gpu) = device() else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        use PipelineBlend::{Additive, Translucent};
        use WorldDepth::{Tested, ThroughWalls};
        let set = load(
            3,
            &[
                (PASS, Translucent, Tested),
                (HALF, Translucent, ThroughWalls),
                // Refused by the load: the pipelines after it still draw.
                ("fn nothing() {}", Translucent, Tested),
                (HALF, Additive, Tested),
                (INPUTS, Translucent, Tested),
            ],
        );
        assert!(set.built()[2].is_none());
        let grey = [128, 128, 128, 255];
        let white = [255; 4];
        let vertices = [
            // Top left: a grey quad returned as it came, in front of the wall and behind it.
            quad([0.0, 0.0, 16.0, 32.0], 2.0, grey),
            quad([16.0, 0.0, 32.0, 32.0], 10.0, grey),
            // Top right: linear 0.5 through walls, at a later stage.
            quad([32.0, 0.0, 64.0, 32.0], 10.0, white),
            // Bottom left: linear 0.5 added to the frame.
            quad([0.0, 32.0, 32.0, 64.0], 2.0, white),
            // Bottom right: the texture coordinate and the frame's time.
            quad([32.0, 32.0, 64.0, 64.0], 2.0, white),
        ]
        .concat();
        let run = |slot, stage, quads| PipelineRun {
            slot,
            stage,
            quads,
            params: 0,
            texture: 0,
        };
        let runs = [run(0, 0, 2), run(1, 2, 1), run(3, 0, 1), run(4, 0, 1)];
        let batch = Batch {
            set: Some(&set),
            vertices: &vertices,
            runs: &runs,
            params: &[],
            textures: &[],
            time: 1.0,
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut primitives = WorldPrimitives::new(&gpu.0, (format, false));

        let at = render(&gpu, &mut primitives, format, batch, STAGES - 1);
        let clear = [64.0, 64.0, 64.0, 255.0];
        assert_near(
            at(8, 16),
            [128.0, 128.0, 128.0, 255.0],
            1.0,
            "decoded on the way in and encoded on the way out, a colour comes back as it was",
        );
        assert_near(
            at(24, 16),
            clear,
            0.0,
            "depth tested: hidden behind the wall",
        );
        assert_near(
            at(48, 16),
            [186.0, 186.0, 186.0, 255.0],
            1.0,
            "linear 0.5 through walls",
        );
        assert_near(
            at(16, 48),
            [250.0, 250.0, 250.0, 255.0],
            1.0,
            "additive: 186 over the frame's 64",
        );
        assert_near(
            at(40, 40),
            [0.0, 255.0, 0.0, 255.0],
            0.0,
            "the quad's first quarter: uv under 0.5, time 1",
        );
        assert_near(
            at(56, 56),
            [255.0, 255.0, 255.0, 255.0],
            0.0,
            "the quad's last quarter: uv over 0.5",
        );

        // Only the first stage: the later stage's quad is not drawn yet.
        let at = render(&gpu, &mut primitives, format, batch, 0);
        assert_near(
            at(48, 16),
            clear,
            0.0,
            "a later stage's quad waits for its stage",
        );
        assert_near(
            at(8, 16),
            [128.0, 128.0, 128.0, 255.0],
            1.0,
            "the first stage draws",
        );
    }

    /// In a float frame light above white survives, stored as vanilla encodes it (linear 2.0
    /// is 2^(1/2.2) = 1.37035), and a new load's shader replaces the old one's pipeline.
    #[test]
    fn a_float_frame_keeps_light_above_white_and_a_reload_builds_the_new_shader() {
        let _gpu = crate::gfx::test_gpu::lock();
        let Some(gpu) = device() else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let bright = "fn pipeline_fragment(input: PipelineInput) -> vec4<f32> { return vec4<f32>(2.0, 1.0, 0.0, 1.0); }";
        let green = "fn pipeline_fragment(input: PipelineInput) -> vec4<f32> { return vec4<f32>(0.0, 1.0, 0.0, 1.0); }";
        let state = (PipelineBlend::Translucent, WorldDepth::Tested);
        let vertices = quad([0.0, 0.0, 64.0, 64.0], 2.0, [255; 4]);
        let runs = [PipelineRun {
            slot: 0,
            stage: 4,
            quads: 1,
            params: 0,
            texture: 0,
        }];
        let format = wgpu::TextureFormat::Rgba16Float;
        let mut primitives = WorldPrimitives::new(&gpu.0, (format, false));
        let mut draw = |set: &Pipelines| {
            let batch = Batch {
                set: Some(set),
                vertices: &vertices,
                runs: &runs,
                params: &[],
                textures: &[],
                time: 0.0,
            };
            render(&gpu, &mut primitives, format, batch, STAGES - 1)(32, 32)
        };

        let before = load(1, &[(bright, state.0, state.1)]);
        assert_near(
            draw(&before),
            [1.37035, 1.0, 0.0, 1.0],
            0.002,
            "linear 2.0 in a float frame",
        );
        let after = load(2, &[(green, state.0, state.1)]);
        assert_near(
            draw(&after),
            [0.0, 1.0, 0.0, 1.0],
            0.002,
            "the reloaded shader",
        );
    }

    /// A textured pipeline samples a 2x1 sprite's two texels across its quad, and one naming
    /// half the atlas samples only that sprite's part, repeating it past 1. A sprite the
    /// atlas lacks refuses the optional pipeline, and an untextured one in the same load still
    /// draws as before. Expected bytes: stored red and green stay 255 through decode and encode.
    #[test]
    fn textured_pipelines_sample_their_file_or_their_sprite() {
        use mod_api::PipelineTexture;
        use wgpu::util::DeviceExt;
        let _gpu = crate::gfx::test_gpu::lock();
        let Some(gpu) = device() else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let (device, queue) = (&gpu.0, &gpu.1);
        let sample = "fn pipeline_fragment(input: PipelineInput) -> vec4<f32> { return pipeline_texture(input.uv); }";
        let id = |slot: usize| Identifier::parse(&format!("test:p{slot}")).unwrap();
        let state = (PipelineBlend::Translucent, WorldDepth::Tested);
        let pipeline = |slot| RenderPipeline::new(id(slot), id(slot), state.0, state.1).optional();
        let registered = [
            // A 2x1 sprite, the whole atlas: red on the left, green on the right.
            pipeline(0).textured(PipelineTexture::Sprite(id(0))),
            // The atlas's right half, green.
            pipeline(1).textured(PipelineTexture::Sprite(id(1))),
            pipeline(2).textured(PipelineTexture::Sprite(
                Identifier::parse("test:none").unwrap(),
            )),
            pipeline(3),
        ];
        let red_green = vec![255, 0, 0, 255, 0, 255, 0, 255];
        let set = Pipelines::build(&registered, 7, |file| {
            Ok(if file.ends_with("p3.wgsl") {
                PASS
            } else {
                sample
            }
            .to_owned())
        })
        .unwrap();
        let atlas = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: 2,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &red_green,
        );
        let atlas = atlas.create_view(&Default::default());
        let sprite = |name: &str| match name {
            "test:p0" => Some([0.0, 0.0, 1.0, 1.0]),
            "test:p1" => Some([0.5, 0.0, 1.0, 1.0]),
            _ => None,
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut primitives = WorldPrimitives::new(device, (format, false));
        let sources = TextureSources {
            queue,
            atlas: &atlas,
            sprite: &sprite,
        };
        primitives
            .pipelines
            .build(device, &set, Some(sources))
            .unwrap();
        assert_eq!(
            set.resolve(&id(2)),
            Err(mod_api::RenderPipelineError::Invalid),
            "a sprite the atlas lacks"
        );
        assert!(set.textured(0) && !set.textured(3) && !set.textured(9));
        assert!(
            !primitives.pipelines.pipelines[0]
                .as_ref()
                .unwrap()
                .1
                .is_empty()
        );
        assert!(
            primitives.pipelines.pipelines[3]
                .as_ref()
                .unwrap()
                .1
                .is_empty()
        );
        let mut vertices = Vec::new();
        for (row, slot) in [(0.0, 0), (16.0, 1), (32.0, 3)] {
            let mut quad = quad([0.0, row, 64.0, row + 16.0], 2.0, [255, 255, 255, 255]);
            if slot == 1 {
                // Twice across: the sprite repeats.
                quad.iter_mut().for_each(|v| v.uv[0] *= 2.0);
            }
            vertices.extend(quad);
        }
        // The draw's own textures: the atlas's green half for a pipeline of the whole, a picture
        // for one of the green half, and a picture that is not there.
        for x in [0.0, 20.0, 40.0] {
            vertices.extend(quad([x, 48.0, x + 20.0, 64.0], 2.0, [255; 4]));
        }
        let textures = [
            DrawTexture::Atlas([0.5, 0.0, 1.0, 1.0]),
            DrawTexture::Picture(5),
            DrawTexture::Picture(6),
        ];
        let runs =
            [(0, 0), (1, 0), (3, 0), (0, 1), (1, 2), (0, 3)].map(|(slot, texture)| PipelineRun {
                slot,
                stage: 4,
                quads: 1,
                params: 0,
                texture,
            });
        let pixel = render_sampling(
            (device, queue),
            &mut primitives,
            format,
            Batch {
                set: Some(&set),
                vertices: &vertices,
                runs: &runs,
                params: &[],
                textures: &textures,
                time: 0.0,
            },
            STAGES - 1,
            Some(&atlas),
        );
        let (red, green) = ([255.0, 0.0, 0.0, 255.0], [0.0, 255.0, 0.0, 255.0]);
        assert_near(pixel(8, 8), red, 1.0, "the 2x1 sprite's left texel");
        assert_near(pixel(56, 8), green, 1.0, "the 2x1 sprite's right texel");
        assert_near(pixel(8, 24), green, 1.0, "the sprite, not the atlas's red");
        assert_near(pixel(40, 24), green, 1.0, "the sprite repeated");
        assert_near(pixel(8, 40), [255.0; 4], 1.0, "the untextured pipeline");
        assert_near(pixel(4, 56), green, 1.0, "the atlas part the draw named");
        assert_near(pixel(24, 56), red, 1.0, "the picture's left texel");
        assert_near(pixel(36, 56), green, 1.0, "the picture's right texel");
        assert_near(pixel(50, 56), pixel(63, 63), 1.0, "no picture, no quad");
    }

    /// Each draw reads the values it came with, a draw without any reads zeros, and a file's
    /// images come as stored: their texels are bytes, not light.
    #[test]
    fn a_draw_brings_its_values_and_a_file_its_images() {
        let _gpu = crate::gfx::test_gpu::lock();
        let Some(gpu) = device() else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let id = Identifier::parse("test:p0").unwrap();
        let pipeline = RenderPipeline::new(
            id.clone(),
            id,
            PipelineBlend::Translucent,
            WorldDepth::Tested,
        );
        // The first image's texel in red and blue, scaled by the draw's last value.
        let text = "//!texture test:textures/a.png
//!texture test:textures/b.png
fn pipeline_fragment(input: PipelineInput) -> vec4<f32> {
    let a = pipeline_image(0u, input.uv);
    let b = pipeline_image(1u, input.uv);
    return horizon_decode_rgba(vec4<f32>(a.r, b.g, pipeline_image_size(0u).x / 2.0, 1.0) * pipeline_params[15]);
}";
        let set = Pipelines::build_for(
            &[pipeline],
            21,
            crate::main_target::format(),
            |_| Ok(text.to_owned()),
            |image| {
                let texel = if image.path().ends_with("a.png") {
                    100
                } else {
                    200
                };
                Ok(BuiltImage {
                    size: [2, 1],
                    rgba: [texel, texel, texel, 255, 0, 0, 0, 255].to_vec(),
                    flags: Default::default(),
                })
            },
        )
        .unwrap();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut primitives = WorldPrimitives::new(&gpu.0, (format, false));
        let atlas = gpu
            .0
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: Default::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let sources = TextureSources {
            queue: &gpu.1,
            atlas: &atlas,
            sprite: &|_| None,
        };
        primitives
            .pipelines
            .build(&gpu.0, &set, Some(sources))
            .unwrap();
        let rows = [0.0, 16.0, 32.0]
            .map(|y| quad([0.0, y, 64.0, y + 16.0], 2.0, [255; 4]))
            .concat();
        let values = |scale: f32| {
            let mut values = Params::default();
            values[15] = [scale, scale, scale, 1.0];
            values
        };
        let runs = [1, 2, 0].map(|params| PipelineRun {
            slot: 0,
            stage: 0,
            quads: 1,
            params,
            texture: 0,
        });
        let at = render(
            &gpu,
            &mut primitives,
            format,
            Batch {
                set: Some(&set),
                vertices: &rows,
                runs: &runs,
                params: &[values(1.0), values(0.5)],
                textures: &[],
                time: 0.0,
            },
            STAGES - 1,
        );
        assert_near(at(8, 8), [100.0, 200.0, 255.0, 255.0], 1.0, "as stored");
        assert_near(at(56, 8), [0.0, 0.0, 255.0, 255.0], 1.0, "the next texel");
        assert_near(
            at(8, 24),
            [50.0, 100.0, 127.5, 255.0],
            1.5,
            "its own values",
        );
        let clear = [64.0, 64.0, 64.0, 255.0];
        assert_near(at(8, 40), clear, 0.0, "no values: alpha 0, nothing drawn");
    }

    /// A pipeline that uses its line draw mode for the GUI draws its GUI vertices as one-pixel
    /// lines; the same pipeline without the flag takes them as quads, as vanilla's GUI does.
    #[test]
    fn gui_draws_take_the_pipeline_draw_mode_only_when_it_asks() {
        use crate::hud::{Blend, HudBatch};
        use mod_api::PipelineDrawMode::{Lines, Quads, Triangles};
        use wgpu::util::DeviceExt;
        let _gpu = crate::gfx::test_gpu::lock();
        let Some((device, queue)) = device() else {
            return;
        };
        let lines = |id: &str| {
            let id = Identifier::parse(id).unwrap();
            RenderPipeline::new(
                id.clone(),
                id,
                PipelineBlend::Translucent,
                WorldDepth::Tested,
            )
            .with_draw_mode(Lines)
        };
        let registered = [
            lines("test:p0").with_use_pipeline_draw_mode_for_gui(true),
            lines("test:p1"),
        ];
        let set = Pipelines::build(&registered, 7, |_| Ok(PASS.to_owned())).unwrap();
        let modes: Vec<_> = set
            .built()
            .iter()
            .map(|b| b.as_ref().unwrap().gui_mode)
            .collect();
        assert_eq!(modes, [Lines, Quads]);

        let mut gui = ModPipelines::gui(&device, wgpu::TextureFormat::Rgba8Unorm, false);
        gui.build(&device, &set, None).unwrap();
        // The HDR lane's HUD also builds each one's variant writing HUD coverage.
        let mut covered = ModPipelines::gui(&device, wgpu::TextureFormat::Rgba8Unorm, true);
        covered.build(&device, &set, None).unwrap();
        assert!(
            covered
                .pipelines
                .iter()
                .all(|p| p.as_ref().unwrap().2.is_some())
        );
        gui.prepare_gui(
            |b, bytes| queue.write_buffer(b, 0, bytes),
            [SIZE; 2],
            1.0,
            0.0,
        );
        let white = crate::hud::rgba(255, 255, 255, 255);
        let mut batch = HudBatch::scratch([SIZE; 2]);
        batch.pipeline_vertices(
            0,
            7,
            Lines,
            &[
                ([8.0, 20.5], [0.0; 2], white),
                ([56.0, 20.5], [0.0; 2], white),
            ],
        );
        let corners = [[8.0, 40.0], [8.0, 56.0], [56.0, 56.0], [56.0, 40.0]];
        batch.pipeline_vertices(1, 7, Quads, &corners.map(|p| (p, [0.0; 2], white)));
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&batch.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let view = color.create_view(&Default::default());
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_vertex_buffer(0, vertices.slice(..));
            for (range, blend) in batch.runs() {
                let Blend::ModPipeline {
                    slot,
                    generation,
                    mode,
                    ..
                } = blend
                else {
                    panic!("only pipeline draws: {blend:?}");
                };
                assert!(!gui.draw_gui(
                    &mut pass,
                    (slot, generation, Triangles),
                    range.clone(),
                    false
                ));
                assert!(gui.draw_gui(&mut pass, (slot, generation, mode), range, false));
            }
        }
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(SIZE * SIZE * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            color.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: None,
                },
            },
            color.size(),
        );
        queue.submit([encoder.finish()]);
        readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let bytes = readback.slice(..).get_mapped_range().unwrap().to_vec();
        let red = |x: u32, y: u32| bytes[((y * SIZE + x) * 4) as usize];
        assert_eq!(red(32, 20), 255, "the line");
        assert_eq!(
            (red(32, 19), red(32, 21), red(32, 30)),
            (0, 0, 0),
            "one pixel wide"
        );
        assert_eq!((red(32, 48), red(10, 42)), (255, 255), "the quad is filled");
    }
}
