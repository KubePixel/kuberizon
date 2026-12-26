//! On-demand GUI pictures. The atlas keeps weak references; only a frame and
//! the renderer keep decoded pixels/textures alive, so leaving the screen frees both.
use super::*;
use std::sync::{
    Mutex, Weak,
    atomic::{AtomicU64, Ordering},
};

pub struct Picture {
    pub(super) id: u64,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) flags: TextureFlags,
    /// RGBA8, rows top to bottom. Only a mod's dynamic texture writes them again.
    pixels: Mutex<Vec<u8>>,
    /// The parts (x, y, width, height) written since the GPU last took them.
    dirty: Mutex<Vec<[u32; 4]>>,
}

/// Written parts kept apart; past them the whole picture uploads again.
const DIRTY_PARTS: usize = 1024;

impl Picture {
    pub(super) fn new(
        [width, height]: [u32; 2],
        pixels: Vec<u8>,
        flags: TextureFlags,
    ) -> Arc<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Arc::new(Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            flags,
            pixels: Mutex::new(pixels),
            dirty: Default::default(),
        })
    }
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn size(&self) -> [u32; 2] {
        [self.width, self.height]
    }
    fn whole(&self) -> [u32; 4] {
        [0, 0, self.width, self.height]
    }
    /// The GPU lacks `part` from now on.
    fn mark(&self, part: [u32; 4]) {
        let whole = self.whole();
        let mut dirty = self.dirty.lock().unwrap();
        if part == whole || dirty.len() >= DIRTY_PARTS {
            dirty.clear();
            dirty.push(whole);
        } else if !dirty.contains(&whole) && !dirty.contains(&part) {
            dirty.push(part);
        }
    }
    pub(super) fn mark_whole(&self) {
        self.mark(self.whole());
    }
    /// New pixels for `part`, which lies inside the picture and has as many as `rgba`.
    pub(super) fn write(&self, part: [u32; 4], rgba: &[u8]) {
        let [x, y, w, _] = part.map(|v| v as usize);
        let stride = self.width as usize * 4;
        let mut pixels = self.pixels.lock().unwrap();
        for (row, src) in rgba.chunks_exact(w * 4).enumerate() {
            pixels[(y + row) * stride + x * 4..][..w * 4].copy_from_slice(src);
        }
        self.mark(part);
    }
    /// The parts to upload, told once.
    pub(super) fn take_dirty(&self) -> Vec<[u32; 4]> {
        std::mem::take(&mut self.dirty.lock().unwrap())
    }
    /// The pixels of `part`, in rows of `width` texels and `height` rows: past the part, clear.
    pub(super) fn part(&self, part: [u32; 4], [width, height]: [u32; 2]) -> Vec<u8> {
        let [x, y, w, h] = part.map(|v| v as usize);
        let (stride, row_bytes) = (self.width as usize * 4, width as usize * 4);
        let pixels = self.pixels.lock().unwrap();
        let mut out = vec![0; row_bytes * height as usize];
        for row in 0..h {
            out[row * row_bytes..][..w * 4]
                .copy_from_slice(&pixels[(y + row) * stride + x * 4..][..w * 4]);
        }
        out
    }
}

#[derive(Default)]
pub(super) struct Cache {
    roots: Vec<crate::resource_source::ResourceSource>,
    entries: HashMap<String, Option<Weak<Picture>>>,
    /// Client mods' dynamic textures the atlas page doesn't hold, by id (`dynamic_textures`).
    own: HashMap<String, Arc<Picture>>,
}

impl Cache {
    pub(super) fn new(
        root: &crate::resource_source::ResourceSource,
        defaults: &crate::resource_source::ResourceSource,
    ) -> Self {
        Self {
            roots: vec![root.clone(), defaults.clone()],
            ..Default::default()
        }
    }
    fn get(&mut self, name: &str) -> Option<Arc<Picture>> {
        if let Some(own) = self.own.get(name) {
            return Some(own.clone());
        }
        if let Some(cached) = self.entries.get(name) {
            let weak = cached.as_ref()?;
            if let Some(image) = weak.upgrade() {
                return Some(image);
            }
        }
        let image = self
            .roots
            .iter()
            .find_map(|root| {
                let path = crate::atlas_sources::texture_resource(name, "textures");
                let image = decode_resource(root, &path).ok()?;
                let flags = root
                    .read_to_string(&format!("{path}.mcmeta"))
                    .ok()
                    .as_deref()
                    .and_then(TextureFlags::from_mcmeta)
                    .unwrap_or_default();
                Some((image, flags))
            })
            .map(|((width, height, pixels), flags)| Picture::new([width, height], pixels, flags));
        self.entries
            .insert(name.into(), image.as_ref().map(Arc::downgrade));
        image
    }
}

