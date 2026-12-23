//! What the loot functions, conditions, number providers and pools both loot
//! engines share (`horizon_world::loot::functions`) read of this engine's roll.
use super::*;
use horizon_core::nbt::Tag;
use horizon_world::loot::functions::Roll;
use horizon_world::loot::numbers::NumberContext;
use horizon_world::loot::{LootEntity, LootStack, functions, pool, weight_draw, world};

/// A roll with its random.
pub(super) struct Shared<'x, 'a, R> {
    pub(super) ctx: &'x LootContext<'a, R>,
    pub(super) random: &'x mut R,
}

/// The stack with every saved component, those of [`LootStack`]'s own fields
/// left out.
fn whole(stack: &ItemStack) -> LootStack {
    let mut loot = loot_of(stack);
    let Some(Tag::Compound(saved)) = crate::item_data::encode_components(stack) else {
        return loot;
    };
    for (id, value) in saved {
        let id = id.to_string_lossy();
        let in_field = match id.as_str() {
            "minecraft:damage"
            | "minecraft:enchantments"
            | "minecraft:stored_enchantments"
            | "minecraft:ominous_bottle_amplifier"
            | "minecraft:suspicious_stew_effects" => true,
            "minecraft:potion_contents" => {
                matches!(&value, Tag::Compound(contents) if contents.len() == 1)
                    && loot.potion.is_some()
            }
            _ => loot.components.iter().any(|(known, _)| *known == id),
        };
        if !in_field {
            loot.components.push((id, Some(value)));
        }
    }
    loot
}

impl<'a, R: RandomSource> LootContext<'a, R> {
    pub(super) fn shared<'x>(&'x self, random: &'x mut R) -> Shared<'x, 'a, R> {
        Shared { ctx: self, random }
    }
    /// A function both engines share, on this engine's stack; an unknown one
    /// does nothing.
    pub(super) fn shared_function(&self, f: &Value, stack: &mut ItemStack, random: &mut R) {
        let kind = f["type"].as_str().or(f["function"].as_str()).unwrap_or("");
        // These look at the count only.
        let before = match kind {
            "minecraft:set_count"
            | "minecraft:limit_count"
            | "minecraft:apply_bonus"
            | "minecraft:explosion_decay" => LootStack {
                count: stack.count as i32,
                ..LootStack::new(&stack.item)
            },
            _ => whole(stack),
        };
        if let Ok(after) = functions::run(&mut self.shared(random), f, before.clone()) {
            apply_loot(&before, &after, stack);
        }
    }
}

impl<R: RandomSource> NumberContext for Shared<'_, '_, R> {
    fn next_float(&mut self) -> f32 {
        self.random.next_float()
    }
    fn next_int(&mut self, bound: i32) -> i32 {
        self.random.next_int_bound(bound).unwrap_or(0)
    }
    fn definition(&self, registry: &str, id: &str) -> Option<Value> {
        self.ctx.items.loot_data.definition(registry, id).cloned()
    }
    fn holds(&mut self, condition: &Value) -> bool {
        self.ctx.condition(condition, self.random)
    }
    fn score(&mut self, target: &Value, objective: &str) -> Option<i32> {
        functions::score(self, target, objective)
    }
    fn stored(&mut self, storage: &str, path: &str) -> Option<(i32, f32)> {
        world::stored(storage, path)
    }
    fn environment_attribute(&mut self, attribute: &str) -> Option<Value> {
        functions::environment_attribute(attribute)
    }
}

impl<'t, 'a: 't, R: RandomSource> pool::Tables<'t> for Shared<'_, 'a, R> {
    fn tables(&self, value: &'t Value) -> Vec<&'t Value> {
        let items = self.ctx.items;
        items.loot_data.nested_tables(&items.loot, value)
    }
}

impl<R: RandomSource> Roll for Shared<'_, '_, R> {
    fn holder_set(&self, registry: &str, set: &Value) -> Vec<String> {
        let mut ids = self.ctx.items.holder_set(registry, set);
        // TagEntry.build: an entry whose item does not exist adds nothing.
        if registry == "item" && !self.ctx.items.items.is_empty() {
            ids.retain(|id| self.ctx.items.items.contains_key(id.as_str()));
        }
        ids
    }
    fn runs(&mut self, of: &Value) -> bool {
        self.ctx.conditions(of, self.random)
    }
    fn next_weight(&mut self, total: i64) -> i64 {
        weight_draw(self.random, total)
    }
    fn item_matches(&self, predicate: &Value, stack: &LootStack) -> bool {
        let holder_set = |registry: &str, set: &Value| self.ctx.items.holder_set(registry, set);
        horizon_world::loot::item_matches(predicate, stack, holder_set)
    }
    fn prototype(&self, item: &str, component: &str) -> Option<Tag> {
        let defaults = self.ctx.items.component_defaults.get(item)?;
        defaults.get(&component.into()).cloned()
    }
    fn max_stack(&self, item: &str) -> i32 {
        let info = self.ctx.items.get(item);
        info.map_or(64, |info| info.max_stack.max(1) as i32)
    }
    fn smelted(&self, item: &str) -> Option<(String, i32)> {
        self.ctx.items.loot_data.smelted(item)
    }
    fn modify(&mut self, modifier: &Value, stack: LootStack) -> LootStack {
        let mut item = stack_of(&stack);
        self.ctx.modifiers(modifier, &mut item, self.random);
        whole(&item)
    }
    fn entry_stacks(&mut self, entry: &Value) -> Vec<LootStack> {
        let (mut choices, mut stacks) = (Vec::new(), Vec::new());
        pool::expand(self, entry, &mut choices);
        for choice in &choices {
            let mut out = |_: &mut R, stack: ItemStack| stacks.push(whole(&stack));
            self.ctx.create(choice, self.random, &mut out);
        }
        stacks
    }
    /// A block's roll always has a tool: with an empty hand, the empty stack.
    fn tool(&self) -> Option<LootStack> {
        let Some(held) = self.ctx.held else {
            let empty = LootStack {
                count: 0,
                ..LootStack::new("minecraft:air")
            };
            return (!self.ctx.block.is_empty()).then_some(empty);
        };
        let levels = held.all_enchantments();
        Some(LootStack {
            enchantments: (levels.iter())
                .map(|(id, level)| (id.to_string(), *level as i32))
                .collect(),
            ..whole(held)
        })
    }
    fn tool_level(&mut self, enchantment: &str) -> i32 {
        self.ctx.bonus_level(enchantment, self.random)
    }
    fn block(&self) -> Option<&horizon_world::chunk::BlockProperties> {
        (!self.ctx.block.is_empty()).then_some(self.ctx.properties)
    }
    fn match_block(&self, predicate: &Value) -> bool {
        let ctx = self.ctx;
        ctx.items
            .matches_block_state(predicate, ctx.block, ctx.properties)
    }
    fn explosion_radius(&self) -> Option<f32> {
        self.ctx.explosion_radius
    }
    fn entity(&self, target: &str) -> Option<LootEntity> {
        let entity = match target {
            "this" => self.ctx.target,
            "attacker" => self.ctx.attacker,
            _ => None,
        };
        entity.map(|(entity, _)| entity.clone())
    }
}
