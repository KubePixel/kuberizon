use super::*;

impl Game<'_> {
    /// The mod tick `id` at `pos` of `level` is due; `state` is the block there now.
    pub(in crate::game) fn native_mod_block_tick(
        &mut self,
        level: LevelRef,
        pos: BlockPos,
        id: &str,
        state: BlockStateId,
    ) {
        self.fire_mod_block_tick(level, pos, id, state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::native_entity_refs::tests::with_game;
    use horizon_client::chunk::Chunk;
    use horizon_core::nbt::Tag;
    use mod_api::{Hooks, LevelWriteHost, ServerHost};
    use mod_api::{ModBlockTickEvent, TickBlockPostEvent};
    use std::sync::{Arc, Mutex};

    /// Schedules its own tick two on after each block tick and writes down what it is told.
    struct Decay(Arc<Mutex<Vec<String>>>);
    impl Decay {
        fn heard(&self, line: String) {
            self.0.lock().unwrap().push(line);
        }
    }
    #[mod_api::__subscriptions]
    impl Hooks for Decay {
        fn tick_block_post(&self, level: &mut dyn LevelWriteHost, event: &mut TickBlockPostEvent) {
            let at = [event.pos.x, event.pos.y, event.pos.z];
            assert!(level.schedule_mod_tick(at, "example:decay", 2));
            let name = |state| level.state_block(state).unwrap_or_default().to_owned();
            self.heard(format!("{} -> {}", name(event.old), name(event.new)));
        }
        fn mod_block_tick(&self, host: &mut dyn ServerHost, event: &mut ModBlockTickEvent<'_>) {
            assert_eq!(event.level.block_state(host, [5, 80, 5]), Some(event.state));
            self.heard(event.id.to_owned());
        }
    }

    /// A sand block's own tick lets it fall: `tick_block_post` sees air in its place. The tick
    /// the mod scheduled then waits its two, is saved with its chunk by name, comes back with it
    /// and is told once.
    #[test]
    #[ignore = "daily"]
    fn a_mods_own_block_tick_is_saved_with_its_chunk_and_told_when_due() {
        use horizon_core::{geometry::Vec3, position::ChunkPos};
        let heard = Arc::<Mutex<Vec<String>>>::default();
        let mods = vec![mod_api::ModEntry::new(
            "decay",
            Box::new(Decay(Arc::clone(&heard))),
        )];
        let told = || std::mem::take(&mut *heard.lock().unwrap());
        mod_platform::testing::with_mods(mods.into(), || {
            with_game(|game| {
                game.options.dedicated = Some(Vec::new());
                game.build_registries();
                game.set_allow_commands(true);
                for cx in -1..=1 {
                    for cz in -1..=1 {
                        let mut chunk = Chunk::empty(cx, cz);
                        chunk.lit = true;
                        game.world.chunks.insert((cx, cz), Arc::new(chunk));
                        let _ = game.block_ticks.add_empty_chunk(ChunkPos::new(cx, cz));
                    }
                }
                let feet = Vec3::new(8.5, 65.0, 8.5);
                game.player =
                    Some(horizon_client::motion::PlayerMotion::new(game.motion, feet).unwrap());
                game.update_chunk_tickets();
                let (chunk, at) = (ChunkPos::new(0, 0), BlockPos::new(5, 80, 5));

                assert!(game.run_command("setblock 5 80 5 minecraft:sand"));
                // `FallingBlock.getDelayAfterPlace`.
                game.world.game_time += 2;
                game.tick_scheduled().unwrap();
                assert_eq!(told(), ["minecraft:sand -> minecraft:air"]);
                game.world.game_time += 1;
                game.tick_scheduled().unwrap();
                assert!(told().is_empty());

                // The save an unloaded chunk is written with, through its NBT.
                let mut saved = (*game.world.chunks[&(0, 0)]).clone();
                game.attach_save_data(&mut saved);
                let registry = game.pack.assets.registry;
                let biomes = game.res.biomes();
                let tag = horizon_client::save::encode(&saved, registry, biomes);
                let ticks = match tag.tag.get("horizon:mod_ticks") {
                    Some(Tag::List(ticks)) => ticks,
                    other => panic!("{other:?}"),
                };
                assert_eq!(
                    ticks[0].get("i"),
                    Some(&Tag::String("example:decay".into()))
                );
                let mut loaded = horizon_client::save::decode(&tag, registry, biomes).unwrap();
                let left = &loaded.saved.as_ref().unwrap().mod_ticks;
                assert_eq!((left.len(), left[0].pos, left[0].delay), (1, at, 1));
                // As the light engine leaves it.
                loaded.lit = true;
                game.block_ticks.remove_chunk(chunk);
                assert!(game.block_ticks.mods.chunk(chunk).is_none());
                game.world.chunks.insert((0, 0), Arc::new(loaded));
                game.register_chunk_ticks((0, 0));
                game.block_ticks
                    .mods
                    .unpack_chunk(chunk, game.world.game_time);
                assert_eq!(game.block_ticks.mods.count(), 1);

                game.world.modified.clear();
                game.world.game_time += 1;
                game.tick_scheduled().unwrap();
                assert_eq!(told(), ["example:decay"]);
                assert!(
                    game.world.modified.contains(&(0, 0)),
                    "the tick left the save"
                );
                game.world.game_time += 1;
                game.tick_scheduled().unwrap();
                assert!(told().is_empty());

                let level = game.level("minecraft:overworld").unwrap();
                let pos = [5, 80, 5];
                assert!(level.schedule_mod_tick(game, pos, "example:decay", 1));
                assert!(
                    level.schedule_mod_tick(game, pos, "example:decay", 9),
                    "kept"
                );
                assert_eq!(game.block_ticks.mods.count(), 1);
                assert!(
                    !level.schedule_mod_tick(game, pos, "decay", 1),
                    "no namespace"
                );
                assert!(!level.schedule_mod_tick(game, [900, 80, 5], "example:decay", 1));
            });
        });
    }
}
