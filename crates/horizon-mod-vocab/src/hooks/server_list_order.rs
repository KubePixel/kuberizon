//! The `server_list_order` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The Multiplayer screen's saved servers are about to be listed
    /// (`ServerSelectionList.updateOnlineServers`): when the list opens, is refreshed, or comes back
    /// after a server was added or edited. `names` and `addresses` are the entries of `servers.dat`
    /// in their order, two of which can be alike, and `order` holds their indexes, `0..names.len()`.
    /// Put the indexes in the order the list should show, for example
    /// `event.order.sort_by_key(|&i| !is_favorite(&names[i as usize]))`. An index out of range or
    /// given twice is ignored, and one left out follows the others in its former order. As in
    /// vanilla the list is `servers.dat`: another order is written to the file. Moving a server
    /// afterwards does not ask again; `server_list_swap` can refuse the move. LAN games are not
    /// part of it. Treat the addresses as private player data. No host: it fires inside the title
    /// screen. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_lib::list_hooks::native_server_list_order",
        neoforge = "none (vanilla ServerSelectionList.updateOnlineServers)"
    )]
    fn server_list_order(names: &[String], addresses: &[String], order: &mut Vec<u32>);
}
