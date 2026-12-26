//! NeoForge's global loot modifiers as data: `data/neoforge/loot_modifiers/global_loot_modifiers.json`
//! lists modifier ids, each `data/<ns>/loot_modifiers/<path>.json` names a type a mod registered
//! (`Registrar::loot_modifier_type`) with `conditions` and the type's own fields.
use super::*;
use horizon_gameplay::api_values::TryIntoEngine;
use mod_api::LootDrops;
use serde_json::Value;

/// One listed modifier, read when the world's tables load.
pub(in crate::game) struct LootModifier {
    id: String,
    kind: String,
    conditions: Value,
    /// The file's JSON text, handed to the type's handler.
    fields: String,
}

impl LootModifier {
    /// Whether its conditions read an entity's NBT.
    pub(in crate::game) fn asks_nbt(&self) -> bool {
        let mut asked = horizon_world::loot::world::Asked::default();
        asked.add(&self.conditions);
        asked.nbt
    }
}

const LIST: &str = "loot_modifiers/neoforge:global_loot_modifiers";

/// The modifiers the packs list, in list order. Bad files are logged and left out.
pub(in crate::game) fn read_loot_modifiers(files: &[(String, Vec<Vec<u8>>)]) -> Vec<LootModifier> {
    let find = |key: &str| files.iter().find(|(k, _)| k == key).map(|(_, f)| f);
    let mut ids: Vec<String> = Vec::new();
    for bytes in find(LIST).into_iter().flatten() {
        let Ok(list) = serde_json::from_slice::<Value>(bytes) else {
            log::warn!("Horizon: global_loot_modifiers.json is not valid JSON; skipped");
            continue;
        };
        if list["replace"].as_bool() == Some(true) {
            ids.clear();
        }
        ids.extend(
            list["entries"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| e.as_str().map(str::to_owned)),
        );
    }
    ids.into_iter()
        .filter_map(|id| {
            let Some(bytes) = find(&format!("loot_modifiers/{id}")).and_then(|f| f.last()) else {
                log::warn!("Horizon: loot modifier {id} is listed but has no file; skipped");
                return None;
            };
            let Ok(file) = serde_json::from_slice::<Value>(bytes) else {
                log::warn!("Horizon: loot modifier {id} is not valid JSON; skipped");
                return None;
            };
            let mut conditions = file.get("conditions").cloned().unwrap_or(Value::Null);
            horizon_world::default_namespace::complete_loot(&mut conditions);
            let Some(kind) = file["type"].as_str().map(str::to_owned) else {
                log::warn!("Horizon: loot modifier {id} has no type; skipped");
                return None;
            };
            Some(LootModifier {
                id,
                kind,
                conditions,
                fields: String::from_utf8_lossy(bytes).into_owned(),
            })
        })
        .collect()
}

/// What a call site knows of the roll beyond `LootDrops`.
#[derive(Default)]
pub(in crate::game) struct RollFacts {
    /// `THIS_ENTITY`: the dead mob, the entity a use dropped from, or the player.
    pub entity: Option<horizon_world::loot::LootEntity>,
    /// Where the roll happens (`location_check`); the origin and dimension when none.
    pub place: Option<horizon_world::loot::LootPlace>,
    /// `LAST_DAMAGE_PLAYER` is set.
    pub killed_by_player: bool,
    /// `ATTACKING_ENTITY`: the player or mob that caused the death.
    pub attacker: Option<horizon_world::loot::LootEntity>,
}

