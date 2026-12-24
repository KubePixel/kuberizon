//! The loot functions and conditions both loot engines share. An engine shows
//! its roll through [`Roll`]: the chests' and deaths' ([`super::LootData`]) and
//! the blocks' and commands' (`horizon_items::items::Items`).
use super::numbers::{self, NumberContext};
use super::*;
use crate::chunk::BlockProperties;
use horizon_core::json_nbt::json_to_tag;
use horizon_core::nbt::Compound;

/// What the shared functions and conditions read of a roll: its number
/// providers' context, the tables' registries and the loot parameters.
pub trait Roll: NumberContext {
    /// The ids of a published `HolderSet`: `#tag`, one id or a list.
    fn holder_set(&self, registry: &str, set: &Value) -> Vec<String>;
    /// Whether a pool or an entry runs: its `condition`.
    fn runs(&mut self, of: &Value) -> bool {
        self.holds(&of["condition"])
    }
    /// `LootContext.getLuck`.
    fn luck(&self) -> f32 {
        0.
    }
    /// A draw below a pool's total weight ([`super::weight_draw`]).
    fn next_weight(&mut self, total: i64) -> i64;
    /// `ItemPredicate.test`.
    fn item_matches(&self, predicate: &Value, stack: &LootStack) -> bool;
    /// The value `item`'s prototype has for a component.
    fn prototype(&self, item: &str, component: &str) -> Option<Tag>;
    /// The item's stack size.
    fn max_stack(&self, item: &str) -> i32;
    /// The smelting recipe `item` goes into: its result and count.
    fn smelted(&self, item: &str) -> Option<(String, i32)>;
    /// Apply an item modifier: an object, a list or a registry id.
    fn modify(&mut self, modifier: &Value, stack: LootStack) -> LootStack;
    /// `LootPoolEntryContainer.expand` with every entry rolled, unsplit.
    fn entry_stacks(&mut self, entry: &Value) -> Vec<LootStack>;
    /// `LootContextParams.TOOL`.
    fn tool(&self) -> Option<LootStack>;
    /// The tool's level of an enchantment, as `ApplyBonusCount` and
    /// `BonusLevelTableCondition` read it.
    fn tool_level(&mut self, enchantment: &str) -> i32;
    /// `LootContextParams.BLOCK_STATE`.
    fn block(&self) -> Option<&BlockProperties>;
    /// `MatchBlock.test`.
    fn match_block(&self, predicate: &Value) -> bool;
    /// `LootContextParams.EXPLOSION_RADIUS`.
    fn explosion_radius(&self) -> Option<f32>;
    /// The entity a `LootContext.EntityTarget` names, and none for a target
    /// the roll does not have.
    fn entity(&self, target: &str) -> Option<LootEntity>;
    /// `CopyCustomDataFunction`: the function's `ops` over the source tag and
    /// the stack's custom data.
    fn copy_custom_data(&self, ops: &Value, source: &Tag, data: &mut Tag) -> bool {
        world::copy_custom_data(ops, source, data)
    }
    /// `ContextIntProvider.getInt`.
    fn int(&mut self, provider: &Value) -> i32
    where
        Self: Sized,
    {
        numbers::int(self, provider)
    }
    /// `ContextFloatProvider.getFloat`.
    fn float(&mut self, provider: &Value) -> f32
    where
        Self: Sized,
    {
        numbers::float(self, provider)
    }
}

/// A saved component of the stack, as the last function left it.
fn component<'s>(stack: &'s LootStack, id: &str) -> Option<&'s Tag> {
    let patch = stack.components.iter().rev();
    let mut patch = patch.filter(|(k, _)| k.strip_prefix('!').unwrap_or(k) == id);
    patch
        .next()
        .filter(|(k, _)| !k.starts_with('!'))
        .and_then(|(_, value)| value.as_ref())
}

/// `ItemStack.getDamageValue`.
pub(super) fn damage(stack: &LootStack) -> i32 {
    component(stack, "minecraft:damage").map_or(stack.damage, |v| {
        crate::datafix::dynamic::as_int(Some(v), 0)
    })
}
/// `ItemStack.getMaxDamage` when `ItemStack.isDamageableItem` (MAX_DAMAGE and DAMAGE and no
/// UNBREAKABLE), else 0. `durability` is the item type's own, which brings both.
pub(super) fn max_damage(stack: &LootStack, durability: i32) -> i32 {
    let removed = |id: &str| {
        let mut patch = stack.components.iter().rev();
        patch
            .find(|(k, _)| k.strip_prefix('!').unwrap_or(k) == id)
            .is_some_and(|(k, value)| k.starts_with('!') || value.is_none())
    };
    let damaged = component(stack, "minecraft:damage").is_some();
    if component(stack, "minecraft:unbreakable").is_some()
        || removed("minecraft:max_damage")
        || removed("minecraft:damage")
        || !(durability > 0 || stack.damage > 0 || damaged)
    {
        return 0;
    }
    component(stack, "minecraft:max_damage")
        .map_or(durability, |v| crate::datafix::dynamic::as_int(Some(v), 0))
}

fn set_component(stack: &mut LootStack, id: &str, value: Tag) {
    (stack.components).retain(|(k, _)| k.strip_prefix('!').unwrap_or(k) != id);
    stack.components.push((id.to_owned(), Some(value)));
}

/// The stack's own component, else its item's.
fn component_or_prototype(ctx: &impl Roll, stack: &LootStack, id: &str) -> Option<Tag> {
    let patched = |(k, _): &(String, Option<Tag>)| k.strip_prefix('!').unwrap_or(k) == id;
    if stack.components.iter().any(patched) {
        return component(stack, id).cloned();
    }
    ctx.prototype(&stack.item, id)
}

fn fields(tag: Option<Tag>) -> Compound {
    match tag {
        Some(Tag::Compound(map)) => map,
        _ => Compound::default(),
    }
}

/// `DyeColor.getTextureDiffuseColor` by dye index.
pub const DYE_COLORS: [i32; 16] = [
    0xF9FFFE, 0xF9801D, 0xC74EBD, 0x3AB3DA, 0xFED83D, 0x80C71F, 0xF38BAA, 0x474F52, 0x9D9D97,
    0x169C9C, 0x8932B8, 0x3C44AA, 0x835432, 0x5E7C16, 0xB02E26, 0x1D1D21,
];

