#![cfg(test)]
//! `client_level_event` (`ClientLevel.levelEvent`): a client mod hears a mace's smash (level event
//! 2013, as Mace Effects' `MaceMixin` waits for `spawnSmashAttackParticles`) and cancels a fire
//! being put out (1009), whose fizz is then not played, while lava's (1501) still is.
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_protocol::packets::play::{self, Clientbound as C};
use mod_api::{ClientHost, Flow, Hooks, ModEntry};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Listener(Arc<Mutex<Vec<(i32, [i32; 3], i32)>>>);
#[mod_api::__subscriptions]
impl Hooks for Listener {
    fn client_level_event(
        &self,
        _: &mut dyn ClientHost,
        event: &mut mod_api::ClientLevelEventEvent,
    ) -> Flow {
        self.0
            .lock()
            .unwrap()
            .push((event.kind, event.pos, event.data));
        if event.kind == 1009 {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

#[test]
#[ignore = "daily"]
fn a_client_mod_hears_a_mace_smash_and_cancels_a_fire_fizz() {
    let listener = Listener::default();
    let mods: mod_api::Mods = vec![ModEntry::new("mace", Box::new(listener.clone()))].into();
    crate::entry::install_client_hooks();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            let (pipe, _server) = horizon_protocol::connection::Pipe::pair();
            game.connect_local(pipe, "Steve").unwrap();
            game.handle_packet(super::client_explosion_tests::login())
                .unwrap();
            let event = |kind, pos, data| {
                C::LevelEvent(play::LevelEvent {
                    kind,
                    pos,
                    data,
                    global: false,
                })
            };
            game.handle_packet(event(2013, [3, 64, -2], 750)).unwrap();
            game.handle_packet(event(1009, [1, 64, 1], 0)).unwrap();
            game.handle_packet(event(1501, [1, 64, 1], 0)).unwrap();
            game.process_level_events().unwrap();
            assert_eq!(
                *listener.0.lock().unwrap(),
                [
                    (2013, [3, 64, -2], 750),
                    (1009, [1, 64, 1], 0),
                    (1501, [1, 64, 1], 0)
                ]
            );
            assert!(
                game.audio
                    .heard
                    .get("minecraft:block.lava.extinguish")
                    .is_some(),
                "an event left alone plays"
            );
            assert_eq!(
                game.audio.heard.get("minecraft:block.fire.extinguish"),
                None,
                "the canceled fizz is not played"
            );
        });
    });
}
