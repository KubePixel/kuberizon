//! The `new_world_data_packs` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Create New World opens (`CreateWorldScreen.openCreateWorldScreen`): `packs` holds the ids of
    /// the data packs it starts with, the lowest first, as `pack_screen_selection` gives them on its
    /// Data Packs page: `vanilla`, the packs that start on and the ones of the game folder. Put
    /// there what the new world should start with; the player can still change it. An id no pack
    /// has is left out and a required pack stays in. Not asked for Re-Create, which keeps its
    /// world's own packs, nor for a world made without this screen. No host: it fires inside the
    /// title screen. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_lib::list_hooks::native_new_world_data_packs",
        neoforge = "none (vanilla CreateWorldScreen.createDefaultLoadConfig)"
    )]
    fn new_world_data_packs(packs: &mut Vec<String>);
}
