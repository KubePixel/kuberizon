#![cfg(test)]
//! `client_block_triggered` (`ClientLevel.blockEvent`): a client mod hears a chest's lid event, as
//! Make Bubbles Pop watches `ChestBlockEntity.openCount` go from 0 to 1.
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::chunk::Chunk;
use horizon_protocol::packets::play::{self, Clientbound as C};
use mod_api::{ClientHost, Hooks, ModEntry};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Listener(Arc<Mutex<Vec<([i32; 3], String, i32, i32)>>>);
#[mod_api::__subscriptions]
impl Hooks for Listener {
    fn client_block_triggered(
        &self,
        _: &mut dyn ClientHost,
        event: &mut mod_api::ClientBlockTriggeredEvent<'_>,
    ) {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let heard = (pos, event.block.to_string(), event.b0, event.b1);
        self.0.lock().unwrap().push(heard);
    }
}

/// `ChestBlockEntity.triggerEvent(1, count)`: the server's opener count reaches the client's
/// chest, and a block event for a block that is not there is not run.
#[test]
#[ignore = "daily"]
fn a_client_mod_hears_a_chest_open_and_close() {
    let listener = Listener::default();
    let mods: mod_api::Mods = vec![ModEntry::new("lids", Box::new(listener.clone()))].into();
    crate::entry::install_client_hooks();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            let (pipe, _server) = horizon_protocol::connection::Pipe::pair();
            game.connect_local(pipe, "Steve").unwrap();
            game.handle_packet(super::client_explosion_tests::login())
                .unwrap();
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            let chest = game
                .pack
                .assets
                .registry
                .default_state("minecraft:chest")
                .unwrap();
            game.world.set(1, 64, 1, chest).unwrap();
            let blocks = game.remote.as_ref().unwrap().builtin.clone();
            let id = |name: &str| blocks.get("minecraft:block").unwrap().id(name).unwrap();
            let event = |pos, block, b1| {
                C::BlockEvent(play::BlockEvent {
                    pos,
                    b0: 1,
                    b1,
                    block,
                })
            };
            game.handle_packet(event([1, 64, 1], id("minecraft:chest"), 1))
                .unwrap();
            game.handle_packet(event([1, 64, 1], id("minecraft:chest"), 0))
                .unwrap();
            // A barrel's event at the chest, and a chest's where there is no chest: not run.
            game.handle_packet(event([1, 64, 1], id("minecraft:barrel"), 1))
                .unwrap();
            game.handle_packet(event([2, 64, 2], id("minecraft:chest"), 1))
                .unwrap();
            let chest = "minecraft:chest".to_owned();
            assert_eq!(
                *listener.0.lock().unwrap(),
                [([1, 64, 1], chest.clone(), 1, 1), ([1, 64, 1], chest, 1, 0)]
            );
        });
    });
}