/// Run `modifiers` over `drops`, in list order.
pub(in crate::game) fn run_loot_modifiers(
    modifiers: &[LootModifier],
    items: &horizon_client::items::Items,
    registry: &horizon_world::registry::BlockRegistry,
    loot: Option<&horizon_world::loot::LootData>,
    context: &LootDrops<'_>,
    facts: RollFacts,
    drops: &mut Vec<ItemStack>,
) {
    if modifiers.is_empty() {
        return;
    }
    let block = context
        .block
        .and_then(|(_, state)| state.try_into_engine(&()).ok())
        .and_then(|id| registry.state(id));
    let held = context
        .tool
        .and_then(|tool| tool.try_into_engine(items).ok());
    let place = facts
        .place
        .unwrap_or_else(|| horizon_world::loot::LootPlace {
            origin: Some(context.origin),
            level: Some(horizon_world::loot::LootLevel {
                dimension: context.dimension.into(),
                ..Default::default()
            }),
            ..Default::default()
        });
    let matcher = |predicate: &Value, entity: &horizon_world::loot::LootEntity| {
        loot.is_some_and(|data| data.entity_matches(predicate, Some(entity)))
    };
    let params = horizon_client::items::ModifierConditionParams {
        table: context.table,
        block: block.map(|b| (b.name.as_str(), &b.properties)),
        held: held.as_ref(),
        explosion: context.explosion,
        player: context.player.is_some(),
        killed_by_player: facts.killed_by_player,
        entity: facts.entity.as_ref().map(|e| (e, &matcher as _)),
        attacker: facts.attacker.as_ref().map(|e| (e, &matcher as _)),
        place: Some(&place),
    };
    let seed = context.origin.iter().fold(7i64, |s, c| {
        s.wrapping_mul(31).wrapping_add(c.to_bits() as i64)
    });
    let mut random = horizon_core::random::LegacyRandom::new(seed);
    let ctx = mod_api::LootModifierContext::from_drops(context);
    let mut current = drops.clone();
    for modifier in modifiers {
        let Some(handler) = mod_api::__private::game::loot_modifier_handler(&modifier.kind) else {
            log::warn!(
                "Horizon: loot modifier {} has unknown type {}; skipped",
                modifier.id,
                modifier.kind
            );
            continue;
        };
        if !items.loot_modifier_condition(&modifier.conditions, params, &mut random) {
            continue;
        }
        let Ok(api) = current
            .iter()
            .map(TryIntoApi::try_into_api)
            .collect::<std::result::Result<Vec<_>, _>>()
        else {
            continue;
        };
        match handler.apply(api, ctx.clone(), &modifier.fields) {
            Ok(out) => match out
                .iter()
                .map(|s| s.try_into_engine(items))
                .collect::<std::result::Result<Vec<_>, _>>()
            {
                Ok(stacks) => current = stacks,
                Err(e) => log::warn!(
                    "Horizon: loot modifier {} returned a bad stack: {e:?}",
                    modifier.id
                ),
            },
            Err(e) => log::warn!("Horizon: loot modifier {} failed: {e}", modifier.id),
        }
    }
    *drops = current;
}

