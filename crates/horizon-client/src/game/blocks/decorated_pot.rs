//! Decorated pots, whose block entity holds its fields as saved
//! (`BlockEntity::DecoratedPot`): the loot table a trial chamber pot holds, rolled into its item
//! the first time the item is read (`RandomizableContainer.unpackLootTable`),
//! and `DecoratedPotBlock.useItemOn` / `useWithoutItem`.
use super::Game;
use horizon_client::{
    containers::BlockEntity,
    items::ItemStack,
    mobs::Who,
    particles::{ParticleOptions, ParticleType},
    random_sequences::RandomSequences,
    save,
    world::World,
};
use horizon_core::random::LegacyRandom;
use {horizon_core::nbt::Tag, horizon_world::loot::LootData};

const POT: &str = "minecraft:decorated_pot";
/// `DecoratedPotBlockEntity.WobbleStyle` ordinals.
const WOBBLE_POSITIVE: i32 = 0;
const WOBBLE_NEGATIVE: i32 = 1;

/// `RandomizableContainer.unpackLootTable(null)` on a pot's saved tag: the
/// loot table, if any, is removed and `LootTable.fill` puts its roll in
/// `item`. The roll draws from `LootTableSeed`, else the table's random
/// sequence, else the level random (`LootContext.Builder.create`).
pub(super) fn unpack_loot(
    tag: &mut Tag,
    loot: Option<&LootData>,
    random: &mut LegacyRandom,
    sequences: &mut RandomSequences,
    world_seed: i64,
) {
    let Tag::Compound(map) = tag else {
        return;
    };
    let Some(Tag::String(table)) = map.remove(&"LootTable".into()) else {
        return;
    };
    let seed = match map.remove(&"LootTableSeed".into()) {
        Some(Tag::Long(seed)) => seed,
        _ => 0,
    };
    map.remove(&"item".into());
    let Some(loot) = loot else {
        return;
    };
    let table = table.to_string_lossy();
    // No origin biome: the pot tables have no location checks.
    let slots = if seed != 0 {
        loot.fill(&table, seed, 1, None)
    } else if let Some(sequence) = loot.random_sequence(&table) {
        loot.fill_with(&table, sequences.get(sequence, world_seed), 1, None)
    } else {
        loot.fill_with(&table, random, 1, None)
    };
    if let Some(stack) = slots.into_iter().next().flatten() {
        let item = horizon_client::structure_blocks::loot_item_with_components(&stack);
        map.insert("item".into(), save::item_to_nbt(&item));
    }
}

/// The saved tag of the pot at `pos`, or None without one there.
pub(super) fn saved_pot(world: &World, pos: [i32; 3]) -> Option<Tag> {
    let key = (pos[0], pos[1], pos[2]);
    let entity = world.block_entities.get(&key)?;
    if !matches!(entity, BlockEntity::DecoratedPot(_)) {
        return None;
    }
    let mut tag = save::block_entity_data(key, entity, POT, None);
    save::write_stored_block_entity_components(&mut tag, entity, world.block_entity_source(key));
    Some(tag)
}

/// Writes the pot at `pos` from its saved `tag`, on the block entity it already is.
pub(super) fn put_pot(world: &mut World, pos: [i32; 3], tag: &Tag) {
    world.block_entities.insert(
        (pos[0], pos[1], pos[2]),
        BlockEntity::DecoratedPot(save::pot_fields(tag)),
    );
}