/// `DyedItemColor.applyDyes`: the mix of the colour there is and the dyes'.
pub fn apply_dyes(current: Option<i32>, dyes: impl IntoIterator<Item = i32>) -> i32 {
    let (mut total, mut intensity, mut count) = ([0i32; 3], 0, 0);
    for rgb in current.into_iter().chain(dyes) {
        let color = [rgb >> 16 & 255, rgb >> 8 & 255, rgb & 255];
        intensity += color.into_iter().fold(0, i32::max);
        total.iter_mut().zip(color).for_each(|(t, c)| *t += c);
        count += 1;
    }
    let mean = total.map(|t| t / count);
    let average = intensity as f32 / count as f32;
    let result = mean.into_iter().fold(0, i32::max) as f32;
    let [red, green, blue] = mean.map(|c| (c as f32 * average / result) as i32);
    red << 16 | green << 8 | blue
}

/// A stack as `ItemStackTemplate.CODEC` saves it: the contents of a container.
fn save_stack(stack: &LootStack) -> Tag {
    let mut components: Vec<(String, Tag)> = Vec::new();
    let levels = |list: &[(String, i32)]| {
        Tag::compound(
            list.iter()
                .map(|(id, level)| (id.as_str(), Tag::Int(*level))),
        )
    };
    let mut set = |id: &str, tag: Tag| components.push((id.to_owned(), tag));
    if stack.damage > 0 {
        set("minecraft:damage", Tag::Int(stack.damage));
    }
    if !stack.enchantments.is_empty() {
        let id = match stack.item.as_str() {
            "minecraft:enchanted_book" => "minecraft:stored_enchantments",
            _ => "minecraft:enchantments",
        };
        set(id, levels(&stack.enchantments));
    }
    if let Some(potion) = &stack.potion {
        let potion = Tag::String(potion.as_str().into());
        set(
            "minecraft:potion_contents",
            Tag::compound([("potion", potion)]),
        );
    }
    if let Some(level) = stack.ominous_amplifier {
        set("minecraft:ominous_bottle_amplifier", Tag::Int(level));
    }
    if !stack.stew_effects.is_empty() {
        let effects = stack.stew_effects.iter().map(|(id, duration)| {
            Tag::compound([
                ("id", Tag::String(id.as_str().into())),
                ("duration", Tag::Int(*duration)),
            ])
        });
        set(
            "minecraft:suspicious_stew_effects",
            Tag::List(effects.collect()),
        );
    }
    for (id, text) in &stack.names {
        if let Ok(text) = json_to_tag(text) {
            set(id, text);
        }
    }
    for (id, value) in &stack.components {
        match value {
            Some(value) => set(id, value.clone()),
            None => set(&format!("!{id}"), Tag::compound(Vec::<(&str, Tag)>::new())),
        }
    }
    let mut saved = vec![
        ("id", Tag::String(stack.item.as_str().into())),
        ("count", Tag::Int(stack.count)),
    ];
    if !components.is_empty() {
        let components = components
            .iter()
            .map(|(id, tag)| (id.as_str(), tag.clone()));
        saved.push(("components", Tag::compound(components)));
    }
    Tag::compound(saved)
}

/// A saved stack back, its levels and damage where the functions read them.
fn read_stack(tag: &Tag) -> Option<LootStack> {
    let int = |tag: Option<&Tag>, or: i32| crate::datafix::dynamic::as_int(tag, or);
    let Some(Tag::String(id)) = tag.get("id") else {
        return None;
    };
    let mut stack = LootStack::new(&id.to_string_lossy());
    stack.count = int(tag.get("count"), 1);
    for (id, value) in fields(tag.get("components").cloned()) {
        match (id.to_string_lossy().as_str(), &value) {
            ("minecraft:damage", _) => stack.damage = int(Some(&value), 0),
            ("minecraft:enchantments" | "minecraft:stored_enchantments", Tag::Compound(levels)) => {
                for (id, level) in levels {
                    (stack.enchantments).push((id.to_string_lossy(), int(Some(level), 0)));
                }
            }
            (id, _) => stack.components.push((id.to_owned(), Some(value.clone()))),
        }
    }
    Some(stack)
}

/// `ContainerComponentManipulator.setContents`: the component's own form of a
/// list of stacks. An unknown component holds no items.
fn set_contents(ctx: &impl Roll, stack: &mut LootStack, id: &str, contents: Vec<LootStack>) {
    let saved = match id {
        // ItemContainerContents.fromItems: by slot, trailing empties left out.
        "minecraft:container" => (contents.iter().enumerate())
            .filter(|(_, item)| !item.is_empty())
            .map(|(slot, item)| {
                Tag::compound([("slot", Tag::Int(slot as i32)), ("item", save_stack(item))])
            })
            .collect(),
        "minecraft:charged_projectiles" => contents
            .iter()
            .filter(|item| !item.is_empty())
            .map(save_stack)
            .collect(),
        "minecraft:bundle_contents" => bundle(ctx, contents).iter().map(save_stack).collect(),
        _ => return,
    };
    set_component(stack, id, Tag::List(saved));
}

/// `BundleContents.Mutable.tryInsert` of each stack: what still fits goes
/// first, joined to a like stack.
// shortcut: a bundle or a full beehive inside weighs like an unstackable
// item, take their own weight when a table fills bundles with them.
fn bundle(ctx: &impl Roll, contents: Vec<LootStack>) -> Vec<LootStack> {
    let mut items: Vec<LootStack> = Vec::new();
    // The free room as a fraction: `room / whole`.
    let (mut room, mut whole) = (1i64, 1i64);
    for mut item in contents.into_iter().filter(|item| !item.is_empty()) {
        if item.item.ends_with("shulker_box") {
            continue;
        }
        let max = i64::from(ctx.max_stack(&item.item));
        let fits = i64::from(item.count).min(room * max / whole);
        if fits <= 0 {
            continue;
        }
        room = room * max - fits * whole;
        whole *= max;
        let common = gcd(room, whole);
        (room, whole) = (room / common, whole / common);
        item.count = 1;
        let like = (items.iter()).position(|other| {
            let mut other = other.clone();
            other.count = 1;
            max > 1 && other == item
        });
        let before = like.map_or(0, |at| items.remove(at).count);
        item.count = before + fits as i32;
        items.insert(0, item);
    }
    items
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a.max(1) } else { gcd(b, a % b) }
}

/// The components that name blocks, items, entities or damage by `HolderSet`.
const HOLDER_SETS: [&str; 8] = [
    "minecraft:blocks_attacks",
    "minecraft:can_break",
    "minecraft:can_place_on",
    "minecraft:damage_resistant",
    "minecraft:equippable",
    "minecraft:provides_banner_patterns",
    "minecraft:repairable",
    "minecraft:tool",
];

/// The value with each `#tag` in it under its full id, as the codec keeps it.
fn with_full_tags(value: &Value) -> Value {
    match value {
        Value::String(text) => match text.strip_prefix('#') {
            Some(tag) => format!("#{}", parse_or_keep(tag)).into(),
            None => value.clone(),
        },
        Value::Array(list) => list.iter().map(with_full_tags).collect(),
        Value::Object(map) => (map.iter())
            .map(|(key, value)| (key.clone(), with_full_tags(value)))
            .collect(),
        _ => value.clone(),
    }
}