impl Game<'_> {
    /// Whether the world's packs list any modifier (the roll's drops are then worth collecting).
    pub(in crate::game) fn has_loot_modifiers(&self) -> bool {
        self.world_tables
            .as_ref()
            .is_some_and(|t| !t.loot_modifiers.is_empty())
    }
    /// The facts a call site's `LootDrops` implies: `this` is the dying mob or the player.
    pub(in crate::game) fn loot_roll_facts(&mut self, context: &LootDrops<'_>) -> RollFacts {
        let state = context
            .block
            .and_then(|(_, state)| state.try_into_engine(&()).ok());
        let place = self.loot_place_with_block(context.origin, None, state);
        let entity = match context.entity {
            Some((id, kind)) => Some(
                self.mobs
                    .iter()
                    .find(|m| m.id == id)
                    .map(|m| self.mob_loot_entity(m))
                    .unwrap_or_else(|| horizon_world::loot::LootEntity::new(kind)),
            ),
            None if context.player.is_some() => Some(self.killer_loot_entity(None)),
            None => None,
        };
        let killed = !context.used && context.entity.is_some();
        let guest_where = |game: &Self, f: &dyn Fn(&horizon_client::lan::guest::Guest) -> bool| {
            game.lan
                .iter()
                .flat_map(|h| h.hub.guests.iter())
                .find(|g| f(g) && Some(g.conn) != game.lan_acting)
                .map(|g| g.conn)
        };
        // The causing entity's id first (a player or a mob), else the credited player.
        let causing = context.damage_source.map_or(0, |s| s.causing);
        let attacker = if !killed {
            None
        } else if causing > 0 && self.player.is_some() && causing == self.own_entity_id() {
            Some(self.killer_loot_entity(None))
        } else if let Some(conn) = (causing > 0)
            .then(|| guest_where(self, &|g| g.entity_id == causing))
            .flatten()
        {
            Some(self.killer_loot_entity(Some(conn)))
        } else if let Some(m) = self
            .mobs
            .iter()
            .find(|m| causing > 0 && m.id == causing as u32)
        {
            Some(self.mob_loot_entity(m))
        } else if let Some(uuid) = context.player {
            let guest = guest_where(self, &|g| g.uuid == uuid);
            Some(self.killer_loot_entity(guest))
        } else {
            None
        };
        RollFacts {
            entity,
            place: Some(place),
            killed_by_player: killed && context.player.is_some(),
            attacker,
        }
    }
    /// Run the listed modifiers over `drops`, in list order, before the `loot_drops` listeners.
    pub(in crate::game) fn apply_loot_modifiers(
        &mut self,
        context: &LootDrops<'_>,
        drops: &mut Vec<ItemStack>,
    ) {
        if !self.has_loot_modifiers() {
            return;
        }
        let facts = self.loot_roll_facts(context);
        let loot = self.server_loot.get().or_else(|| {
            horizon_client::structure_blocks::loot_data(
                &self.options.resources,
                &self.pack_files(),
                self.res.item_defaults(),
            )
        });
        let Some(tables) = self.world_tables.as_ref() else {
            return;
        };
        run_loot_modifiers(
            &tables.loot_modifiers,
            &tables.items,
            self.pack.assets.registry,
            loot.as_deref(),
            context,
            facts,
            drops,
        );
    }
    /// A table rolled outside a drop site (`/loot`, fishing, brushing): run the modifiers
    /// over `drops` with what the caller knows.
    pub(in crate::game) fn apply_table_modifiers(
        &mut self,
        table: &str,
        origin: [f64; 3],
        entity: Option<(u32, &str)>,
        player: Option<u128>,
        tool: Option<&ItemStack>,
        drops: &mut Vec<ItemStack>,
    ) {
        if !self.has_loot_modifiers() {
            return;
        }
        let Ok(snapshot) = tool.try_into_api() else {
            return;
        };
        let context = LootDrops::from(mod_api::__private::built::LootDrops {
            weapon: None,
            damage_source: None,
            table,
            dimension: self.dim.id(),
            origin,
            block: None,
            entity,
            player,
            tool: snapshot.as_ref(),
            explosion: None,
            used: false,
        });
        self.apply_loot_modifiers(&context, drops);
        drops.retain(|stack| stack.count > 0 && &*stack.item != "minecraft:air");
    }
    /// A table rolled inside a block entity's own tick (vault, trial spawner), where the
    /// game is only borrowed: the modifiers see the table, the origin and the dimension.
    pub(in crate::game) fn modify_roll(
        &self,
        loot: &horizon_world::loot::LootData,
        table: &str,
        origin: [f64; 3],
        drops: &mut Vec<ItemStack>,
    ) {
        let Some(tables) = self.world_tables.as_ref() else {
            return;
        };
        if tables.loot_modifiers.is_empty() {
            return;
        }
        let context = LootDrops::from(mod_api::__private::built::LootDrops {
            weapon: None,
            damage_source: None,
            table,
            dimension: self.dim.id(),
            origin,
            block: None,
            entity: None,
            player: None,
            tool: None,
            explosion: None,
            used: false,
        });
        run_loot_modifiers(
            &tables.loot_modifiers,
            &tables.items,
            self.pack.assets.registry,
            Some(loot),
            &context,
            RollFacts::default(),
            drops,
        );
        drops.retain(|stack| stack.count > 0 && &*stack.item != "minecraft:air");
    }
}
