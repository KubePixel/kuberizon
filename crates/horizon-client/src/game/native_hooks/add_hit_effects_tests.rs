#![cfg(test)]
//! A block part drawing its own mining crumb and break burst (`add_hit_effects`,
//! `add_destroy_effects`) keeps vanilla's particles out; other blocks keep theirs.
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::chunk::Chunk;
use mod_api::{
    AddDestroyEffectsEvent, AddHitEffectsEvent, BlockPart, BlockPos, ClientHost, Direction, Flow,
    Hooks, ModEntry, Registrar,
};
use std::sync::{Arc, Mutex};

type Seen = Arc<Mutex<Vec<(&'static str, BlockPos)>>>;
struct Own(Seen);
#[mod_api::horizon_part]
impl BlockPart for Own {
    fn add_hit_effects(&self, _: &mut dyn ClientHost, event: &mut AddHitEffectsEvent) -> Flow {
        assert_eq!(event.face, Direction::West);
        self.0.lock().unwrap().push(("hit", event.pos));
        Flow::Cancel
    }
    fn add_destroy_effects(
        &self,
        _: &mut dyn ClientHost,
        event: &mut AddDestroyEffectsEvent,
    ) -> Flow {
        self.0.lock().unwrap().push(("destroy", event.pos));
        Flow::Cancel
    }
}
/// The particles spawned since the last clear, once a tick has made them live.
fn spawned(game: &mut crate::game::Game<'_>) -> usize {
    let level = horizon_client::particles::ParticleLevel {
        world: &game.world,
        facts: game.res.facts(),
        collision: game.collision,
        player: None,
        cached_chunk: std::cell::Cell::new(None),
        entities: None,
    };
    game.particles.tick(&level);
    game.particles.len()
}

/// A resource pack's emitters for a block broken or mined, and its switch for the burst.
#[test]
#[ignore = "daily"]
fn a_packs_emitters_run_as_its_block_is_mined_and_broken() {
    let root = std::env::temp_dir().join(format!("horizon-break-emitters-{}", std::process::id()));
    let dir = root.join("assets/minecraft/polytone/block_modifiers");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("stone.json"),
        r#"{"spawn_particles_on_break": false, "particle_emitters": [
            {"particle": "minecraft:flame", "chance": "1", "count": "3", "tick_source": "block_broken"},
            {"particle": "minecraft:flame", "chance": "1", "count": "2", "tick_source": "block_cracking"}]}"#,
    )
    .unwrap();
    with_game(|game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        let registry = game.pack.assets.registry;
        let stone = registry.default_state("minecraft:stone").unwrap();
        let packs = horizon_client::particles::polytone::Registry::read(
            &horizon_assets::resource_source::ResourceSource::directory(root.clone()),
            Default::default(),
            registry,
        );
        // Within the 32 blocks of the camera that particles spawn in.
        let pos = [5, 10, 4];
        game.particles.clear();
        game.crack_particle(pos, [-1, 0, 0], stone);
        let crumbs = spawned(game);
        game.particles.set_polytone(Some(Arc::new(packs)));
        // The mined face's crumb is the game's own, beside the pack's two.
        game.particles.clear();
        game.crack_particle(pos, [-1, 0, 0], stone);
        assert_eq!(spawned(game), crumbs + 2);
        game.particles.clear();
        game.destroy_particles(pos, stone);
        assert_eq!(spawned(game), 3);
    });
    std::fs::remove_dir_all(root).unwrap();
}