/// The stacks a component holds (`ContainerComponent.itemCopies`).
fn contents(stack: &LootStack, id: &str) -> Option<Vec<LootStack>> {
    let Some(Tag::List(saved)) = component(stack, id) else {
        return None;
    };
    if id != "minecraft:container" {
        return Some(saved.iter().filter_map(read_stack).collect());
    }
    let mut items = Vec::new();
    for entry in saved {
        let slot = crate::datafix::dynamic::as_int(entry.get("slot"), 0).clamp(0, 255) as usize;
        let Some(item) = entry.get("item").and_then(read_stack) else {
            continue;
        };
        if items.len() <= slot {
            items.resize(slot + 1, LootStack::new("minecraft:air"));
        }
        items[slot] = item;
    }
    Some(items)
}

/// `FireworkExplosion`'s fields, with the JSON's over those there are.
fn explosion(mut old: Compound, new: &Value, trail: &str, twinkle: &str) -> Compound {
    let read = |key: &str| json_to_tag(&new[key]).ok().filter(|tag| *tag != Tag::End);
    if let Some(shape) = read("shape") {
        old.insert("shape".into(), shape);
    }
    if !old.contains_key(&"shape".into()) {
        old.insert("shape".into(), Tag::String("small_ball".into()));
    }
    for key in ["colors", "fade_colors"] {
        if let Some(colors) = new[key].as_array() {
            let colors = colors.iter().filter_map(int_value).map(|c| c as i32);
            old.insert(key.into(), Tag::IntArray(colors.collect()));
        }
    }
    for (key, field) in [(trail, "has_trail"), (twinkle, "has_twinkle")] {
        if let Some(value) = new[key].as_bool() {
            old.insert(field.into(), Tag::Byte(i8::from(value)));
        }
    }
    // The codec leaves out what equals its default.
    old.retain(|key, value| {
        *key == "shape".into()
            || !matches!(value, Tag::Byte(0))
                && !matches!(value, Tag::IntArray(list) if list.is_empty())
                && !matches!(value, Tag::List(list) if list.is_empty())
    });
    old
}

/// The tag an `NbtProvider` reads: a block entity's saved data, or a storage's.
// shortcut: an entity's saved data is not captured for a roll, add it to
// `LootEntity` when a table copies it.
fn nbt_source(source: &Value) -> Option<Tag> {
    let target = source.as_str().or_else(|| source["target"].as_str());
    match target {
        Some("block_entity") => current_native_loot_place()?.block_entity.clone(),
        Some(_) => None,
        None => world::storage(source["source"].as_str()?),
    }
}

/// `Registries.SLOT_SOURCE`, as [`NumberContext::definition`] is asked for it.
pub const SLOT_SOURCE: &str = "minecraft:slot_source";
/// The components a function may add to, whose item prototype it starts from.
pub const ADDED_TO: [&str; 9] = [
    "minecraft:attribute_modifiers",
    "minecraft:block_state",
    "minecraft:custom_data",
    "minecraft:dyed_color",
    "minecraft:firework_explosion",
    "minecraft:fireworks",
    "minecraft:container",
    "minecraft:bundle_contents",
    "minecraft:charged_projectiles",
];

/// `SlotSource.provide(context).itemCopies()`: the stacks of the slots, empty
/// ones included.
// shortcut: an entity shows its equipment slots only, add its inventory when a
// table reads one.
pub fn slots(ctx: &mut impl Roll, source: &Value, depth: u32) -> Vec<LootStack> {
    if depth > 64 {
        return Vec::new();
    }
    let inner = |ctx: &mut _| slots(ctx, &source["slot_source"], depth + 1);
    match source {
        Value::Array(terms) => (terms.iter())
            .flat_map(|term| slots(ctx, term, depth + 1))
            .collect(),
        Value::String(id) => (ctx.definition(SLOT_SOURCE, id))
            .map_or_else(Vec::new, |source| slots(ctx, &source, depth + 1)),
        _ => match source["type"].as_str().unwrap_or("") {
            "minecraft:group" => slots(ctx, &source["terms"], depth + 1),
            "minecraft:filtered" => {
                let mut stacks = inner(ctx);
                stacks.retain(|stack| ctx.item_matches(&source["item_filter"], stack));
                stacks
            }
            "minecraft:limit_slots" => {
                let mut stacks = inner(ctx);
                stacks.truncate(int_value(&source["limit"]).unwrap_or(0).max(0) as usize);
                stacks
            }
            "minecraft:contents" => {
                let id = source["component"].as_str().unwrap_or("");
                let stacks = inner(ctx);
                (stacks.iter())
                    .flat_map(|stack| contents(stack, id).unwrap_or_default())
                    .collect()
            }
            "minecraft:slot_range" => {
                let range = source["slots"].as_str().unwrap_or("");
                match source["source"].as_str() {
                    Some("block_entity") => block_slots(range),
                    // A loot table has no CONTAINER parameter.
                    None | Some("container") => Vec::new(),
                    Some(target) => ctx.entity(target).map_or_else(Vec::new, |entity| {
                        let slots = slot_range_equipment(range).iter();
                        slots
                            .filter_map(|slot| entity.item(slot).cloned())
                            .collect()
                    }),
                }
            }
            _ => Vec::new(),
        },
    }
}

/// The stacks in `container.N` or `container.*` of the roll's block entity.
fn block_slots(range: &str) -> Vec<LootStack> {
    let place = current_native_loot_place();
    let block = place.as_deref().and_then(|p| p.block_entity.as_ref());
    let Some(Tag::List(items)) = block.and_then(|block| block.get("Items")) else {
        return Vec::new();
    };
    let slot = |item: &Tag| crate::datafix::dynamic::as_int(item.get("Slot"), 0) & 255;
    let wanted = match range.strip_prefix("container.") {
        Some("*") => None,
        Some(slot) => match slot.parse::<i32>() {
            Ok(slot) => Some(slot),
            Err(_) => return Vec::new(),
        },
        None => return Vec::new(),
    };
    let mut items: Vec<&Tag> = (items.iter())
        .filter(|item| wanted.is_none_or(|wanted| slot(item) == wanted))
        .collect();
    items.sort_by_key(|item| slot(item));
    items.into_iter().filter_map(read_stack).collect()
}

/// `ScoreboardValue.getScoreInfo`: a context entity's score, or a fixed name's.
pub fn score(ctx: &impl Roll, target: &Value, objective: &str) -> Option<i32> {
    let holder = match (target.as_str(), target["name"].as_str()) {
        (None, Some(name)) => name.to_owned(),
        (target_name, _) => {
            ctx.entity(target_name.or_else(|| target["target"].as_str())?)?
                .score_name
        }
    };
    world::score(&holder, objective)
}

