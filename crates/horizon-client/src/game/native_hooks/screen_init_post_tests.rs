#![cfg(test)]
//! `screen_init_post`'s buttons (NeoForge's `ScreenEvent.Init.Post.addListener`): kept with the
//! mod that added them, drawn only on the screen and Options page they were added to; and a mod
//! screen opened over another comes back to it.
use crate::game::{Screen, native_entity_refs::tests::with_client_game};
use horizon_client::hud::HudBatch;
use mod_api::{ClientHost, Hooks, ModEntry, ScreenButton, ScreenInitPostEvent, Text};

struct Adder;

#[mod_api::__subscriptions]
impl Hooks for Adder {
    fn screen_init_post(&self, host: &dyn ClientHost, event: &mut ScreenInitPostEvent<'_>) {
        if event.screen.id == "options" && host.options_page().as_deref() == Some("main") {
            let label = Text::literal("Animated Typing");
            event
                .buttons
                .push(ScreenButton::new([10.0, 20.0, 150.0, 20.0], label));
        }
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_adds_a_button_to_the_options_screen_and_escape_comes_back() {
    let mods: mod_api::Mods = vec![ModEntry::new("typing", Box::new(Adder))].into();
    crate::game::api_values::install_parts(&mods).unwrap();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            game.screen = Screen::Options;
            let batch = HudBatch::scratch([640, 480]);
            let view = game.screen_view(&batch, Screen::Options);
            game.screen_init_posted(&view);
            {
                let buttons = game.screen_state.buttons.borrow();
                assert_eq!(
                    (buttons.screen, buttons.page.as_deref()),
                    ("options", Some("main"))
                );
                let [(owner, rect, label)] = &buttons.buttons[..] else {
                    panic!("one button");
                };
                assert_eq!(*owner, "typing");
                assert_eq!(*rect, [10.0, 20.0, 150.0, 20.0]);
                assert_eq!(label.plain(), "Animated Typing");
            }
            let mut batch = HudBatch::scratch([640, 480]);
            game.draw_mod_buttons(&mut batch, &view);
            assert!(!batch.vertices.is_empty(), "drawn over Options");
            // Another screen shows none of them.
            game.screen = Screen::Paused;
            let paused = game.screen_view(&batch, Screen::Paused);
            let mut batch = HudBatch::scratch([640, 480]);
            game.draw_mod_buttons(&mut batch, &paused);
            assert!(batch.vertices.is_empty());
            // A screen the mod adds nothing to takes them away.
            game.screen_init_posted(&paused);
            assert!(game.screen_state.buttons.borrow().buttons.is_empty());
            // The mod's own screen opened over Options comes back to it on Escape.
            game.screen = Screen::Mod;
            game.native_mod_screen = Some("typing".into());
            game.native_mod_screen_parent = Some(Screen::Options);
            game.close_mod_screen();
            assert_eq!(game.screen, Screen::Options);
            assert_eq!(game.mod_screen(), None);
        });
    });
}
