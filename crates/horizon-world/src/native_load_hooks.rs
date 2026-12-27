//! Callbacks into the executable for data-loading native trait mods.
use crate::{
    loot::{LootContext, LootStack, LootTags},
    native_load_context::LoadContext,
};
use serde_json::{Map, Value};
use std::sync::OnceLock;

/// Data-loading hooks, installed before any data loads. Earlier loads see no mods.
pub struct NativeLoadHooks {
    pub item_ability_default: fn(&str, &str, &dyn LootTags) -> bool,
    pub loot_ability: fn(&crate::loot::LootStack, &str, &mut bool),
    pub loot_table_load: fn(&LoadContext, &str, &mut Value, bool),
    pub modify_default_components: fn(&LoadContext, &str, &mut Map<String, Value>),
    pub loot_function: fn(&str, &Value, &LootContext<'_>, &mut LootStack, &dyn LootTags),
    pub loot_condition: fn(&str, &Value, &LootContext<'_>, &mut bool, &dyn LootTags),
}

static HOOKS: OnceLock<NativeLoadHooks> = OnceLock::new();

/// Install the process-wide callbacks once; a second installation keeps the first.
pub fn install(hooks: NativeLoadHooks) -> Result<(), NativeLoadHooks> {
    HOOKS.set(hooks)
}

pub(crate) fn loot_table_load(context: &LoadContext, id: &str, table: &mut Value, builtin: bool) {
    if let Some(hooks) = HOOKS.get() {
        (hooks.loot_table_load)(context, id, table, builtin);
    }
}

pub(crate) fn modify_default_components(
    context: &LoadContext,
    item: &str,
    components: &mut Map<String, Value>,
) {
    if let Some(hooks) = HOOKS.get() {
        (hooks.modify_default_components)(context, item, components);
    }
}

pub(crate) fn loot_function(
    kind: &str,
    data: &Value,
    ctx: &LootContext<'_>,
    stack: &mut LootStack,
    tags: &dyn LootTags,
) {
    if let Some(hooks) = HOOKS.get() {
        (hooks.loot_function)(kind, data, ctx, stack, tags);
    }
}

pub(crate) fn loot_condition(
    kind: &str,
    data: &Value,
    ctx: &LootContext<'_>,
    holds: &mut bool,
    tags: &dyn LootTags,
) {
    if let Some(hooks) = HOOKS.get() {
        (hooks.loot_condition)(kind, data, ctx, holds, tags);
    }
}

pub(crate) fn loot_ability(tool: &crate::loot::LootStack, ability: &str, holds: &mut bool) {
    if let Some(hooks) = HOOKS.get() {
        (hooks.loot_ability)(tool, ability, holds);
    }
}

/// Item-layer defaults supplied by the executable, without a dependency from world to items.
pub fn item_ability_default(item: &str, ability: &str, tags: &dyn LootTags) -> bool {
    HOOKS
        .get()
        .is_some_and(|hooks| (hooks.item_ability_default)(item, ability, tags))
}

type LootSetDamage = fn(&LootStack, i32, i32) -> i32;
static LOOT_SET_DAMAGE: OnceLock<LootSetDamage> = OnceLock::new();

/// Install the callback a loot function's damage write goes through; a second one is ignored.
pub fn install_loot_set_damage(hook: LootSetDamage) {
    let _ = LOOT_SET_DAMAGE.set(hook);
}

/// `IItemExtension.setDamage` for a loot function about to store `damage` (a value inside
/// `0..=max`) as `stack`'s wear: what the item's parts make of it, kept inside `0..=max`.
pub fn loot_set_damage(stack: &LootStack, damage: i32, max: i32) -> i32 {
    LOOT_SET_DAMAGE
        .get()
        .map_or(damage, |hook| hook(stack, damage, max))
}

#[cfg(test)]
#[path = "native_load_hook_fixtures.rs"]
pub(crate) mod testing;
