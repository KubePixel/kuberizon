//! `show_toast`: a mod's system toast.
use horizon_client::hud::HudBatch;
use mod_api::{Text, prelude::ClientViewClientHost};

/// `SystemToast.addOrUpdate`: another toast for another id, new text and time for one still up,
/// and `toast_add` told of a new one as `System`.
#[test]
#[ignore = "daily"]
fn a_mod_shows_a_toast_and_updates_it() {
    use mod_api::{ClientHost, Flow, Hooks, ModEntry, ToastAddEvent, ToastKind};
    struct Listener(std::sync::Arc<std::sync::atomic::AtomicU32>);
    #[mod_api::__subscriptions]
    impl Hooks for Listener {
        fn toast_add(&self, _: &dyn ClientHost, event: &mut ToastAddEvent<'_>) -> Flow {
            assert_eq!(event.kind, ToastKind::System);
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Flow::Continue
        }
    }
    let added = std::sync::Arc::default();
    let mods = vec![ModEntry::new(
        "toasts",
        Box::new(Listener(std::sync::Arc::clone(&added))),
    )];
    mod_platform::testing::with_mods(mods.into(), || {
        super::native_entity_refs::tests::with_client_game(|game| {
            let show = |game: &mut super::Game<'_>, id, title, message: Option<&str>| {
                let host: &mut dyn ClientViewClientHost = game;
                host.show_toast(id, Text::literal(title), message.map(Text::literal))
                    .unwrap();
                let mut batch = HudBatch::scratch([640, 480]);
                game.draw_pack_toasts(&mut batch, false);
                batch
            };
            let up = |game: &super::Game<'_>| -> Vec<(String, String, Option<usize>)> {
                let toasts = game.server_packs.mod_toasts.iter();
                toasts
                    .filter_map(|(id, toast)| Some((id, toast.as_ref()?)))
                    .map(|(id, t)| (id.to_string(), t.title.plain(), t.slot))
                    .collect()
            };
            show(game, "a:error", "first", Some("line"));
            show(game, "b:note", "other", None);
            show(game, "a:error", "second", None);
            let expected = [("a:error", "second", Some(0)), ("b:note", "other", Some(1))];
            assert_eq!(
                up(game),
                expected.map(|(id, title, slot)| (id.to_owned(), title.to_owned(), slot))
            );
            assert_eq!(added.load(std::sync::atomic::Ordering::Relaxed), 2);
            // `ToastManager.SLOT_COUNT`: five are up, the sixth waits.
            for id in ["c:1", "c:2", "c:3", "c:4"] {
                show(game, id, "more", None);
            }
            assert_eq!(up(game).last().unwrap().2, None);
            // Slid in, 160 + 30 wide at the right edge, its title 18 in and 12 down (no message).
            std::thread::sleep(std::time::Duration::from_millis(700));
            let mut batch = HudBatch::scratch([640, 480]);
            game.draw_pack_toasts(&mut batch, false);
            let left = batch
                .vertices
                .iter()
                .map(|v| v.pos[0])
                .fold(f32::MAX, f32::min);
            assert_eq!(left, batch.width - 190.0);
            let yellow = horizon_client::hud::rgba(255, 255, 0, 255);
            assert!(batch.vertices.iter().any(|v| v.color == yellow));
        });
    });
}
