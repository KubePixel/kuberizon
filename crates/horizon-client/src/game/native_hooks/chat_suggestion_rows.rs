use super::*;
use horizon_client::hud::HudAtlas;

impl Game<'_> {
    /// `chat_suggestion_rows`: what the mods draw over the rows of the chat's suggestions.
    pub(in crate::game) fn native_chat_suggestion_rows(
        &self,
        call: mod_api::__private::ChatSuggestionRowsCall<'_>,
    ) {
        self.fire_chat_suggestion_rows(call);
    }

    /// Draws the mods' additions to the list showing `entries`, the first one's text at `at`.
    pub(in crate::game) fn draw_over_chat_suggestions(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        entries: &[String],
        at: [f32; 2],
    ) {
        use crate::game::api_values::TryIntoEngine;
        let mut draws = Vec::new();
        self.native_chat_suggestion_rows(mod_api::__private::ChatSuggestionRowsCall {
            entries,
            draws: &mut draws,
        });
        match draws.as_slice().try_into_engine(&()) {
            Ok(draws) => {
                horizon_client::hud_layout::paint_translated(batch, atlas, &draws, at);
            }
            Err(error) => log::warn!("chat_suggestion_rows: a text is refused: {error:?}"),
        }
    }
}