impl HudAtlas {
    /// The dynamic texture `name`, when it has a texture of its own rather than a place here.
    pub fn own_image(&self, name: &str) -> Option<Arc<Picture>> {
        self.pictures.lock().unwrap().own.get(name).cloned()
    }
    /// Names a dynamic texture with a texture of its own, or takes the name back.
    pub(super) fn name_own_image(&mut self, name: &str, image: Option<Arc<Picture>>) {
        let own = &mut self.pictures.get_mut().unwrap().own;
        match image {
            Some(image) => drop(own.insert(name.into(), image)),
            None => drop(own.remove(name)),
        }
    }
}

/// A picture on the GPU.
pub(super) struct Uploaded {
    /// Kept for its pixels while the texture lives: a lost upload is made again from them.
    _picture: Arc<Picture>,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl HudBatch {
    /// Draw a full GUI picture at its exact place in the HUD's ordered runs.
    pub fn picture(
        &mut self,
        atlas: &HudAtlas,
        name: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        tint: u32,
    ) {
        self.picture_part(atlas, name, None, [x, y, w, h], tint);
    }

    /// Part `src` (`[x, y, w, h]` in the picture's own pixels; all of it for None) of the
    /// standalone texture `name` (`ns:gui/title`, its own GPU texture loaded on first use as
    /// `TextureManager` binds one), stretched into `dst`. False when there is no such texture.
    pub fn picture_part(
        &mut self,
        atlas: &HudAtlas,
        name: &str,
        src: Option<[f32; 4]>,
        [x, y, w, h]: [f32; 4],
        tint: u32,
    ) -> bool {
        let Some(picture) = atlas.pictures.lock().unwrap().get(name) else {
            return false;
        };
        let (pw, ph) = (picture.width as f32, picture.height as f32);
        let [sx, sy, sw, sh] = src.unwrap_or([0.0, 0.0, pw, ph]);
        let start = self.vertices.len();
        self.rect_uv(
            x,
            y,
            w,
            h,
            Rect {
                u0: sx / pw,
                v0: sy / ph,
                u1: (sx + sw) / pw,
                v1: (sy + sh) / ph,
                w: picture.width,
                h: picture.height,
            },
            tint,
        );
        self.blend_since(start, Blend::Picture(picture.id));
        if !self.pictures.iter().any(|p| p.id == picture.id) {
            self.pictures.push(picture);
        }
        true
    }

    /// `GuiGraphicsExtractor.blit`: the source rectangle and target size are independent.
    /// The native path uses atlas UVs. A pack's `GUI_TEXTURED` program instead receives
    /// `BlitRenderState`'s one quad with the original texture alone bound as `Sampler0`.
    #[allow(clippy::too_many_arguments)]
    pub fn pack_blit(
        &mut self,
        atlas: &HudAtlas,
        texture: &str,
        [x, y, w, h]: [f32; 4],
        [u, v, sw, sh]: [f32; 4],
        [tw, th]: [f32; 2],
        color: u32,
        native: impl FnOnce(&mut Self),
    ) {
        let start = self.vertices.len();
        native(self);
        if atlas.blit_shader.is_none() || w <= 0.0 || h <= 0.0 {
            return;
        }
        let Some(picture) = atlas.pictures.lock().unwrap().get(texture) else {
            return;
        };
        self.blend_since(start, Blend::PackBlitNative(picture.id));
        let start = self.vertices.len();
        self.core_quad(
            [[x, y], [x, y + h], [x + w, y + h], [x + w, y]],
            [
                [u / tw, v / th],
                [u / tw, (v + sh) / th],
                [(u + sw) / tw, (v + sh) / th],
                [(u + sw) / tw, v / th],
            ],
            [color; 4],
        );
        self.blend_since(start, Blend::PackBlit(picture.id));
        if !self.pictures.iter().any(|p| p.id == picture.id) {
            self.pictures.push(picture);
        }
    }

    /// `GuiGraphicsExtractor.innerBlit` for a standalone texture's region, not a GUI atlas sprite.
    /// The fallback keeps the baked atlas sample, cut as `dims` says; it never loads the
    /// standalone image.
    pub fn texture_blit(
        &mut self,
        atlas: &HudAtlas,
        texture: &str,
        dest: [f32; 4],
        source: [f32; 2],
        dims: [f32; 2],
    ) {
        self.texture_blit_cut(atlas, texture, dest, source, dims, false);
    }

    /// [`Self::texture_blit`] of an image with a GPU texture of its own ([`HudAtlas::own_image`]);
    /// false, with nothing drawn, for any other name.
    pub fn own_image_blit(
        &mut self,
        atlas: &HudAtlas,
        name: &str,
        dest: [f32; 4],
        [u, v]: [f32; 2],
        [tw, th]: [f32; 2],
    ) -> bool {
        let Some(image) = atlas.own_image(name) else {
            return false;
        };
        let [sx, sy] = [image.size()[0] as f32 / tw, image.size()[1] as f32 / th];
        let src = [u * sx, v * sy, dest[2] * sx, dest[3] * sy];
        self.picture_part(atlas, name, Some(src), dest, u32::MAX)
    }

    /// [`Self::texture_blit`] whose fallback cuts the baked sprite by its own pixel size
    /// (`Rect.w`, `Rect.h`), as these screens always did; only the pack's shader gets `dims`.
    pub fn texture_blit_baked(
        &mut self,
        atlas: &HudAtlas,
        texture: &str,
        dest: [f32; 4],
        source: [f32; 2],
        dims: [f32; 2],
    ) {
        self.texture_blit_cut(atlas, texture, dest, source, dims, true);
    }

    fn texture_blit_cut(
        &mut self,
        atlas: &HudAtlas,
        texture: &str,
        dest: [f32; 4],
        [u, v]: [f32; 2],
        dims: [f32; 2],
        baked: bool,
    ) {
        let [x, y, w, h] = dest;
        self.pack_blit(
            atlas,
            texture,
            dest,
            [u, v, w, h],
            dims,
            u32::MAX,
            |batch| {
                if let Some(mut r) = atlas.sprites.get(texture).copied() {
                    let [tw, th] = if baked {
                        [r.w as f32, r.h as f32]
                    } else {
                        dims
                    };
                    let (du, dv) = ((r.u1 - r.u0) / tw, (r.v1 - r.v0) / th);
                    r.u0 += u * du;
                    r.v0 += v * dv;
                    r.u1 = r.u0 + w * du;
                    r.v1 = r.v0 + h * dv;
                    batch.rect_uv(x, y, w, h, r, u32::MAX);
                }
            },
        );
    }
}

impl HudRenderer {
    /// The texture of picture `id`, when the batch `prepare` last took holds it.
    pub fn picture_view(&self, id: u64) -> Option<&wgpu::TextureView> {
        Some(&self.pictures.get(&id)?.view)
    }

