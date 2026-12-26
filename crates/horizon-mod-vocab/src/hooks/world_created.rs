//! The `world_created` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A world made in Create New World is about to be generated and opened
    /// (`WorldOpenFlows.createLevelFromExistingSettings`). `level_id` is its folder and
    /// `recreated_from` the folder of the world it was made from, by Re-Create. No host: the world is
    /// not there yet. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_lib::list_hooks::native_world_created",
        neoforge = "none (vanilla WorldOpenFlows.createLevelFromExistingSettings)"
    )]
    fn world_created(level_id: &str, recreated_from: Option<&str>);
}
