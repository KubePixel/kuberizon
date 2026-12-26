use super::*;
use horizon_client::tab_list::{TabPlayer, name_for_display};

impl Game<'_> {
    /// The name of a listed player is about to be drawn.
    pub(in crate::game) fn native_tab_list_name(
        &self,
        call: mod_api::__private::TabListNameCall<'_>,
    ) {
        self.fire_tab_list_name(call);
    }

    /// Gives `player` the name the mods leave it with this frame.
    pub(in crate::game) fn rename_in_tab_list(&self, player: &mut TabPlayer) {
        use horizon_client_lib::api_text::{to_api, to_engine};
        let Ok(before) = to_api(&name_for_display(player, &self.score.board)) else {
            return;
        };
        let mut display = before.clone();
        self.native_tab_list_name(mod_api::__private::TabListNameCall {
            player: player.uuid,
            name: &player.name,
            display: &mut display,
        });
        if display != before
            && let Ok(text) = to_engine(&display)
        {
            player.display_name = Some(text.component());
        }
    }
}
