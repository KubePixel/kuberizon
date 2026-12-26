//! What a loot roll reads of the game around it: the level at its place, and
//! the scores, storages, clocks and environment attributes the loaded loot
//! data asks for.
use super::Game;
use horizon_client::items::ItemStack;
use horizon_world::environment_attributes::Value as Attribute;
use horizon_world::loot::with_native_loot_place;
use horizon_world::loot::world::{Asked, LootWorld, set_loot_world};
use serde_json::Value;

impl Game<'_> {
    /// Publish what `asked` names of the server for the rolls that follow.
    pub(super) fn publish_loot_world(&self, asked: &Asked) {
        self.publish_map_maker(&asked.maps);
        let maps = asked.maps.clone();
        if *asked
            == (Asked {
                maps,
                nbt: asked.nbt,
                ..Asked::default()
            })
        {
            return;
        }
        let mut world = LootWorld {
            paths: Some(horizon_client::items::LOOT_PATHS),
            ..LootWorld::default()
        };
        for objective in &asked.objectives {
            let holders = self.score.board.scores.iter();
            let scores = holders.filter_map(|(holder, scores)| {
                Some((holder.clone(), scores.get(objective)?.value))
            });
            world.scores.insert(objective.clone(), scores.collect());
        }
        for id in &asked.storages {
            world
                .storages
                .insert(id.clone(), self.score.storage.get(id));
        }
        if asked.clocks {
            let clocks = self.ui.command_clocks.keys().map(String::as_str);
            let own = [self.active_clock(), "minecraft:the_end"];
            world.clocks = clocks
                .chain(own)
                .map(|clock| (clock.to_owned(), self.command_clock_time(clock)))
                .collect();
        }
        set_loot_world(world);
    }
    /// The value of an environment attribute at `origin`, as loot data writes it.
    // shortcut: a colour attribute is not given, encode it when loot data
    // compares one.
    pub(super) fn loot_attribute(&self, id: &str, origin: [f64; 3]) -> Option<Value> {
        let level = self.level(self.dim.id())?;
        match self.level_environment_value(level, id, origin)? {
            Attribute::Bool(value) => Some(value.into()),
            Attribute::Float(value) => Some(value.into()),
            Attribute::Other(value) => Some(value),
            Attribute::Rgb(_) | Attribute::Argb(_) => None,
        }
    }
    /// The environment attributes at `origin` that `asked` names.
    pub(super) fn loot_attributes(&self, asked: &Asked, origin: [f64; 3]) -> Vec<(String, Value)> {
        let value = |id: &String| Some((id.clone(), self.loot_attribute(id, origin)?));
        asked.attributes.iter().filter_map(value).collect()
    }
    /// `ScoreHolder.getScoreboardName` of an entity other than a player; empty
    /// for one never asked for its UUID, which can hold no score.
    pub(super) fn loot_score_name(&self, id: u32) -> String {
        let uuid = self
            .known_resident_entity_uuid_at(self.dim.key(), id)
            .or_else(|| self.persist.uuids.get(&id).copied());
        uuid.map_or_else(String::new, |uuid| self.scoreboard_name(id, uuid))
    }
    /// Whether a loot table, a loot predicate or a global loot modifier reads an entity's NBT:
    /// saving an entity costs too much to do it for every death.
    pub(super) fn loot_asks_nbt(&self) -> bool {
        let modifiers = (self.world_tables.as_ref()).map_or(&[][..], |t| &t.loot_modifiers);
        self.server_loot.get().is_some_and(|loot| loot.asked().nbt)
            || modifiers.iter().any(|modifier| modifier.asks_nbt())
    }
    /// `LootTable.getRandomItems` of `table` rolled at `origin`.
    pub(super) fn loot_at(&mut self, table: &str, origin: [f64; 3]) -> Vec<ItemStack> {
        let place = self.loot_place_at(origin, None);
        with_native_loot_place(place, || self.sequence_loot(table, table, None))
    }
}
