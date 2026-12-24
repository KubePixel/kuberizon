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
            .filter(|name| self.gui.atlas.sprites.contains_key(name))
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
            Some(name) => batch.texture_blit(atlas, &name, dest, source, dims),
            None if baked => batch.texture_blit_baked(atlas, texture, dest, source, dims),
            None => batch.texture_blit(atlas, texture, dest, source, dims),
        }
    }
    /// The atlas rect of a stock screen's 256x256 `texture`, or of what a mod gives in its place.
    pub(in crate::game) fn screen_texture_rect(
        &self,
        texture: &str,
    ) -> Option<horizon_client::hud::Rect> {
        let sprites = &self.gui.atlas.sprites;
        match self.replaced_screen_texture(texture) {
            Some(name) => Some(horizon_client::hud::Rect {
                w: 256,
                h: 256,
                ..*sprites.get(&name)?
            }),
            None => sprites.get(texture).copied(),
        }
    }
}
