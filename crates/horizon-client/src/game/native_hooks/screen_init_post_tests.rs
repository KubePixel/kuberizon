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

/// A mod's screen opened over another mod's comes back to it, and that one to what it was over.
#[test]
#[ignore = "daily"]
fn a_mods_screen_over_another_mods_comes_back_to_it() {
    use crate::game::{PlayerMotion, Vec3};
    crate::game::native_entity_refs::tests::with_client_game(|game| {
        game.player = Some(PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
        game.screen = Screen::Options;
        assert!(game.put_mod_screen_over("list"));
        assert!(game.put_mod_screen_over("list"), "already open");
        assert!(game.put_mod_screen_over("tweaks"));
        assert_eq!(game.mod_screen(), Some("tweaks"));
        game.close_mod_screen();
        assert_eq!(game.mod_screen(), Some("list"));
        game.close_mod_screen();
        assert_eq!((game.screen, game.mod_screen()), (Screen::Options, None));
        // Closed by something else, the ones under it are forgotten.
        assert!(game.put_mod_screen_over("list"));
        assert!(game.put_mod_screen_over("tweaks"));
        game.set_screen(Screen::Playing);
        assert!(game.put_mod_screen_over("list"));
        game.close_mod_screen();
        assert_eq!((game.screen, game.mod_screen()), (Screen::Playing, None));
    });
}

/// A page of Options a mod opens goes back to the screen it was opened over: the mod's own, the
/// pause menu or the world.
#[test]
#[ignore = "daily"]
fn a_mod_opens_a_page_of_options_over_its_screen() {
    use crate::game::{PlayerMotion, Vec3};
    use winit::keyboard::KeyCode;
    crate::game::native_entity_refs::tests::with_client_game(|game| {
        game.player = Some(PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
        game.native_mod_screen = Some("typing".into());
        game.native_mod_screen_parent = Some(Screen::Paused);
        for over in [Screen::Mod, Screen::Paused, Screen::Playing] {
            game.screen = over;
            for name in ["other", "no such page", ""] {
                assert!(!game.open_options_page(name), "{name}");
            }
            assert_eq!(game.screen, over);
            assert!(game.open_options_page("key_binds"));
            assert_eq!(game.options_page().as_deref(), Some("key_binds"));
            game.options_key(KeyCode::Escape, None).unwrap();
            assert_eq!(game.screen, over);
        }
        // From a page of Options it is one more page.
        game.screen = Screen::Mod;
        assert!(game.open_options_page("skin"));
        assert!(game.open_options_page("mouse"));
        game.options_key(KeyCode::Escape, None).unwrap();
        assert_eq!(game.options_page().as_deref(), Some("skin"));
        game.options_key(KeyCode::Escape, None).unwrap();
        assert_eq!(game.mod_screen(), Some("typing"));
        // The mod's screen still knows what it was over.
        game.close_mod_screen();
        assert_eq!(game.screen, Screen::Paused);
        // Any other screen stays.
        game.screen = Screen::Inventory;
        assert!(!game.open_options_page("main"));
        assert_eq!(game.screen, Screen::Inventory);
    });
}

/// A mod asks for a pointer shape while it draws; the frame's last request wins.
#[test]
#[ignore = "daily"]
fn a_mod_asks_for_a_pointer_shape_as_it_draws() {
    use horizon_client::widgets::{Cursor, take_cursor};
    use mod_api::{CursorShape, DrawContext};
    crate::game::native_entity_refs::tests::with_client_game(|game| {
        let mut batch = HudBatch::scratch([640, 480]);
        let mut draw = crate::game::host::draw::GameDrawContext::new(game, &mut batch);
        take_cursor();
        for (shape, cursor) in [
            (CursorShape::Ibeam, Cursor::Ibeam),
            (CursorShape::PointingHand, Cursor::PointingHand),
            (CursorShape::NotAllowed, Cursor::NotAllowed),
            (CursorShape::ResizeNs, Cursor::ResizeNs),
            (CursorShape::ResizeEw, Cursor::ResizeEw),
            (CursorShape::Arrow, Cursor::Arrow),
        ] {
            draw.request_cursor(CursorShape::Ibeam);
            draw.request_cursor(shape);
            assert_eq!(take_cursor(), cursor);
        }
        assert_eq!(take_cursor(), Cursor::Arrow, "the next frame asks again");
    });
}