/// Hears every block's particles, and draws stone's itself.
struct Every(Seen, Mutex<Option<mod_api::BlockKey>>);
impl Every {
    fn answer(&self, state: mod_api::BlockState) -> Flow {
        if Some(state.block()) == *self.1.lock().unwrap() {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}
#[mod_api::__subscriptions]
impl Hooks for Every {
    fn register(&self, r: &mut dyn Registrar, _: &mod_api::RegistrationContext) {
        *self.1.lock().unwrap() = Some(r.block_key("minecraft:stone"));
    }
    fn block_hit_particles(
        &self,
        _: &mut dyn ClientHost,
        event: &mut mod_api::BlockHitParticlesEvent,
    ) -> Flow {
        self.0.lock().unwrap().push(("hit", event.pos));
        self.answer(event.state)
    }
    fn block_destroy_particles(
        &self,
        _: &mut dyn ClientHost,
        event: &mut mod_api::BlockDestroyParticlesEvent,
    ) -> Flow {
        self.0.lock().unwrap().push(("destroy", event.pos));
        self.answer(event.state)
    }
}

/// A mod hears the particles of blocks no part is on, but not those a part drew.
#[test]
#[ignore = "daily"]
fn a_mod_hears_every_blocks_particles() {
    let seen = Seen::default();
    let mods = vec![
        ModEntry::new("own", Box::new(Register(Seen::default()))),
        ModEntry::new("every", Box::new(Every(seen.clone(), Default::default()))),
    ];
    mod_platform::testing::with_mods(mods.into(), || {
        with_game(|game| {
            let registry = game.pack.assets.registry;
            let at = BlockPos::new(5, 63, 4);
            for (block, handled, heard) in [
                ("minecraft:stone", true, true),
                ("minecraft:dirt", false, true),
                ("minecraft:glass", true, false),
            ] {
                let state = registry.default_state(block).unwrap();
                let hit = game.block_hit_effects_handled(state, [5, 63, 4], [-1, 0, 0]);
                let broken = game.block_destroy_effects_handled(state, [5, 63, 4]);
                assert_eq!((hit, broken), (handled, handled), "{block}");
                let told: &[_] = if heard {
                    &[("hit", at), ("destroy", at)]
                } else {
                    &[]
                };
                assert_eq!(std::mem::take(&mut *seen.lock().unwrap()), told, "{block}");
            }
        });
    });
}

struct Register(Seen);
#[mod_api::__subscriptions]
impl Hooks for Register {
    fn register(&self, r: &mut dyn Registrar, _: &mod_api::RegistrationContext) {
        let block = r.block_key("minecraft:glass");
        r.block_part(block, Own(self.0.clone()));
    }
}

#[test]
#[ignore = "daily"]
fn a_part_replaces_its_blocks_hit_and_destroy_particles() {
    let seen = Seen::default();
    let mods = vec![ModEntry::new("own", Box::new(Register(seen.clone())))];
    mod_platform::testing::with_mods(mods.into(), || {
        with_game(|game| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            let registry = game.pack.assets.registry;
            let stone = registry.default_state("minecraft:stone").unwrap();
            let glass = registry.default_state("minecraft:glass").unwrap();
            let pos = [5, 63, 4];
            for state in [stone, glass] {
                game.world.set(pos[0], pos[1], pos[2], state).unwrap();
                let handled = state == glass;
                assert_eq!(
                    game.block_hit_effects_handled(state, pos, [-1, 0, 0]),
                    handled
                );
                assert_eq!(game.block_destroy_effects_handled(state, pos), handled);
            }
            // The particle paths ask the part, then leave vanilla's particles out.
            seen.lock().unwrap().clear();
            game.particles.clear();
            game.crack_particle(pos, [-1, 0, 0], glass);
            game.destroy_particles(pos, glass);
            assert_eq!(spawned(game), 0);
            let at = BlockPos::new(5, 63, 4);
            assert_eq!(*seen.lock().unwrap(), [("hit", at), ("destroy", at)]);
        });
    });
}

#[test]
#[ignore = "needs prepared resources and compiled HORIZON_WASM_FIXTURE/HORIZON_WASM_STD"]
fn a_compiled_guests_part_replaces_its_blocks_hit_and_destroy_particles() {
    crate::game::in_own_process(
        "game::native_hooks::add_hit_effects_tests::a_compiled_guests_part_replaces_its_blocks_hit_and_destroy_particles",
        || {
            horizon_guest_stack::run_on_guest_stack(|| {
                const OBSERVER: &str = "wasm_hit_effects_observer";
                struct Observer;
                #[mod_api::__subscriptions]
                impl mod_api::Hooks for Observer {}
                let mut mods =
                    crate::game::block_entity_tick_reply_tests::wasm_mods_with(&[OBSERVER]);
                mods.push(mod_api::ModEntry::new(OBSERVER, Box::new(Observer)));
                let mods: mod_api::Mods = mods.into();
                mod_platform::testing::with_mods(mods.clone(), || {
                    crate::game::api_values::install_parts(&mods).unwrap();
                    with_game(|game| {
                        game.world
                            .chunks
                            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
                        let registry = game.pack.assets.registry;
                        let stone = registry.default_state("minecraft:stone").unwrap();
                        let glass = registry.default_state("minecraft:glass").unwrap();
                        let pos = [5, 63, 4];
                        for state in [stone, glass] {
                            game.world.set(pos[0], pos[1], pos[2], state).unwrap();
                            let handled = state == glass;
                            assert_eq!(
                                game.block_hit_effects_handled(state, pos, [-1, 0, 0]),
                                handled
                            );
                            assert_eq!(game.block_destroy_effects_handled(state, pos), handled);
                        }
                        game.particles.clear();
                        game.crack_particle(pos, [-1, 0, 0], glass);
                        game.destroy_particles(pos, glass);
                        assert_eq!(game.particles.len(), 0);
                    });
                });
            })
        },
    );
}