    pub(super) fn draw_picture(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        id: u64,
        range: std::ops::Range<u32>,
        coverage: bool,
    ) {
        let group = self.pictures.get(&id).map(|p| &p.group);
        let pip = group.is_none().then(|| self.pip_group(id)).flatten();
        if let Some(group) = group.or(pip) {
            pass.set_bind_group(0, group, &[]);
            // An element's texture holds premultiplied colour (its pass blends into a cleared target).
            let pipeline = if pip.is_some() {
                &self.premultiplied_pipeline
            } else {
                &self.pipeline
            };
            pass.set_pipeline(pipeline.get(coverage));
            pass.draw(range, 0..1);
            pass.set_bind_group(0, &self.group, &[]);
        }
    }

    pub(super) fn prepare_pictures(
        &mut self,
        device: &wgpu::Device,
        uploads: &mut crate::gfx::upload::Uploads,
        encoder: &mut wgpu::CommandEncoder,
        batch: &HudBatch,
    ) {
        self.pictures
            .retain(|id, _| batch.pictures.iter().any(|p| p.id == *id));
        self.pack_blit_groups
            .retain(|id, _| batch.pictures.iter().any(|p| p.id == *id));
        for picture in &batch.pictures {
            if picture.width > device.limits().max_texture_dimension_2d
                || picture.height > device.limits().max_texture_dimension_2d
            {
                continue;
            }
            if let Some(uploaded) = self.pictures.get(&picture.id) {
                for part in picture.take_dirty() {
                    let [x, y, w, h] = part;
                    let mut target = uploaded.texture.as_image_copy();
                    target.origin = wgpu::Origin3d { x, y, z: 0 };
                    uploads.texture(encoder, target, w, h, &picture.part(part, [w, h]));
                }
                continue;
            }
            // The whole of it goes up below.
            picture.take_dirty();
            self.pictures.entry(picture.id).or_insert_with(|| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("GUI picture"),
                    size: wgpu::Extent3d {
                        width: picture.width,
                        height: picture.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                uploads.texture(
                    encoder,
                    texture.as_image_copy(),
                    picture.width,
                    picture.height,
                    &picture.pixels.lock().unwrap(),
                );
                let view = texture.create_view(&Default::default());
                let filter = if picture.flags.blur {
                    wgpu::FilterMode::Linear
                } else {
                    wgpu::FilterMode::Nearest
                };
                let address = if picture.flags.clamp {
                    wgpu::AddressMode::ClampToEdge
                } else {
                    wgpu::AddressMode::Repeat
                };
                let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                    mag_filter: filter,
                    min_filter: filter,
                    address_mode_u: address,
                    address_mode_v: address,
                    ..Default::default()
                });
                if let Some(pack) = &self.pack_blit {
                    self.pack_blit_groups
                        .insert(picture.id, pack.texture_group(device, &view, &sampler));
                }
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("GUI picture"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(&self.atlas_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 6,
                            resource: wgpu::BindingResource::TextureView(&self.atlas_view),
                        },
                    ],
                });
                Uploaded {
                    _picture: picture.clone(),
                    texture,
                    view,
                    group,
                }
            });
        }
    }
}

#[cfg(test)]
mod tests;
