//! The hooks of the title's world and server lists that change what the lists do. The title runs
//! without the game at hand, so each calls its dispatch directly, with no host.
use crate::title::{WorldEntry, WorldOptions};
use horizon_protocol::servers::ServerEntry;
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

/// Hook point for native mods (`new_world_data_packs`, vanilla's
/// `CreateWorldScreen.createDefaultLoadConfig`).
#[inline(never)]
pub fn native_new_world_data_packs(call: mod_api::__private::NewWorldDataPacksCall<'_>) {
    mod_api::dispatch_new_world_data_packs(call);
}

/// The data packs `options`, a fresh Create New World's, start with, as the mods choose them.
/// shortcut: their world generation is read with the world, not before the screen opens; read
/// them again (`Title::preparing`) once a mod's presets must be listed from the start.
pub(crate) fn choose_new_world_packs(options: &mut WorldOptions, resources: &std::path::Path) {
    if !mod_api::__private::listened(HookId::NewWorldDataPacks) {
        return;
    }
    let mut packs = options.data_packs.clone();
    native_new_world_data_packs(mod_api::__private::NewWorldDataPacksCall { packs: &mut packs });
    let known = options.available_packs(resources);
    packs.retain(|id| id == "vanilla" || known.iter().any(|pack| pack.id == *id));
    options.data_packs = packs;
    // Again, for the required ones to stay in and each pack in its place.
    options.set_additional_data_packs(options.additional_data_packs.clone());
}

/// Hook point for native mods (`server_list_order`, vanilla's
/// `ServerSelectionList.updateOnlineServers`).
#[inline(never)]
pub fn native_server_list_order(call: mod_api::__private::ServerListOrderCall<'_>) {
    mod_api::dispatch_server_list_order(call);
}

/// Puts `servers` in the order the mods ask for; whether anything moved.
pub(crate) fn order_servers(servers: &mut Vec<ServerEntry>) -> bool {
    if !mod_api::__private::listened(HookId::ServerListOrder) {
        return false;
    }
    let names: Vec<String> = servers.iter().map(|s| s.name.clone()).collect();
    let addresses: Vec<String> = servers.iter().map(|s| s.ip.clone()).collect();
    let mut order: Vec<u32> = (0..servers.len() as u32).collect();
    native_server_list_order(mod_api::__private::ServerListOrderCall {
        names: &names,
        addresses: &addresses,
        order: &mut order,
    });
    // What a mod left out follows; `take` drops an index given twice.
    order.extend(0..servers.len() as u32);
    let mut left: Vec<Option<ServerEntry>> =
        std::mem::take(servers).into_iter().map(Some).collect();
    let mut moved = false;
    for i in order {
        if let Some(server) = left.get_mut(i as usize).and_then(Option::take) {
            moved |= i as usize != servers.len();
            servers.push(server);
        }
    }
    moved
}

/// Hook point for native mods (`server_list_swap`, vanilla's `OnlineServerEntry.swap`).
#[inline(never)]
pub fn native_server_list_swap(call: mod_api::__private::ServerListSwapCall<'_>) {
    mod_api::dispatch_server_list_swap(call);
}

/// Swaps two neighbouring servers unless a mod refuses; whether they moved.
pub(crate) fn swap_servers(servers: &mut [ServerEntry], from: usize, to: usize) -> bool {
    let mut canceled = false;
    if mod_api::__private::listened(HookId::ServerListSwap) {
        native_server_list_swap(mod_api::__private::ServerListSwapCall {
            from: from as u32,
            from_name: &servers[from].name,
            from_address: &servers[from].ip,
            to: to as u32,
            to_name: &servers[to].name,
            to_address: &servers[to].ip,
            canceled: &mut canceled,
        });
    }
    if !canceled {
        servers.swap(from, to);
    }
    !canceled
}

/// Hook point for native mods (`world_selected`, vanilla's
/// `SelectWorldScreen.updateButtonStatus`).
#[inline(never)]
pub fn native_world_selected(call: mod_api::__private::WorldSelectedCall<'_>) {
    mod_api::dispatch_world_selected(call);
}

/// Whether Delete is active with `world` selected.
pub(crate) fn can_delete_world(world: &WorldEntry) -> bool {
    let mut can_delete = true;
    native_world_selected(mod_api::__private::WorldSelectedCall {
        level_id: &world.folder,
        name: &world.name,
        can_delete: &mut can_delete,
    });
    can_delete
}

/// Hook point for native mods (`server_selected`, vanilla's
/// `JoinMultiplayerScreen.onSelectedChange`).
#[inline(never)]
pub fn native_server_selected(call: mod_api::__private::ServerSelectedCall<'_>) {
    mod_api::dispatch_server_selected(call);
}

/// Whether Delete is active with the saved server of row `index` selected.
pub(crate) fn can_delete_server(index: usize, server: &ServerEntry) -> bool {
    let mut can_delete = true;
    native_server_selected(mod_api::__private::ServerSelectedCall {
        index: index as u32,
        name: &server.name,
        address: &server.ip,
        can_delete: &mut can_delete,
    });
    can_delete
}

/// Hook point for native mods (`server_edited`, vanilla's `ManageServerScreen.onAdd`).
#[inline(never)]
pub fn native_server_edited(call: mod_api::__private::ServerEditedCall<'_>) {
    mod_api::dispatch_server_edited(call);
}

/// Hook point for native mods (`world_opening`, vanilla's
/// `WorldOpenFlows.openWorldCheckVersionCompatibility`).
#[inline(never)]
pub fn native_world_opening(call: mod_api::__private::WorldOpeningCall<'_>) {
    mod_api::dispatch_world_opening(call);
}

/// Whether a mod wants a backup of `world`, in `dir`, before it opens. `asked`: vanilla asks.
pub(crate) fn wants_backup(world: &WorldEntry, dir: &std::path::Path, asked: bool) -> bool {
    if !mod_api::__private::listened(HookId::WorldOpening) {
        return false;
    }
    let mut backup = asked;
    native_world_opening(mod_api::__private::WorldOpeningCall {
        level_id: &world.folder,
        name: &world.name,
        version: &world.version,
        older: crate::save::needs_world_upgrade(dir),
        backup: &mut backup,
    });
    backup && !asked
}

/// Hook point for native mods (`world_created`, vanilla's
/// `WorldOpenFlows.createLevelFromExistingSettings`).
#[inline(never)]
pub fn native_world_created(call: mod_api::__private::WorldCreatedCall<'_>) {
    mod_api::dispatch_world_created(call);
}

#[cfg(test)]
#[path = "list_hooks_tests.rs"]
mod tests;
