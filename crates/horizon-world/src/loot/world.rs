//! What loot data may read of the server beyond the roll's place: scores,
//! command storages and world clocks. The game publishes a snapshot before a
//! roll, of no more than the loaded data [`Asked`] for.
use super::{ExplorationMap, current_native_loot_place};
use horizon_core::nbt::Tag;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

/// A snapshot of the server's side of a `LootContext.getLevel`.
#[derive(Debug, Default)]
pub struct LootWorld {
    /// Scores by objective, then by score holder.
    pub scores: HashMap<String, HashMap<String, i32>>,
    /// `CommandStorage` by id.
    pub storages: HashMap<String, Tag>,
    /// `ClockManager` total ticks by `WorldClock` id.
    pub clocks: HashMap<String, i64>,
    /// How to read an NBT path, which needs a crate above this one.
    pub paths: Option<NbtPaths>,
}

/// The two reads loot data makes of an `NbtPathArgument.NbtPath`.
#[derive(Clone, Copy, Debug)]
pub struct NbtPaths {
    /// The one number at a path, as the int and the float it converts to.
    pub number: fn(&Tag, &str) -> Option<(i32, f32)>,
    /// `CopyCustomDataFunction.CopyOperation.apply` of each of a function's
    /// `ops`, from a source to a stack's data; whether one wrote.
    pub copy: fn(&Value, &Tag, &mut Tag) -> bool,
}

/// `ServerLevel.findNearestMapStructure` and `MapItem.applyNewSavedData` of one level: from a
/// block, the id of the map made and its `map_decorations`, or None when nothing is found.
pub type MapMaker = Rc<dyn Fn(&ExplorationMap, [i32; 3]) -> Option<(i32, Tag)>>;

thread_local! {
    static WORLD: RefCell<Rc<LootWorld>> = RefCell::default();
    static MAPS: RefCell<Option<(String, MapMaker)>> = const { RefCell::new(None) };
}

/// The dimension the rolls on this thread are in from now on, and its map maker.
pub fn set_map_maker(maker: Option<(String, MapMaker)>) {
    MAPS.with(|maps| *maps.borrow_mut() = maker);
}

/// The published maker, if the roll's place is in its dimension, with the block of the roll's
/// ORIGIN.
pub(super) fn map_maker() -> Option<(MapMaker, [i32; 3])> {
    let place = current_native_loot_place()?;
    let origin = place.origin?.map(|v| v.floor() as i32);
    let (dimension, maker) = MAPS.with(|maps| maps.borrow().clone())?;
    let level = place.level.as_ref()?;
    (level.dimension == dimension).then_some((maker, origin))
}

/// Publish what the rolls on this thread read from now on.
pub fn set_loot_world(world: LootWorld) {
    WORLD.with(|w| *w.borrow_mut() = Rc::new(world));
}

/// What of the server some loot data names, so the game publishes only that.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    pub objectives: BTreeSet<String>,
    pub storages: BTreeSet<String>,
    /// Environment attributes, for [`super::LootPlace::attributes`].
    pub attributes: BTreeSet<String>,
    pub clocks: bool,
    /// An entity predicate reads the entity as saved, for [`super::LootEntity::nbt`].
    pub nbt: bool,
    /// The structure tags exploration maps look for.
    pub maps: BTreeSet<String>,
}
impl Asked {
    /// Add what a table, predicate, modifier or provider names.
    pub fn add(&mut self, value: &Value) {
        let map = match value {
            Value::Array(list) => return list.iter().for_each(|value| self.add(value)),
            Value::Object(map) => map,
            _ => return,
        };
        self.nbt |= map.contains_key("minecraft:nbt");
        let id = |key: &str| {
            let id = map.get(key).and_then(Value::as_str)?;
            Some(horizon_core::identifier::parse_or_keep(id))
        };
        match map.get("type").and_then(Value::as_str).unwrap_or("") {
            "minecraft:score" => {
                let objective = map.get("score").and_then(Value::as_str);
                self.objectives.extend(objective.map(str::to_owned));
            }
            "minecraft:entity_scores" => {
                let scores = map.get("scores").and_then(Value::as_object);
                self.objectives
                    .extend(scores.into_iter().flatten().map(|(name, _)| name.clone()));
            }
            // A number provider's id, and a copied tag's.
            "minecraft:storage" => self
                .storages
                .extend(id("storage").into_iter().chain(id("source"))),
            "minecraft:environment_attribute" | "minecraft:environment_attribute_check" => {
                self.attributes.extend(id("attribute"));
            }
            "minecraft:time_check" => self.clocks = true,
            "minecraft:exploration_map" => {
                self.maps
                    .insert(ExplorationMap::from_json(value).destination);
            }
            _ => {}
        }
        map.values().for_each(|value| self.add(value));
    }
}

/// `Scoreboard.getPlayerScoreInfo` of a holder's name.
pub fn score(holder: &str, objective: &str) -> Option<i32> {
    WORLD.with(|w| w.borrow().scores.get(objective)?.get(holder).copied())
}

/// `CommandStorage.get`: an unknown storage is an empty compound.
pub fn storage(id: &str) -> Option<Tag> {
    let id = horizon_core::identifier::parse_or_keep(id);
    let saved = WORLD.with(|w| w.borrow().storages.get(&id).cloned());
    Some(saved.unwrap_or_else(|| Tag::compound(Vec::<(&str, Tag)>::new())))
}

/// `StoredNumberAccess.getNumericTag`.
pub fn stored(storage_id: &str, path: &str) -> Option<(i32, f32)> {
    let paths = WORLD.with(|w| w.borrow().paths)?;
    (paths.number)(&storage(storage_id)?, path)
}

/// [`NbtPaths::copy`] with the published reader.
pub fn copy_custom_data(ops: &Value, source: &Tag, data: &mut Tag) -> bool {
    let paths = WORLD.with(|w| w.borrow().paths);
    paths.is_some_and(|paths| (paths.copy)(ops, source, data))
}

/// `ClockManager.getInstance(clock).totalTicks()`: the published clock, else
/// the roll's day time.
pub fn clock(id: &str) -> i64 {
    let id = horizon_core::identifier::parse_or_keep(id);
    let known = WORLD.with(|w| w.borrow().clocks.get(&id).copied());
    known.unwrap_or_else(|| {
        let place = current_native_loot_place();
        let level = place.as_deref().and_then(|place| place.level.as_ref());
        level.map_or(0, |level| level.day_time)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asked_names_what_nested_data_reads() {
        let mut asked = Asked::default();
        asked.add(&serde_json::json!({"pools": [{
            "rolls": {"type": "minecraft:score", "target": "this", "score": "luck"},
            "conditions": [
                {"type": "minecraft:entity_scores", "entity": "this", "scores": {"kills": 1}},
                {"type": "minecraft:environment_attribute_check", "attribute": "a", "value": 1}
            ],
            "entries": [{"type": "minecraft:item", "name": "minecraft:stone", "functions": [
                {"type": "minecraft:copy_custom_data",
                 "source": {"type": "minecraft:storage", "source": "test:from"}},
                {"type": "minecraft:set_count",
                 "count": {"type": "minecraft:storage", "storage": "test:n", "path": "n"}}
            ]}]
        }]}));
        let set = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect();
        let expected = Asked {
            objectives: set(&["kills", "luck"]),
            storages: set(&["test:from", "test:n"]),
            attributes: set(&["minecraft:a"]),
            clocks: false,
            nbt: false,
            maps: BTreeSet::new(),
        };
        assert_eq!(asked, expected);
    }
}
