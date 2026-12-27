//! `client_block_changed`: a client mod hears each block of its level that changes.
use mod_api::{ClientBlockChangedEvent, ClientHost, Hooks, ModEntry};
use std::sync::{Arc, Mutex};

type Heard = Arc<Mutex<Vec<([i32; 3], String, String)>>>;
struct Ear(Heard);
#[mod_api::__subscriptions]
impl Hooks for Ear {
    fn client_block_changed(&self, host: &mut dyn ClientHost, event: &mut ClientBlockChangedEvent) {
        let name = |state| host.block_state_string(state).unwrap();
        let change = (event.pos, name(event.old), name(event.new));
        self.0.lock().unwrap().push(change);
    }
}

/// `ClientLevel.sendBlockUpdated` with the state before and after: once for a foreseen block, not
/// again when the server sends the same one, and not in a chunk that is not there.
#[test]
#[ignore = "daily"]
fn a_mod_hears_a_block_of_the_clients_level_change() {
    let heard = Heard::default();
    let mods = vec![ModEntry::new("ear", Box::new(Ear(heard.clone())))];
    mod_platform::testing::with_mods(mods.into(), || {
        super::native_entity_refs::tests::with_client_game(|game| {
            let state = |name: &str| {
                let state = game.pack.assets.registry.default_state(name).unwrap();
                state.0 as i32
            };
            let (stone, air) = (state("minecraft:stone"), state("minecraft:air"));
            let pos = [6, 64, 4];
            let chunk = horizon_client::chunk::Chunk::empty(0, 0);
            game.world.chunks.insert((0, 0), Arc::new(chunk));
            game.set_block(pos, stone, true);
            game.set_block(pos, stone, false);
            game.set_block(pos, air, false);
            game.set_block([6_000_000, 64, 4], stone, false);
            let change = |old: &str, new: &str| {
                (pos, format!("minecraft:{old}"), format!("minecraft:{new}"))
            };
            let heard = heard.lock().unwrap();
            assert_eq!(*heard, [change("air", "stone"), change("stone", "air")]);
        });
    });
}
