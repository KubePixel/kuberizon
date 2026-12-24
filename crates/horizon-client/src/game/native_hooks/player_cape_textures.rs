use super::*;

impl Game<'_> {
    /// Asks the mods which textures a player's cape and wings draw this frame: `cape`, `elytra`
    /// and `show_cape` arrive as vanilla has them.
    pub(in crate::game) fn native_player_cape_textures(
        &self,
        call: mod_api::__private::PlayerCapeTexturesCall<'_>,
    ) {
        self.fire_player_cape_textures(call);
    }
}
