//! A mod's functions in the terrain's shader (`ClientRenderClientHost::set_terrain_shader`).

use super::Game;

impl Game<'_> {
    pub(in crate::game) fn terrain_section_seen(&self, origin: [i32; 3]) -> Option<f32> {
        self.renderer.as_ref()?.section_seen(origin)
    }
    pub(in crate::game) fn set_terrain_shader(
        &mut self,
        functions: Option<&str>,
    ) -> Result<(), String> {
        let owner = mod_api::content::crash::current_native_mod();
        horizon_client::gfx::set_terrain_shader(owner, functions).inspect_err(|error| {
            let owner = owner.unwrap_or("the game");
            log::warn!("Horizon: {owner}'s terrain shader functions are refused: {error}");
        })
    }
}
