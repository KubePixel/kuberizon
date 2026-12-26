//! The `world_list_order` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The Select World list is about to be filled (`WorldSelectionList.fillLevels`): when it opens,
    /// comes back from another page or is searched. `worlds` holds the folder (`level_id`) of every
    /// world in vanilla's order, the last played first; put them in the order the list should show,
    /// for example `event.worlds.sort_by_key(|id| !is_favorite(id))`, which keeps vanilla's order
    /// among equals. The search box still hides worlds from the result. An id that is not a world is
    /// ignored, and a world left out follows the others in its former order. Changing your own order
    /// while the list is open shows the next time it is filled. The Realms upload list and Home's
    /// last world are not asked for. No host: it fires inside the title screen. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_lib::list_hooks::native_world_list_order",
        neoforge = "none (vanilla WorldSelectionList.fillLevels)"
    )]
    fn world_list_order(worlds: &mut Vec<String>);
}
