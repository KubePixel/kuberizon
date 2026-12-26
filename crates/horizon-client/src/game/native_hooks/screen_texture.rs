use super::*;

impl Game<'_> {
    /// A stock screen's texture is about to draw: the mods' replacement for it.
    pub(in crate::game) fn native_screen_texture(
        &self,
        call: mod_api::__private::ScreenTextureCall<'_>,
    ) {
        self.fire_screen_texture(call);
    }
    /// The atlas sprite the mods draw in place of a stock screen's `texture`, and none for the
    /// screen's own.
    pub(in crate::game) fn replaced_screen_texture(&self, texture: &str) -> Option<String> {
        if !mod_api::__private::listened(mod_api::HookId::ScreenTexture) {
            return None;
        }
        let mut replacement = None;
        self.native_screen_texture(mod_api::__private::ScreenTextureCall {
            texture,
            replacement: &mut replacement,
        });
        replacement
            .map(|name| horizon_client::item_render::sprite_name(&name).to_owned())
            .filter(|name| {
                let atlas = &self.gui.atlas;
                atlas.sprites.contains_key(name) || atlas.own_image(name).is_some()
            })
    }
    /// `blit` of a stock screen's `texture`, or of what a mod gives in its place: `dims` is the
    /// texture's size, which `source` and the target's size count in. `baked` keeps the stock
    /// one cut by its own pixels ([`HudBatch::texture_blit_baked`]).
    pub(in crate::game) fn screen_blit(
        &self,
        batch: &mut HudBatch,
        texture: &str,
        dest: [f32; 4],
        source: [f32; 2],
        dims: [f32; 2],
        baked: bool,
    ) {
        let atlas = &self.gui.atlas;
        match self.replaced_screen_texture(texture) {
            Some(name) => {
                if !batch.own_image_blit(atlas, &name, dest, source, dims) {
                    batch.texture_blit(atlas, &name, dest, source, dims);
                }
            }
            None if baked => batch.texture_blit_baked(atlas, texture, dest, source, dims),
            None => batch.texture_blit(atlas, texture, dest, source, dims),
        }
    }
    /// The part at `source` of a stock screen's 256x256 `texture`, or of what a mod gives in its
    /// place, over the same size at `dest`.
    pub(in crate::game) fn screen_part(
        &self,
        batch: &mut HudBatch,
        texture: &str,
        dest: [f32; 4],
        source: [f32; 2],
    ) {
        let atlas = &self.gui.atlas;
        let replaced = self.replaced_screen_texture(texture);
        let name = replaced.as_deref().unwrap_or(texture);
        let size = match atlas.sprites.get(name) {
            Some(r) if replaced.is_none() => [r.w as f32, r.h as f32],
            _ => [256.0; 2],
        };
        if batch.own_image_blit(atlas, name, dest, source, size) {
            return;
        }
        if let Some(mut r) = atlas.sprites.get(name).copied() {
            let (du, dv) = ((r.u1 - r.u0) / size[0], (r.v1 - r.v0) / size[1]);
            let [x, y, w, h] = dest;
            r.u0 += source[0] * du;
            r.v0 += source[1] * dv;
            r.u1 = r.u0 + w * du;
            r.v1 = r.v0 + h * dv;
            batch.rect_uv(x, y, w, h, r, u32::MAX);
        }
    }
}
