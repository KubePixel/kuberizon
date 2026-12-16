//! `wither_skull_check_spawn` (`WitherSkullBlock.checkSpawn`, HEAD): a mod sees the T of a
//! wither in place, and its cancel keeps the game from building the wither.
use crate::game::Game;
use horizon_client::chunk::Chunk;
use horizon_client::mobs::Species;
use mod_api::ModEntry;
use std::sync::{Arc, Mutex};

/// The cells a listener was told of, and whether it cancels.
struct Altar {
    cancel: bool,
    seen: Arc<Mutex<Vec<([i32; 3], Option<String>)>>>,
}

#[mod_api::__subscriptions]
impl mod_api::Hooks for Altar {
    fn wither_skull_check_spawn(
        &self,
        host: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::WitherSkullCheckSpawnEvent,
    ) -> mod_api::Flow {
        // The middle of the bottom row is already soul sand when the skull asks.
        let host: &dyn mod_api::Host = &*host;
        let below = event.level.block(host, [8, 64, 8]);
        let name = below.map(|block| block.id(host).to_string());
        self.seen.lock().unwrap().push((event.pos, name));
        if self.cancel {
            mod_api::Flow::Cancel
        } else {
            mod_api::Flow::Continue
        }
    }
}

/// The T of four soul sand and three wither skeleton skulls on a stone floor, the third skull
/// placed last at `[9, 66, 8]` and checked: the withers in the level after it, and whether the
/// skulls are still there.
fn build_the_t(game: &mut Game<'_>) -> (usize, bool) {
    game.options.dedicated = Some(Vec::new());
    game.build_registries();
    game.set_allow_commands(true);
    assert!(game.run_command("difficulty normal"));
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let registry = game.pack.assets.registry;
    let state = |name: &str| registry.default_state(name).unwrap();
    for at in [[8, 64, 8], [7, 65, 8], [8, 65, 8], [9, 65, 8]] {
        game.world
            .set(at[0], at[1], at[2], state("minecraft:soul_sand"))
            .unwrap();
    }
    for at in [[7, 66, 8], [8, 66, 8], [9, 66, 8]] {
        let skull = state("minecraft:wither_skeleton_skull");
        game.world.set(at[0], at[1], at[2], skull).unwrap();
    }
    game.check_wither_spawn([9, 66, 8]).unwrap();
    let withers = game
        .mobs
        .iter()
        .filter(|m| m.species() == Species::Wither)
        .count();
    let skull = state("minecraft:wither_skeleton_skull");
    (withers, game.world.block(8, 66, 8) == skull)
}

fn run(cancel: bool) -> ((usize, bool), Vec<([i32; 3], Option<String>)>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let altar = Altar {
        cancel,
        seen: seen.clone(),
    };
    let mut result = (0, false);
    let mods = vec![ModEntry::new("altar", Box::new(altar))].into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_game(|game| result = build_the_t(game))
    });
    let seen = seen.lock().unwrap().clone();
    (result, seen)
}

/// Listened and let through, the T becomes one wither and its skulls go; cancelled, the T stays
/// and no wither appears. Either way the listener is told once, with the skull's cell, and reads
/// the pattern already built.
#[test]
#[ignore = "daily"]
fn a_mod_cancels_the_wither_a_skull_would_build() {
    let soul_sand = Some("minecraft:soul_sand".to_owned());
    let (built, seen) = run(false);
    assert_eq!(built, (1, false), "vanilla builds the wither");
    assert_eq!(seen, vec![([9, 66, 8], soul_sand.clone())]);
    let (kept, seen) = run(true);
    assert_eq!(kept, (0, true), "a cancelled check builds nothing");
    assert_eq!(seen, vec![([9, 66, 8], soul_sand)]);
}