impl Game<'_> {
    /// `DecoratedPotBlockEntity.saveAdditional` for commands: a pure view of
    /// the existing saved state. Unlike pot_tag, this never unpacks loot.
    pub(super) fn pot_data(&self, pos: [i32; 3]) -> Option<Tag> {
        let state = self.world.block(pos[0], pos[1], pos[2]);
        if &*self.res.facts().get(state).name != "minecraft:decorated_pot" {
            return None;
        }
        let mut tag = saved_pot(&self.world, pos).unwrap_or_else(|| {
            Tag::compound([
                ("id", Tag::String("minecraft:decorated_pot".into())),
                ("x", Tag::Int(pos[0])),
                ("y", Tag::Int(pos[1])),
                ("z", Tag::Int(pos[2])),
            ])
        });
        tag = horizon_client::block_entity_nbt::canonical(&tag)?;
        if let Tag::Compound(map) = &mut tag {
            map.remove(&"keepPacked".into());
        }
        Some(tag)
    }
    /// `DecoratedPotBlockEntity.loadAdditional`: command edits and BlockInput
    /// loading write back to the same saved tag that live pot interactions use.
    pub(super) fn set_pot_data(&mut self, pos: [i32; 3], input: &Tag) -> Option<bool> {
        let before = self.pot_data(pos)?;
        let mut input = input.clone();
        if let Tag::Compound(map) = &mut input {
            for key in ["id", "x", "y", "z"] {
                map.insert(key.into(), before.get(key)?.clone());
            }
        }
        let mut tag = horizon_client::block_entity_nbt::canonical(&input)?;
        if let Tag::Compound(map) = &mut tag {
            map.remove(&"keepPacked".into());
        }
        let changed = tag != before;
        put_pot(&mut self.world, pos, &tag);
        let key = (pos[0], pos[1], pos[2]);
        self.world.set_block_entity_metadata(key, &tag);
        self.mark_block_entity_updated(key);
        Some(changed)
    }
    /// The pot's saved tag at `pos` with its loot unpacked (a new one for a
    /// pot without), or None when no pot is there.
    fn pot_tag(&mut self, pos: [i32; 3]) -> Option<Tag> {
        let state = self.world.block(pos[0], pos[1], pos[2]);
        if &*self.res.facts().get(state).name != "minecraft:decorated_pot" {
            return None;
        }
        let mut tag = saved_pot(&self.world, pos).unwrap_or_else(|| {
            Tag::compound([
                ("id", Tag::String("minecraft:decorated_pot".into())),
                ("x", Tag::Int(pos[0])),
                ("y", Tag::Int(pos[1])),
                ("z", Tag::Int(pos[2])),
            ])
        });
        let loot = self.server_loot.get();
        let place = self.loot_place_at(pos.map(|c| f64::from(c) + 0.5), None);
        horizon_world::loot::with_native_loot_place(place, || {
            unpack_loot(
                &mut tag,
                loot.as_deref(),
                &mut self.world.random,
                &mut self.rand_sequences,
                self.level.seed,
            );
        });
        Some(tag)
    }
    /// The pot's item or empty-hand method, on the captured block state.
    pub(super) fn use_decorated_pot(
        &mut self,
        pos: [i32; 3],
        state: horizon_world::registry::BlockStateId,
        held: Option<&ItemStack>,
        branch: horizon_world::level::UseBranch,
    ) -> Option<mod_api::InteractionResult> {
        use mod_api::InteractionResult as Answer;
        if &*self.res.facts().get(state).name != "minecraft:decorated_pot" {
            return None;
        }
        if matches!(branch, horizon_world::level::UseBranch::WithoutItem) {
            let current = self.world.block(pos[0], pos[1], pos[2]);
            if &*self.res.facts().get(current).name != "minecraft:decorated_pot" {
                return Some(Answer::Pass);
            }
            self.audio.play(
                "minecraft:block.decorated_pot.insert_fail",
                Some(pos.map(|v| f64::from(v) + 0.5)),
                1.0,
                1.0,
            );
            self.block_entity_event(pos, 1, WOBBLE_NEGATIVE);
            self.lan_block_event(pos, 1, WOBBLE_NEGATIVE);
            self.post_block_game_event("minecraft:block_change", pos, Some(Who::Player), None);
            return Some(Answer::Success);
        }
        let Some(mut tag) = self.pot_tag(pos) else {
            return Some(Answer::Pass);
        };
        let mut pot_item = super::machines::pot_item(&tag, self.items());
        let insertable = held.filter(|stack| match &pot_item {
            None => true,
            Some(p) => p.same_item_same_components(stack) && p.count < self.max_stack(p),
        });
        let center = pos.map(|v| f64::from(v) + 0.5);
        let Some(stack) = insertable else {
            put_pot(&mut self.world, pos, &tag);
            return Some(Answer::TryWithEmptyHand);
        };
        let stack = stack.clone();
        self.block_entity_event(pos, 1, WOBBLE_POSITIVE);
        self.lan_block_event(pos, 1, WOBBLE_POSITIVE);
        self.award_stat("used", &stack.item, 1);
        // consumeAndReturn(1): one item goes in (a creative player keeps theirs).
        let inserted = match &mut pot_item {
            Some(p) => {
                p.count += 1;
                p
            }
            None => pot_item.insert(ItemStack {
                count: 1,
                ..stack.clone()
            }),
        };
        let pitch_bend = inserted.count as f32 / self.max_stack(inserted) as f32;
        if let (Tag::Compound(map), Some(item)) = (&mut tag, &pot_item) {
            map.insert("item".into(), save::item_to_nbt(item));
        }
        put_pot(&mut self.world, pos, &tag);
        // The sherds and item go to the guests (BlockEntityData).
        self.mark_block_entity_updated((pos[0], pos[1], pos[2]));
        self.consume_held();
        self.audio.play(
            "minecraft:block.decorated_pot.insert",
            Some(center),
            1.0,
            0.7 + 0.5 * pitch_bend,
        );
        // ServerLevel.sendParticles(DUST_PLUME, x + 0.5, y + 1.2, z + 0.5, 7, 0, 0, 0, 0):
        // the server draws none of it; the players within 32 blocks do, the window included.
        let plume = ParticleOptions::simple(ParticleType::DustPlume);
        let plume_at = [center[0], f64::from(pos[1]) + 1.2, center[2]];
        self.particles
            .send_particles(&plume, plume_at, [0.0; 3], 0.0, 7);
        self.lan_send_particles(super::lan_particles::QueuedParticle {
            dimension: self.dim.id(),
            options: plume.into(),
            state: None,
            at: plume_at,
            spread: [0.0; 3],
            speed: [0.0; 3],
            count: 7,
            randomization: 0,
        });
        // `DecoratedPotBlockEntity.setChanged()`: a comparator beside the pot re-reads it.
        self.container_changed((pos[0], pos[1], pos[2]));
        self.post_block_game_event("minecraft:block_change", pos, Some(Who::Player), None);
        Some(Answer::Success)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::game_tests::tests::server_game;
    use horizon_mod_runtime::attachments::{
        AttachmentCodec, AttachmentError, AttachmentType, Holder,
    };

    static MARK: AttachmentType<i32> = AttachmentType {
        namespace: "pot_test",
        name: "mark",
        default: || 0,
        codec: Some(AttachmentCodec {
            encode: |n| Ok([("n".into(), Tag::Int(*n))].into()),
            decode: |form| match form.get(&"n".into()) {
                Some(Tag::Int(n)) => Ok(*n),
                _ => Err(AttachmentError::Decode),
            },
        }),
        copy_on_death: false,
        sync: false,
    };

    /// A mod reads a pot and keeps data on it as on any block entity: the same one while an item
    /// goes in, there again after a save, gone with the pot.
    #[test]
    #[ignore = "daily"]
    fn a_mod_holds_a_decorated_pot() {
        let mut resources = None;
        let mut game = server_game(&mut resources);
        game.build_registries();
        game.set_allow_commands(true);
        let pos = [5, 200, 5];
        let holder = Holder::BlockEntity(pos);
        let level = game.level(game.dim.id()).unwrap();
        assert!(game.block_entity(level, pos).is_none());
        assert!(game.run_command("setblock 5 200 5 decorated_pot"));
        assert!(game.block_entity(level, pos).is_some(), "a plain pot");
        assert!(game.run_command(
            "setblock 5 200 5 decorated_pot[facing=east]{sherds:{front:\"minecraft:angler_pottery_sherd\"}}"
        ));
        let pot = game.block_entity(level, pos).unwrap();
        let read = |game: &Game<'_>, key: &str| {
            let pot = game.block_entity(level, pos).unwrap();
            game.block_entity_data(pot)
                .unwrap()
                .get(&key.into())
                .cloned()
        };
        assert!(read(&game, "sherds").is_some());
        assert_eq!(read(&game, "item"), None);
        let host: &mut dyn mod_api::Host = &mut game;
        MARK.set(host, holder, 7).unwrap();

        assert!(
            game.run_command("data merge block 5 200 5 {item:{id:\"minecraft:stone\",count:3}}")
        );
        assert_eq!(game.block_entity(level, pos), Some(pot));
        assert!(read(&game, "sherds").is_some() && read(&game, "item").is_some());

        let batch = game.with_entities(game.world.chunks.values());
        let chunk = batch.iter().find(|c| (c.x, c.z) == (0, 0)).unwrap();
        let encoded = save::encode(chunk, game.pack.assets.registry, world_biomes!(game));
        let Some(Tag::List(saved)) = encoded.tag.get("block_entities") else {
            panic!("no block entities");
        };
        assert_eq!(saved.len(), 1, "saved once: {saved:?}");
        let loaded = save::decode(&encoded, game.pack.assets.registry, world_biomes!(game));
        let loaded = loaded.unwrap();
        assert_eq!(loaded.block_entities.len(), 1);
        let mut kept = loaded.saved.unwrap().block_entity_attachments[0].1.clone();
        assert_eq!(MARK.get(&mut kept, holder), Ok(7));

        assert!(game.run_command("setblock 5 200 5 air destroy"));
        assert!(game.block_entity(level, pos).is_none());
        let host: &mut dyn mod_api::Host = &mut game;
        assert_eq!(
            MARK.set(host, holder, 8),
            Err(AttachmentError::MissingHolder)
        );
        let mut dropped: Vec<_> = game
            .dropped
            .iter()
            .map(|d| (d.stack.item.to_string(), d.stack.count))
            .collect();
        dropped.sort();
        assert_eq!(
            dropped,
            [
                ("minecraft:decorated_pot".to_owned(), 1),
                ("minecraft:stone".to_owned(), 3)
            ]
        );
    }
}
