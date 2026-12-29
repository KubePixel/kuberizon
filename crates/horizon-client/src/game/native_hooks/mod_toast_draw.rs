use super::*;
use horizon_client::hud::HudAtlas;

impl Game<'_> {
    /// `mod_toast_draw`: what the mods draw over the toast `id`, `size` big.
    pub(in crate::game) fn native_mod_toast_draw(
        &self,
        call: mod_api::__private::ModToastDrawCall<'_>,
    ) {
        self.fire_mod_toast_draw(call);
    }

    /// Draws the mods' additions to the toast `id`, just drawn in `[x, y, width, height]`.
    pub(in crate::game) fn draw_over_mod_toast(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        id: &str,
        [x, y, w, h]: [f32; 4],
    ) {
        use crate::game::api_values::TryIntoEngine;
        if !mod_api::__private::listened(mod_api::HookId::ModToastDraw) {
            return;
        }
        let mut draws = Vec::new();
        self.native_mod_toast_draw(mod_api::__private::ModToastDrawCall {
            id,
            size: [w, h],
            draws: &mut draws,
        });
        match draws.as_slice().try_into_engine(&()) {
            Ok(draws) => {
                horizon_client::hud_layout::paint_translated(batch, atlas, &draws, [x, y]);
            }
            Err(error) => log::warn!("mod_toast_draw: a text of toast {id} is refused: {error:?}"),
        }
    }
}
