//! `LootPool` and its entries, as both loot engines choose from them.
use super::functions::Roll;
use super::int_value;
use horizon_core::identifier::parse_or_keep;
use serde_json::Value;

/// A roll that can look tables up, which live for `'t`.
pub trait Tables<'t>: Roll {
    /// The tables a `loot_table` entry's `value` names ([`tables`]).
    fn tables(&self, value: &'t Value) -> Vec<&'t Value>;
}

/// A pool entry that can be chosen.
pub struct Choice<'v> {
    pub entry: &'v Value,
    /// The one item or table of an expanded entry.
    pub one: Option<One<'v>>,
    /// The modifiers of the containers around it, from the inside out.
    pub outer: Vec<&'v Value>,
}

pub enum One<'v> {
    Item(String),
    Table(&'v Value),
}

impl<'v> Choice<'v> {
    fn of(entry: &'v Value, one: Option<One<'v>>) -> Self {
        Self {
            entry,
            one,
            outer: Vec::new(),
        }
    }
    /// The modifiers a stack of this entry goes through, in order.
    pub fn modifiers(&self) -> impl Iterator<Item = &'v Value> {
        std::iter::once(&self.entry["modifier"]).chain(self.outer.iter().copied())
    }
}

/// The number of rolls of a pool: its `rolls`, then `floor(bonus_rolls * luck)`
/// more. The bonus is drawn without luck too.
pub fn rolls(ctx: &mut impl Roll, pool: &Value) -> i32 {
    let rolls = ctx.int(&pool["rolls"]);
    let bonus = ctx.float(&pool["bonus_rolls"]) * ctx.luck();
    rolls.wrapping_add(bonus.floor() as i32)
}

/// `LootPool.addRandomItem`: the entry one roll picks.
pub fn choose<'v>(ctx: &mut impl Tables<'v>, pool: &'v Value) -> Option<Choice<'v>> {
    let mut valid = Vec::new();
    for entry in pool["entries"].as_array().into_iter().flatten() {
        expand(ctx, entry, &mut valid);
    }
    // EntryBase.getWeight: max(floor(weight + quality * luck), 0).
    let luck = ctx.luck();
    let weight = |choice: &Choice<'_>| {
        let field = |key: &str, or: i64| int_value(&choice.entry[key]).unwrap_or(or) as f32;
        i64::from((field("weight", 1) + field("quality", 0) * luck).floor() as i32)
    };
    valid.retain(|choice| weight(choice) > 0);
    if valid.len() < 2 {
        return valid.pop();
    }
    let mut index = ctx.next_weight(valid.iter().map(weight).sum());
    let at = valid.iter().position(|choice| {
        index -= weight(choice);
        index < 0
    })?;
    Some(valid.swap_remove(at))
}

/// `LootPoolEntryContainer.expand`: the entries that can run, and whether the
/// container did. Its own modifier goes on each of them (`adjustOutput`).
pub fn expand<'v>(ctx: &mut impl Tables<'v>, entry: &'v Value, out: &mut Vec<Choice<'v>>) -> bool {
    if !ctx.runs(entry) {
        return false;
    }
    let first = out.len();
    let mut children = entry["children"].as_array().into_iter().flatten();
    let expanded = entry["expand"].as_bool() == Some(true);
    let ran = match entry["type"].as_str().unwrap_or("") {
        "minecraft:alternatives" => children.any(|c| expand(ctx, c, out)),
        "minecraft:group" => {
            for c in children {
                expand(ctx, c, out);
            }
            true
        }
        "minecraft:sequence" => children.all(|c| expand(ctx, c, out)),
        // One choice for each item or table.
        "minecraft:tag" if expanded => {
            let items = ctx.holder_set("item", &entry["items"]).into_iter();
            out.extend(items.map(|item| Choice::of(entry, Some(One::Item(item)))));
            return true;
        }
        "minecraft:loot_table" if expanded => {
            let tables = ctx.tables(&entry["value"]).into_iter();
            out.extend(tables.map(|table| Choice::of(entry, Some(One::Table(table)))));
            return true;
        }
        "minecraft:item"
        | "minecraft:empty"
        | "minecraft:tag"
        | "minecraft:loot_table"
        | "minecraft:dynamic"
        | "minecraft:slots" => {
            out.push(Choice::of(entry, None));
            return true;
        }
        _ => false,
    };
    if !entry["modifier"].is_null() {
        for choice in &mut out[first..] {
            choice.outer.push(&entry["modifier"]);
        }
    }
    ran
}

/// The tables a `loot_table` entry's `value` names: an id, a `#tag`, an inline
/// table or a list of them.
pub fn tables<'v>(
    value: &'v Value,
    named: impl Fn(&str) -> Option<&'v Value>,
    tagged: impl Fn(&str) -> Vec<String>,
) -> Vec<&'v Value> {
    let list = match value {
        Value::Array(list) => list.as_slice(),
        one => std::slice::from_ref(one),
    };
    let mut tables = Vec::new();
    for value in list {
        match value {
            Value::String(id) => match id.strip_prefix('#') {
                Some(tag) => {
                    let ids = tagged(&parse_or_keep(tag));
                    tables.extend(ids.iter().filter_map(|id| named(id)));
                }
                None => tables.extend(named(id)),
            },
            Value::Object(_) => tables.push(value),
            _ => {}
        }
    }
    tables
}
