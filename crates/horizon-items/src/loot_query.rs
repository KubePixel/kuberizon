use super::*;
impl<R: RandomSource> LootContext<'_, R> {
    pub(super) fn stock_condition(&self, c: &Value) -> Option<bool> {
        // NeoForge's block loot asks the `shears_dig` ability where vanilla's asks for the
        // shears themselves (`BlockLootSubProvider.HAS_SHEARS`), so a mod's shearing tool drops
        // what the shears do; the shears still pass, through the ability's default.
        let shears_dig;
        let c = if is_has_shears(c) {
            shears_dig = serde_json::json!({
                "type": "neoforge:can_item_perform_ability",
                "ability": "shears_dig",
            });
            &shears_dig
        } else {
            c
        };
        if !matches!(
            c["type"].as_str(),
            Some("neoforge:loot_table_id" | "neoforge:can_item_perform_ability")
        ) {
            return None;
        }
        let tool = (c["type"].as_str() == Some("neoforge:can_item_perform_ability"))
            .then(|| {
                self.held
                    .filter(|s| s.count > 0 && &*s.item != "minecraft:air")
                    .map(loot_of)
            })
            .flatten();
        horizon_world::loot::query::condition(c, &self.query, tool.as_ref(), |item, ability| {
            self.items.vanilla_can_perform(item, ability)
        })
    }
    pub(super) fn evaluate_named_root(
        &self,
        table: &Value,
        random: &mut R,
        id: &str,
    ) -> Vec<ItemStack> {
        let items = self.roll(table, random);
        self.query.finish(Some(id));
        items
    }
    pub(super) fn evaluate_root(&self, table: &Value, random: &mut R) -> Vec<ItemStack> {
        let items = self.roll(table, random);
        self.query.finish(None);
        items
    }
    /// The context a mod's own loot kind sees in this engine: the block and
    /// the tool it has, and a seed from the roll's random. The entity, the
    /// damage, the player and the biome belong to the main loot engine's
    /// rolls; they are None here (docs/modding/src/how-to/native-mods.md).
    pub(super) fn native_loot_context(
        &self,
        random: &mut R,
    ) -> horizon_world::loot::LootContext<'_> {
        horizon_world::loot::LootContext {
            queried_table_id: self.query.id(),
            queried_stack: self.query.queried_stack.clone(),
            entity: None,
            damage: None,
            player: None,
            block: (!self.block.is_empty()).then_some(self.block),
            tool: self.held.map(|h| horizon_world::loot::LootTool {
                item: h.item.to_string(),
                enchantments: h
                    .enchantments()
                    .iter()
                    .map(|(id, lvl)| (id.to_string(), *lvl as i32))
                    .collect(),
            }),
            luck: 0.0,
            biome: None,
            seed: random.next_long(),
            place: horizon_world::loot::current_native_loot_place(),
        }
    }
}

impl ItemStack {
    /// Convert loot facts using the same component write path as native loot functions.
    pub fn from_loot(value: &horizon_world::loot::LootStack) -> Self {
        let mut stack = Self {
            item: Arc::from(value.item.as_str()),
            count: 1,
            damage: 0,
            extra: None,
        };
        let before = loot_of(&stack);
        apply_loot(&before, value, &mut stack);
        stack
    }
}

impl Items {
    pub(super) fn block_drops_raw(
        &self,
        registry: &BlockRegistry,
        state: BlockStateId,
        roll: BlockLootRoll<'_>,
        random: &mut impl RandomSource,
        sequences: Option<(&mut crate::random_sequences::RandomSequences, i64)>,
    ) -> Vec<ItemStack> {
        let Some(block) = registry.state(state) else {
            return vec![];
        };
        let table = self.block_loot_table(registry, state);
        let Some(id) = table else {
            return vec![];
        };
        let Some(table) = self.loot.get(&id) else {
            return vec![];
        };
        horizon_world::loot::query::root(&id, || {
            // LootTable.getRandomItems draws from the table's random sequence.
            if let (Some(seq), Some(sequences)) = (
                table.get("random_sequence").and_then(Value::as_str),
                sequences,
            ) {
                let random = sequences.0.get(seq, sequences.1);
                return self.roll_block_table(table, &block.name, &block.properties, roll, random);
            }
            self.roll_block_table(table, &block.name, &block.properties, roll, random)
        })
    }
    /// `Block.dropFromBlockInteractLootTable`: the `block_interact` table `id`
    /// for a right click on `state` (its `match_block` conditions see the
    /// state), from the table's random sequence when it has one.
    pub fn interact_loot(
        &self,
        id: &str,
        registry: &BlockRegistry,
        state: BlockStateId,
        random: &mut impl RandomSource,
        sequences: &mut crate::random_sequences::RandomSequences,
        seed: i64,
    ) -> Vec<ItemStack> {
        let (Some(table), Some(block)) = (self.loot.get(id), registry.state(state)) else {
            return vec![];
        };
        horizon_world::loot::query::root(id, || {
            match table.get("random_sequence").and_then(Value::as_str) {
                Some(sequence) => {
                    let random = sequences.get(sequence, seed);
                    self.interact_roll(table, &block.name, &block.properties, random)
                }
                None => self.interact_roll(table, &block.name, &block.properties, random),
            }
        })
    }
}