/// The value of an environment attribute at the roll's place.
pub fn environment_attribute(attribute: &str) -> Option<Value> {
    let attribute = parse_or_keep(attribute);
    let place = current_native_loot_place()?;
    let mut values = place.attributes.iter();
    values
        .find(|(id, _)| *id == attribute)
        .map(|(_, value)| value.clone())
}

/// Run a function of vanilla's that needs no engine of its own; the stack
/// back as an error when
/// `kind` is not one. The caller has tested its `condition`.
pub fn run(ctx: &mut impl Roll, f: &Value, mut stack: LootStack) -> Result<LootStack, LootStack> {
    match f["type"].as_str().or(f["function"].as_str()).unwrap_or("") {
        "minecraft:sequence" => {
            for function in f["functions"].as_array().into_iter().flatten() {
                stack = ctx.modify(function, stack);
            }
        }
        "minecraft:set_count" => {
            let base = if f["add"].as_bool() == Some(true) {
                stack.get_count()
            } else {
                0
            };
            stack.count = base.wrapping_add(ctx.int(&f["count"]));
        }
        "minecraft:limit_count" => {
            let limit = &f["limit"];
            let mut count = stack.get_count();
            if !limit["min"].is_null() {
                count = count.max(ctx.int(&limit["min"]));
            }
            if !limit["max"].is_null() {
                count = count.min(ctx.int(&limit["max"]));
            }
            stack.count = count;
        }
        "minecraft:set_enchantments" => {
            if let Some(map) = f["enchantments"].as_object() {
                let add = f["add"].as_bool() == Some(true);
                set_enchantments(&mut stack, map, add, |value| ctx.int(value));
            }
        }
        "minecraft:set_potion" => stack.potion = f["id"].as_str().map(str::to_owned),
        "minecraft:set_stew_effect" => {
            let effects = f["effects"].as_array().cloned().unwrap_or_default();
            if stack.item == "minecraft:suspicious_stew" && !effects.is_empty() {
                let pick = ctx.next_int(effects.len() as i32) as usize;
                let effect = effects[pick]["type"].as_str().unwrap_or("");
                let mut duration = ctx.int(&effects[pick]["duration"]);
                // Seconds, unless the effect is instantaneous.
                if !is_instantaneous(effect) {
                    duration *= 20;
                }
                // SuspiciousStewEffects.withEffectAdded
                stack.stew_effects.push((effect.to_owned(), duration));
            }
        }
        "minecraft:set_ominous_bottle_amplifier" => {
            stack.ominous_amplifier = Some(ctx.int(&f["amplifier"]).clamp(0, 4));
        }
        // SetInstrumentFunction: `options.getRandomElement(random)` becomes the item's
        // `instrument` component (a goat horn's tune).
        "minecraft:set_instrument" => {
            let options = ctx.holder_set("instrument", &f["options"]);
            if !options.is_empty() {
                let pick = ctx.next_int(options.len() as i32) as usize;
                stack.components.push((
                    "minecraft:instrument".to_owned(),
                    Some(Tag::String(options[pick].as_str().into())),
                ));
            }
        }
        // ToggleTooltips: each named component keeps or loses its tooltip
        // line; the `minecraft:tooltip_display` component carries the
        // hidden ids (and a `hide_tooltip` an earlier function set). The
        // item layer reads the component for its tooltip
        // (`item_tooltip::TooltipDisplay`), so the ids are kept as given.
        "minecraft:toggle_tooltips" => {
            let id = "minecraft:tooltip_display";
            let mut display = stack
                .components
                .iter()
                .rev()
                .find(|(k, _)| k == id)
                .and_then(|(_, v)| match v {
                    Some(Tag::Compound(map)) => Some(map.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let mut hidden = match display.remove(&"hidden_components".into()) {
                Some(Tag::List(values)) => values,
                _ => Vec::new(),
            };
            for (component, shown) in f["toggles"].as_object().into_iter().flatten() {
                hidden.retain(
                    |h| !matches!(h, Tag::String(value) if value == &component.as_str().into()),
                );
                if shown.as_bool() == Some(false) {
                    hidden.push(Tag::String(component.as_str().into()));
                }
            }
            if !hidden.is_empty() {
                display.insert("hidden_components".into(), Tag::List(hidden));
            }
            stack.components.retain(|(k, _)| k != id);
            if !display.is_empty() {
                stack
                    .components
                    .push((id.to_owned(), Some(Tag::Compound(display))));
            }
        }
        "minecraft:set_item" => {
            if let Some(item) = f["item"].as_str() {
                stack.item = item.to_owned();
            }
        }
        "minecraft:filtered" => {
            let pass = ctx.item_matches(&f["item_filter"], &stack);
            let branch = if pass { &f["on_pass"] } else { &f["on_fail"] };
            stack = ctx.modify(branch, stack);
        }
        "minecraft:discard" => stack.count = 0,
        // ExplorationMapFunction: a search that finds nothing leaves the stack.
        "minecraft:exploration_map" if !stack.is_empty() => {
            if let Some((maker, from)) = world::map_maker()
                && let Some((id, decorations)) = maker(&ExplorationMap::from_json(f), from)
            {
                stack.map = true;
                set_component(&mut stack, "minecraft:map_id", Tag::Int(id));
                set_component(&mut stack, "minecraft:map_decorations", decorations);
            }
        }
        // SetCustomDataFunction: the function's compound merges into the
        // `minecraft:custom_data` component the stack already has, a
        // nested compound key by key and any other value replaced. The
        // item layer keeps the component in `other`, where the spawn egg,
        // bucket and block entity code read it.
        "minecraft:set_custom_data" => {
            let id = "minecraft:custom_data";
            // `TagParser.LENIENT_CODEC`: the tag, and the component, may
            // be a compound or its SNBT text ("tag": "{a:1b}").
            let Some(Tag::Compound(tag)) = nbt_predicate_tag(&f["tag"]) else {
                return Ok(stack);
            };
            let old = stack.components.iter().find(|(k, _)| k == id);
            let mut data = match old.and_then(|(_, value)| value.clone()) {
                Some(Tag::Compound(data)) => data,
                _ => Default::default(),
            };
            horizon_core::nbt::merge_compound(&mut data, &tag);
            stack.components.retain(|(k, _)| k != id);
            stack
                .components
                .push((id.to_owned(), Some(Tag::Compound(data))));
        }
        "minecraft:furnace_smelt" => {
            if !stack.is_empty()
                && let Some((result, count)) = ctx.smelted(&stack.item)
            {
                let input = if f["use_input_count"].as_bool().unwrap_or(true) {
                    stack.count
                } else {
                    1
                };
                let mut smelted = LootStack::new(&result);
                smelted.count = (input.wrapping_mul(count)).min(ctx.max_stack(&result));
                stack = smelted;
            }
        }
        // SetLoreFunction: the lines, each a text component, go through
        // the function's `ListOperation` over the `minecraft:lore`
        // component the stack already has. The item layer reads that
        // component back for the tooltip (`item_tooltip::lore_texts`), so
        // the lines are kept as written; the `resolutionContext` selectors
        // are not modelled.
        "minecraft:set_lore" => {
            let id = "minecraft:lore";
            let old = stack
                .components
                .iter()
                .find(|(k, _)| k == id)
                .and_then(|(_, v)| match v {
                    Some(Tag::List(values)) => Some(values.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let mut spec = f.clone();
            spec["values"] = f["lore"].clone();
            let lines = list_operation(&spec, old, |v| {
                horizon_core::json_nbt::json_to_tag(v).unwrap_or(Tag::String("".into()))
            });
            stack.components.retain(|(k, _)| k != id);
            stack
                .components
                .push((id.to_owned(), Some(Tag::List(lines))));
        }
        // SetNameFunction: the component the target names (custom_name by
        // default). The entity-resolved selectors and scores are not
        // modelled; no table uses `entity`.
        "minecraft:set_name" if !f["name"].is_null() => {
            let target = f["target"].as_str().unwrap_or("custom_name");
            let id = format!("minecraft:{target}");
            stack.names.retain(|(k, _)| *k != id);
            stack.names.push((id, f["name"].clone()));
        }
        // SetCustomModelDataFunction: the model data's four lists, each
        // by a `ListOperation` over the component the stack already has.
        // Floats and colours come from number providers (drawn with the
        // loot random), flags and strings as they are written.
        "minecraft:set_custom_model_data" => {
            let id = "minecraft:custom_model_data";
            let content = stack.components.iter().rev().find(|(k, _)| k == id);
            let mut content = content
                .and_then(|(_, v)| match v {
                    Some(Tag::Compound(map)) => Some(map.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let old = |key: &str| -> Vec<Tag> {
                match content.get(&key.into()) {
                    Some(Tag::List(values)) => values
                        .iter()
                        .map(|value| {
                            let number = match value {
                                Tag::Byte(v) => Some(f64::from(*v)),
                                Tag::Short(v) => Some(f64::from(*v)),
                                Tag::Int(v) => Some(f64::from(*v)),
                                Tag::Long(v) => Some(*v as f64),
                                Tag::Float(v) => Some(f64::from(f32::from_bits(*v))),
                                Tag::Double(v) => Some(f64::from_bits(*v)),
                                _ => None,
                            };
                            match (key, number) {
                                ("floats", Some(v)) => Tag::Float((v as f32).to_bits()),
                                ("colors", Some(v)) => Tag::Int(v as i32),
                                _ => value.clone(),
                            }
                        })
                        .collect(),
                    _ => Vec::new(),
                }
            };
            let mut replaced: Vec<(&str, Vec<Tag>)> = Vec::new();
            if f["floats"].is_object() {
                let list = list_operation(&f["floats"], old("floats"), |v| {
                    Tag::Float(ctx.float(v).to_bits())
                });
                replaced.push(("floats", list));
            }
            if f["flags"].is_object() {
                let list = list_operation(&f["flags"], old("flags"), |v| {
                    Tag::Byte(i8::from(v.as_bool().unwrap_or(false)))
                });
                replaced.push(("flags", list));
            }
            if f["strings"].is_object() {
                let list = list_operation(&f["strings"], old("strings"), |v| {
                    Tag::String(v.as_str().unwrap_or_default().into())
                });
                replaced.push(("strings", list));
            }
            if f["colors"].is_object() {
                let list = list_operation(&f["colors"], old("colors"), |v| Tag::Int(ctx.int(v)));
                replaced.push(("colors", list));
            }
            for (key, list) in replaced {
                content.insert(key.into(), Tag::List(list));
            }
            stack.components.retain(|(k, _)| k != id);
            stack
                .components
                .push((id.to_owned(), Some(Tag::Compound(content))));
        }
        // SetBannerPatternFunction: the layers a banner or shield gets,
        // replacing the component's own list or added to its end
        // (`BannerPatternLayers.Builder.addAll` twice). A layer is a
        // pattern id and a dye name, so the list is kept as it came.
        "minecraft:set_banner_pattern" => {
            let id = "minecraft:banner_patterns";
            let Ok(Tag::List(layers)) = horizon_core::json_nbt::json_to_tag(&f["patterns"]) else {
                return Ok(stack);
            };
            let layers = if f["append"].as_bool() == Some(true) {
                stack
                    .components
                    .iter()
                    .rev()
                    .find(|(k, _)| k == id)
                    .and_then(|(_, v)| match v {
                        Some(Tag::List(values)) => Some(values.clone()),
                        _ => None,
                    })
                    .unwrap_or_default()
                    .into_iter()
                    .chain(layers)
                    .collect()
            } else {
                layers
            };
            stack.components.retain(|(k, _)| k != id);
            stack
                .components
                .push((id.to_owned(), Some(Tag::List(layers))));
        }
        // SetBookCoverFunction: the written book's title, author and
        // generation, kept over the component the stack already carries (an
        // earlier function's) with its pages and resolved flag. The title is
        // a `Filterable` (raw text, filtered when a server filtered it), so
        // it is kept as it came; a non-book item takes the component too, as
        // any component may sit on any stack.
        "minecraft:set_book_cover" => {
            let id = "minecraft:written_book_content";
            let mut content = stack
                .components
                .iter()
                .rev()
                .find(|(k, _)| k == id)
                .and_then(|(_, v)| match v {
                    Some(Tag::Compound(map)) => Some(map.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            {
                let map = &mut content;
                for field in ["title", "author"] {
                    if let Some(value) = f.get(field)
                        && let Ok(tag) = horizon_core::json_nbt::json_to_tag(value)
                    {
                        map.insert(field.into(), tag);
                    }
                }
                // `WrittenBookContent`'s generation is 0 to 3; the codec
                // refuses the rest, so a table that asks for more is clamped
                // as the item's own parse does.
                if let Some(generation) = f["generation"].as_i64() {
                    map.insert("generation".into(), Tag::Int(generation.clamp(0, 3) as i32));
                }
            }
            stack.components.retain(|(k, _)| k != id);
            stack
                .components
                .push((id.to_owned(), Some(Tag::Compound(content))));
        }
        // SetWrittenBookPagesFunction: the pages go through the function's
        // `ListOperation` over the written book content the stack already
        // has, keeping its title, author and generation. The item layer
        // reads the content into the book's fields
        // (`item_data::written_book_from_tag`).
        "minecraft:set_written_book_pages" => {
            let id = "minecraft:written_book_content";
            let mut content = stack
                .components
                .iter()
                .rev()
                .find(|(k, _)| k == id)
                .and_then(|(_, v)| match v {
                    Some(Tag::Compound(map)) => Some(map.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let old = match content.remove(&"pages".into()) {
                Some(Tag::List(values)) => values,
                _ => Vec::new(),
            };
            let mut spec = f.clone();
            spec["values"] = f["pages"].clone();
            let pages = list_operation(&spec, old, |v| {
                horizon_core::json_nbt::json_to_tag(v).unwrap_or(Tag::String("".into()))
            });
            content.insert("pages".into(), Tag::List(pages));
            stack.components.retain(|(k, _)| k != id);
            stack
                .components
                .push((id.to_owned(), Some(Tag::Compound(content))));
        }
        // SetWritableBookPagesFunction: the pages go through the
        // function's `ListOperation` over the writable book content the
        // stack already has (`WritableBookContent.EMPTY` when it has
        // none), keeping the stack's other components. The item layer
        // reads the content into the book's editable pages
        // (`item_data::decode_components` -> `writable_pages`).
        "minecraft:set_writable_book_pages" => {
            let id = "minecraft:writable_book_content";
            let mut content = stack
                .components
                .iter()
                .rev()
                .find(|(k, _)| k == id)
                .and_then(|(_, v)| match v {
                    Some(Tag::Compound(map)) => Some(map.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let old = match content.remove(&"pages".into()) {
                Some(Tag::List(values)) => values,
                _ => Vec::new(),
            };
            let mut spec = f.clone();
            spec["values"] = f["pages"].clone();
            // `WritableBookContent.MAX_PAGES`: the page codec limits the
            // replacement list, and append or insert past 100 is ignored.
            let pages = list_operation_capped(&spec, old, 100, |v| {
                horizon_core::json_nbt::json_to_tag(v).unwrap_or(Tag::String("".into()))
            });
            content.insert("pages".into(), Tag::List(pages));
            stack.components.retain(|(k, _)| k != id);
            stack
                .components
                .push((id.to_owned(), Some(Tag::Compound(content))));
        }
        // SetComponentsFunction: the patch's components, applied when the
        // stack becomes an item (trim on worn armour, see `mobs::finalize`).
        // `!id` takes a component away.
        "minecraft:set_components" => {
            for (id, value) in f["components"].as_object().into_iter().flatten() {
                let id = match id.strip_prefix('!') {
                    Some(id) => format!("!{}", parse_or_keep(id)),
                    None => parse_or_keep(id),
                };
                let tag = if value.is_null() {
                    None
                } else {
                    // CustomData uses TagParser's lenient codec: an SNBT
                    // string is a compound, not a literal string tag.
                    let decoded = if id == "minecraft:custom_data" && value.is_string() {
                        nbt_predicate_tag(value)
                    } else if HOLDER_SETS.contains(&id.as_str()) {
                        json_to_tag(&with_full_tags(value)).ok()
                    } else {
                        json_to_tag(value).ok()
                    };
                    let Some(tag) = decoded else {
                        continue;
                    };
                    Some(tag)
                };
                stack.components.push((id, tag));
            }
        }
        // SetRandomPotionFunction: one of the options, else of the registry.
        // shortcut: without options a mod's own potions are not drawn, add
        // them when a table should give those.
        "minecraft:set_random_potion" => {
            let options = match f.get("options") {
                Some(options) => ctx.holder_set("potion", options),
                None => POTIONS.map(|id| format!("minecraft:{id}")).to_vec(),
            };
            if !options.is_empty() {
                let pick = ctx.next_int(options.len() as i32) as usize;
                stack.potion = Some(options[pick].clone());
            }
        }
        // SetRandomDyesFunction: `DyedItemColor.applyDyes`, which gives one item.
        "minecraft:set_random_dyes" => {
            let id = "minecraft:dyed_color";
            let rolls = ctx.int(&f["number_of_dyes"]);
            if rolls > 0 {
                let dyes: Vec<i32> = (0..rolls)
                    .map(|_| DYE_COLORS[ctx.next_int(16) as usize])
                    .collect();
                let current = component_or_prototype(ctx, &stack, id)
                    .map(|c| crate::datafix::dynamic::as_int(Some(&c), 0));
                set_component(&mut stack, id, Tag::Int(apply_dyes(current, dyes)));
                stack.count = 1;
            }
        }
        // SetAttributesFunction: one draw for each modifier's slot, then its
        // amount. The new modifier takes the place of one with its attribute
        // and id.
        "minecraft:set_attributes" => {
            let id = "minecraft:attribute_modifiers";
            let mut modifiers = match f["replace"].as_bool().unwrap_or(true) {
                false => component_or_prototype(ctx, &stack, id),
                true => None,
            };
            let modifiers = match &mut modifiers {
                Some(Tag::List(list)) => std::mem::take(list),
                _ => Vec::new(),
            };
            let mut modifiers: Vec<Tag> = modifiers;
            for modifier in f["modifiers"].as_array().into_iter().flatten() {
                let slots = match &modifier["slot"] {
                    Value::Array(slots) => slots.as_slice(),
                    slot => std::slice::from_ref(slot),
                };
                let slot = ctx.next_int(slots.len() as i32) as usize;
                let slot = slots.get(slot).and_then(Value::as_str).unwrap_or("any");
                let amount = ctx.float(&modifier["amount"]);
                let text = |key: &str| parse_or_keep(modifier[key].as_str().unwrap_or(""));
                let (attribute, name) = (text("attribute"), text("id"));
                let same = |tag: &Tag, key: &str, text: &str| {
                    matches!(tag.get(key), Some(Tag::String(s))
                        if parse_or_keep(&s.to_string_lossy()) == text)
                };
                modifiers.retain(|m| !(same(m, "type", &attribute) && same(m, "id", &name)));
                let operation = modifier["operation"].as_str().unwrap_or("add_value");
                let mut entry = vec![
                    ("type", Tag::String(attribute.as_str().into())),
                    ("id", Tag::String(name.as_str().into())),
                    ("amount", Tag::Double(f64::from(amount).to_bits())),
                    ("operation", Tag::String(operation.into())),
                ];
                if slot != "any" {
                    entry.push(("slot", Tag::String(slot.into())));
                }
                modifiers.push(Tag::compound(entry));
            }
            set_component(&mut stack, id, Tag::List(modifiers));
        }
        "minecraft:set_firework_explosion" => {
            let id = "minecraft:firework_explosion";
            let old = fields(component_or_prototype(ctx, &stack, id));
            let new = explosion(old, f, "trail", "twinkle");
            set_component(&mut stack, id, Tag::Compound(new));
        }
        "minecraft:set_fireworks" => {
            let id = "minecraft:fireworks";
            let mut content = fields(component_or_prototype(ctx, &stack, id));
            if f["explosions"].is_object() {
                let old = match content.remove(&"explosions".into()) {
                    Some(Tag::List(list)) => list,
                    _ => Vec::new(),
                };
                let list = list_operation(&f["explosions"], old, |value| {
                    let new = explosion(Compound::default(), value, "has_trail", "has_twinkle");
                    Tag::Compound(new)
                });
                if !list.is_empty() {
                    content.insert("explosions".into(), Tag::List(list));
                }
            }
            if let Some(flight) = int_value(&f["flight_duration"]) {
                content.insert("flight_duration".into(), Tag::Byte(flight as i8));
            }
            set_component(&mut stack, id, Tag::Compound(content));
        }
        // SetContainerLootTable.
        "minecraft:set_loot_table" => {
            if !stack.is_empty()
                && let Some(table) = f["loot_table_id"].as_str()
            {
                let table = parse_or_keep(table);
                let mut loot = vec![("loot_table", Tag::String(table.as_str().into()))];
                if let Some(seed) = f["seed"].as_i64().filter(|seed| *seed != 0) {
                    loot.push(("seed", Tag::Long(seed)));
                }
                set_component(&mut stack, "minecraft:container_loot", Tag::compound(loot));
            }
        }
        // SetContainerContents: every entry that can run gives its stacks, no
        // weight is drawn.
        "minecraft:set_contents" => {
            if !stack.is_empty() {
                let mut contents = Vec::new();
                for entry in f["entries"].as_array().into_iter().flatten() {
                    for item in ctx.entry_stacks(entry) {
                        split_by(ctx.max_stack(&item.item), item, &mut contents);
                    }
                }
                let id = f["component"].as_str().unwrap_or("");
                set_contents(ctx, &mut stack, id, contents);
            }
        }
        // ModifyContainerContents: each stack there is, cut to its stack size.
        "minecraft:modify_contents" => {
            let id = f["component"].as_str().unwrap_or("");
            if !stack.is_empty()
                && let Some(items) = contents(&stack, id)
            {
                let mut changed = Vec::with_capacity(items.len());
                for item in items {
                    if item.is_empty() {
                        changed.push(item);
                        continue;
                    }
                    let mut item = ctx.modify(&f["modifier"], item);
                    item.count = item.count.min(ctx.max_stack(&item.item));
                    changed.push(item);
                }
                set_contents(ctx, &mut stack, id, changed);
            }
        }
        // ApplyBonusCount: nothing without a tool.
        "minecraft:apply_bonus" => {
            if ctx.tool().is_some() {
                let level = ctx.tool_level(f["enchantment"].as_str().unwrap_or(""));
                stack.count = bonus_count(ctx, f, stack.get_count(), level);
            }
        }
        // ApplyExplosionDecay: each item survives with 1 / radius.
        "minecraft:explosion_decay" => {
            if let Some(radius) = ctx.explosion_radius() {
                let chance = 1. / radius;
                stack.count = (0..stack.get_count())
                    .filter(|_| ctx.next_float() <= chance)
                    .count() as i32;
            }
        }
        // CopyBlockState: the listed properties of `block`.
        "minecraft:copy_state" => {
            let id = "minecraft:block_state";
            let mut copied = fields(component_or_prototype(ctx, &stack, id));
            if let Some(properties) = ctx.block() {
                let names = f["properties"].as_array().into_iter().flatten();
                for name in names.filter_map(Value::as_str) {
                    if let Some(value) = properties.get(name) {
                        copied.insert(name.into(), Tag::String(value.as_str().into()));
                    }
                }
                if !copied.is_empty() {
                    set_component(&mut stack, id, Tag::Compound(copied));
                }
            }
        }
        // CopyNameFunction: an entity's or a block entity's custom name; one
        // without a name takes the stack's away.
        "minecraft:copy_name" => {
            let source = f["source"].as_str().unwrap_or("");
            let id = "minecraft:custom_name";
            let name = match source {
                "block_entity" => {
                    let place = current_native_loot_place();
                    let block = place.as_deref().and_then(|p| p.block_entity.as_ref());
                    block.map(|tag| tag.get("CustomName").cloned())
                }
                target => (ctx.entity(target)).map(|e| {
                    e.custom_name
                        .as_ref()
                        .and_then(|name| json_to_tag(name).ok())
                }),
            };
            if let Some(name) = name {
                stack.names.retain(|(k, _)| k != id);
                (stack.components).retain(|(k, _)| k != id);
                if let Some(name) = name {
                    stack.components.push((id.to_owned(), Some(name)));
                }
            }
        }
        // CopyComponentsFunction: all components of the source, or the
        // `include`d, without the `exclude`d.
        "minecraft:copy_components" => {
            let listed = |key: &str, id: &str| {
                (f[key].as_array()).map(|list| list.iter().any(|v| v.as_str() == Some(id)))
            };
            let source = match f["source"].as_str().unwrap_or("") {
                "block_entity" => current_native_loot_place()
                    .and_then(|place| place.block_entity_components.clone()),
                "tool" => ctx
                    .tool()
                    .and_then(|tool| save_stack(&tool).get("components").cloned()),
                target => ctx.entity(target).and_then(|entity| {
                    let name = json_to_tag(entity.custom_name.as_ref()?).ok()?;
                    Some(Tag::compound([("minecraft:custom_name", name)]))
                }),
            };
            for (id, value) in fields(source) {
                let id = id.to_string_lossy();
                if !id.starts_with('!')
                    && listed("include", &id).unwrap_or(true)
                    && !listed("exclude", &id).unwrap_or(false)
                {
                    set_component(&mut stack, &id, value);
                }
            }
        }
        "minecraft:copy_custom_data" => {
            let id = "minecraft:custom_data";
            if let Some(source) = nbt_source(&f["source"]) {
                let mut data = Tag::Compound(fields(component_or_prototype(ctx, &stack, id)));
                if ctx.copy_custom_data(&f["ops"], &source, &mut data) {
                    // CustomData.set: empty data is no component.
                    match data {
                        Tag::Compound(map) if map.is_empty() => {
                            stack.components.retain(|(k, _)| k != id);
                        }
                        data => set_component(&mut stack, id, data),
                    }
                }
            }
        }
        "minecraft:fill_player_head" => {
            if stack.item == "minecraft:player_head"
                && let Some(profile) = ctx
                    .entity(f["entity"].as_str().unwrap_or(""))
                    .and_then(|entity| entity.profile)
            {
                set_component(&mut stack, "minecraft:profile", profile);
            }
        }
        _ => return Err(stack),
    }
    Ok(stack)
}

/// `ApplyBonusCount.Formula.calculateNewCount`.
pub fn bonus_count(ctx: &mut impl NumberContext, f: &Value, count: i32, level: i32) -> i32 {
    let params = &f["parameters"];
    match f["formula"].as_str().unwrap_or("") {
        "minecraft:ore_drops" if level > 0 => {
            let bonus = (ctx.next_int(level.saturating_add(2)) - 1).max(0);
            count.saturating_mul(bonus + 1)
        }
        "minecraft:uniform_bonus_count" => {
            let multiplier = int_value(&params["bonusMultiplier"]).unwrap_or(1) as i32;
            let bound = multiplier.saturating_mul(level).saturating_add(1).max(1);
            count.saturating_add(ctx.next_int(bound))
        }
        "minecraft:binomial_with_bonus_count" => {
            let extra = int_value(&params["extra"]).unwrap_or(0) as i32;
            let chance = params["probability"].as_f64().unwrap_or(0.) as f32;
            let more = (0..level.saturating_add(extra))
                .filter(|_| ctx.next_float() < chance)
                .count();
            count.saturating_add(more as i32)
        }
        _ => count,
    }
}

/// Test a condition of vanilla's that needs no engine of its own; none when
/// `kind` is not one.
pub fn condition(ctx: &mut impl Roll, kind: &str, c: &Value) -> Option<bool> {
    Some(match kind {
        "minecraft:inverted" => !ctx.holds(&c["term"]),
        "minecraft:all_of" | "minecraft:any_of" => {
            let mut terms = c["terms"].as_array().into_iter().flatten();
            match kind {
                "minecraft:all_of" => terms.all(|t| ctx.holds(t)),
                _ => terms.any(|t| ctx.holds(t)),
            }
        }
        "minecraft:random_chance" => {
            let chance = ctx.float(&c["chance"]);
            ctx.next_float() < chance
        }
        "minecraft:survives_explosion" => match ctx.explosion_radius() {
            Some(radius) => ctx.next_float() <= 1. / radius,
            None => true,
        },
        "minecraft:match_tool" => ctx.tool().is_some_and(|tool| {
            c["predicate"].is_null() || ctx.item_matches(&c["predicate"], &tool)
        }),
        "minecraft:match_block" | "minecraft:block_state_property" => {
            ctx.block().is_some() && ctx.match_block(c)
        }
        // BonusLevelTableCondition: chances[min(level, len - 1)].
        "minecraft:table_bonus" => {
            let level = ctx.tool_level(c["enchantment"].as_str().unwrap_or("")) as usize;
            let chances = c["chances"].as_array().map_or(&[][..], Vec::as_slice);
            let chance = chances.get(level.min(chances.len().saturating_sub(1)));
            let chance = chance.and_then(Value::as_f64).unwrap_or(0.) as f32;
            ctx.next_float() < chance
        }
        "minecraft:weather_check" => {
            let place = current_native_loot_place();
            let level = place.as_deref().and_then(|place| place.level.as_ref());
            let (raining, thundering) = level.map_or((false, false), |l| (l.raining, l.thundering));
            let is = |key: &str, now: bool| c[key].as_bool().is_none_or(|want| want == now);
            is("raining", raining) && is("thundering", thundering)
        }
        "minecraft:time_check" => {
            let time = world::clock(c["clock"].as_str().unwrap_or(""));
            let time = match c["period"].as_i64() {
                Some(period) if period != 0 => time % period,
                _ => time,
            };
            numbers::int_range(ctx, &c["value"], time as i32)
        }
        "minecraft:int_value_check" => {
            // An absent range reads no value.
            let range = &c["test"];
            if range.as_object().is_some_and(serde_json::Map::is_empty) {
                return Some(true);
            }
            let value = ctx.int(&c["value"]);
            numbers::int_range(ctx, range, value)
        }
        "minecraft:float_value_check" => {
            let range = &c["test"];
            if range.as_object().is_some_and(serde_json::Map::is_empty) {
                return Some(true);
            }
            let value = ctx.float(&c["value"]);
            numbers::float_range(ctx, range, value)
        }
        "minecraft:entity_scores" => {
            let Some(entity) = ctx.entity(c["entity"].as_str().unwrap_or("")) else {
                return Some(false);
            };
            (c["scores"].as_object().into_iter().flatten()).all(|(objective, range)| {
                world::score(&entity.score_name, objective)
                    .is_some_and(|score| numbers::int_range(ctx, range, score))
            })
        }
        // No loot table has an ENCHANTMENT_ACTIVE parameter.
        "minecraft:enchantment_active_check" => false,
        "minecraft:environment_attribute_check" => ctx
            .environment_attribute(c["attribute"].as_str().unwrap_or(""))
            .is_some_and(|value| match (value.as_f64(), c["value"].as_f64()) {
                (Some(value), Some(wanted)) => value as f32 == wanted as f32,
                _ => value == c["value"],
            }),
        _ => return None,
    })
}

/// `Potions` in registration order.
pub const POTIONS: [&str; 46] = [
    "water",
    "mundane",
    "thick",
    "awkward",
    "night_vision",
    "long_night_vision",
    "invisibility",
    "long_invisibility",
    "leaping",
    "long_leaping",
    "strong_leaping",
    "fire_resistance",
    "long_fire_resistance",
    "swiftness",
    "long_swiftness",
    "strong_swiftness",
    "slowness",
    "long_slowness",
    "strong_slowness",
    "turtle_master",
    "long_turtle_master",
    "strong_turtle_master",
    "water_breathing",
    "long_water_breathing",
    "healing",
    "strong_healing",
    "harming",
    "strong_harming",
    "poison",
    "long_poison",
    "strong_poison",
    "regeneration",
    "long_regeneration",
    "strong_regeneration",
    "strength",
    "long_strength",
    "strong_strength",
    "weakness",
    "long_weakness",
    "luck",
    "slow_falling",
    "long_slow_falling",
    "wind_charged",
    "weaving",
    "oozing",
    "infested",
];

/// `SetEnchantmentsFunction.run`: set each enchantment in `map` to its level
/// (or add it) and keep the others (a book transmutes to an enchanted book
/// first).
fn set_enchantments(
    stack: &mut LootStack,
    map: &serde_json::Map<String, Value>,
    add: bool,
    mut level: impl FnMut(&Value) -> i32,
) {
    if stack.item == "minecraft:book" {
        stack.item = "minecraft:enchanted_book".into();
    }
    for (name, value) in map {
        let base = if add { item_level(stack, name) } else { 0 };
        enchant(stack, name, base.saturating_add(level(value)).clamp(0, 255));
    }
}

#[cfg(test)]
#[path = "functions_tests.rs"]
mod tests;
