//! The hooks of the title's world and server lists that change what the lists do. The title runs
//! without the game at hand, so each calls its dispatch directly, with no host.
use crate::title::WorldEntry;
use mod_api::HookId;

/// Hook point for native mods (`world_list_order`, vanilla's `WorldSelectionList.fillLevels`).
#[inline(never)]
pub fn native_world_list_order(call: mod_api::__private::WorldListOrderCall<'_>) {
    mod_api::dispatch_world_list_order(call);
}

/// Puts `worlds` in vanilla's order, last played first, then in the one the mods ask for.
pub(crate) fn order_worlds(worlds: &mut [WorldEntry]) {
    if !mod_api::__private::listened(HookId::WorldListOrder) {
        return;
    }
    worlds.sort_by_key(|w| std::cmp::Reverse(w.modified));
    let mut order = worlds.iter().map(|w| w.folder.clone()).collect();
    native_world_list_order(mod_api::__private::WorldListOrderCall { worlds: &mut order });
    // Stable: the worlds a mod left out keep their order, after the others.
    worlds.sort_by_key(|w| {
        let at = order.iter().position(|id| *id == w.folder);
        at.unwrap_or(usize::MAX)
    });
}

#[cfg(test)]
#[path = "list_hooks_tests.rs"]
mod tests;