#[cfg(test)]
#[path = "loot_query_tests.rs"]
mod tests;

/// Whether `c` is vanilla's `HAS_SHEARS`: a `match_tool` whose whole predicate is the shears.
fn is_has_shears(c: &Value) -> bool {
    c["type"].as_str() == Some("minecraft:match_tool")
        && c["predicate"].as_object().is_some_and(|p| {
            p.len() == 1 && p.get("items").and_then(Value::as_str) == Some("minecraft:shears")
        })
}

/// What a global loot modifier's `conditions` can read of a roll.
#[derive(Clone, Copy, Default)]
pub struct ModifierConditionParams<'a> {
    /// The table rolled (`neoforge:loot_table_id`).
    pub table: &'a str,
    /// The broken block's id and properties.
    pub block: Option<(&'a str, &'a horizon_world::chunk::BlockProperties)>,
    /// `LootContextParams.TOOL`.
    pub held: Option<&'a ItemStack>,
    /// The radius of the explosion that broke the block.
    pub explosion: Option<f32>,
    /// A player is the roll's `this_entity`.
    pub player: bool,
    /// `LAST_DAMAGE_PLAYER` is set (a player killed the mob).
    pub killed_by_player: bool,
    /// `LootContextParams.THIS_ENTITY`'s facts and the matcher of an entity predicate.
    pub entity: Option<EntityTarget<'a>>,
    /// `LootContextParams.ATTACKING_ENTITY`: the killer's facts and the same matcher.
    pub attacker: Option<EntityTarget<'a>>,
    /// Where the roll happens, for `minecraft:location_check`.
    pub place: Option<&'a horizon_world::loot::LootPlace>,
}

impl Items {
    /// Evaluate a loot condition (an object, a list or a predicate id) over a finished roll's
    /// facts, for the global loot modifiers. Conditions needing an entity's or a location's
    /// facts the params lack do not hold.
    pub fn loot_modifier_condition(
        &self,
        condition: &Value,
        params: ModifierConditionParams<'_>,
        random: &mut impl RandomSource,
    ) -> bool {
        let empty = horizon_world::chunk::BlockProperties::new();
        let (block, properties) = params.block.unwrap_or(("", &empty));
        let query = horizon_world::loot::query::current_query();
        query.set_id(params.table);
        let location = |c: &Value| {
            let place = params.place?;
            // An offset has nothing to read (the place holds the origin's facts only).
            if ["offsetX", "offsetY", "offsetZ"]
                .iter()
                .any(|axis| c[*axis].as_i64().is_some_and(|n| n != 0))
            {
                return None;
            }
            Some(horizon_world::loot::evaluate_location_check(
                c,
                Some(place),
                None,
                &|registry, value| self.holder_set(registry, value),
            ))
        };
        LootContext {
            query,
            items: self,
            block,
            properties,
            held: params.held,
            killed_by_player: params.killed_by_player,
            explosion_radius: params.explosion,
            this_entity: params.player || params.entity.is_some(),
            entity_levels: None,
            block_levels: None,
            target: params.entity,
            attacker: params.attacker,
            location: params
                .place
                .map(|_| &location as &dyn Fn(&Value) -> Option<bool>),
            keep_empty: false,
            dynamic: &[],
            visited: Default::default(),
        }
        .condition(condition, random)
    }
}
