use super::*;
use horizon_client::text::Text;

impl Game<'_> {
    /// `message` is about to show above the hotbar; `animate` for a record's rainbow text.
    pub(in crate::game) fn native_overlay_message(
        &mut self,
        call: mod_api::__private::OverlayMessageCall<'_>,
    ) {
        self.fire_overlay_message(call);
    }
}

impl Game<'_> {
    /// `Gui.setOverlayMessage`: what the mods leave of `text` shows above the hotbar.
    pub(in crate::game) fn set_overlay_message(&mut self, mut text: Text, animate: bool) {
        if mod_api::__private::listened(mod_api::HookId::OverlayMessage)
            && let Ok(mut message) = horizon_client_lib::api_text::to_api(&text)
        {
            let mut cancel = false;
            self.native_overlay_message(mod_api::__private::OverlayMessageCall {
                message: &mut message,
                animate,
                cancel: &mut cancel,
            });
            if cancel {
                return;
            }
            text = horizon_client_lib::api_text::to_engine(&message).unwrap_or(text);
        }
        self.titles.set_overlay(text, animate);
    }
}

#[cfg(test)]
mod tests {
    use crate::game::native_entity_refs::tests::with_client_game;
    use horizon_client::text::Text;

    struct Sleep;
    #[mod_api::__subscriptions]
    impl mod_api::Hooks for Sleep {
        fn overlay_message(
            &self,
            _: &mut dyn mod_api::ClientHost,
            event: &mut mod_api::OverlayMessageEvent<'_>,
        ) -> mod_api::Flow {
            let message = horizon_client_lib::api_text::to_engine(event.message).unwrap();
            if message.plain() == "stop" {
                return mod_api::Flow::Cancel;
            }
            assert!(event.animate);
            *event.message = mod_api::Text::literal("sleeping");
            mod_api::Flow::Continue
        }
    }

    /// A mod's text shows instead of the game's, and a cancelled one leaves what showed.
    #[test]
    #[ignore = "daily"]
    fn a_mod_changes_or_stops_an_overlay_message() {
        let mods = vec![mod_api::ModEntry::new("sleep", Box::new(Sleep))];
        mod_platform::testing::with_mods(mods.into(), || {
            with_client_game(|game| {
                let shown =
                    |game: &crate::game::Game<'_>| game.titles.overlay.as_ref().map(Text::plain);
                game.titles.overlay = None;
                game.set_overlay_message(Text::literal("stop"), false);
                assert_eq!(shown(game), None);
                game.set_overlay_message(Text::literal("1/2 players"), true);
                game.set_overlay_message(Text::literal("stop"), false);
                assert_eq!(shown(game).as_deref(), Some("sleeping"));
            });
        });
    }
}
