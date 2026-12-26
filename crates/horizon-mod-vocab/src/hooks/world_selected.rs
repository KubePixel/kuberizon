//! The `world_selected` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Select World shows a world as selected, by the mouse or a key
    /// (`SelectWorldScreen.updateButtonStatus`): asked each time the page's buttons are worked out,
    /// several times a frame while it is open, so compare `level_id` (the world's folder) with the
    /// last one to notice a change, and answer quickly. Nothing is asked while no world is selected.
    /// Edit, Delete and Re-Create open for the selected world. `can_delete` arrives true
    /// (`LevelSummary.canDelete`); write false to grey out Delete. No host: it fires inside the title
    /// screen. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_lib::list_hooks::native_world_selected",
        neoforge = "none (vanilla SelectWorldScreen.updateButtonStatus)"
    )]
    fn world_selected(level_id: &str, name: &str, can_delete: &mut bool);
}
