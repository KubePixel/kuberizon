//! The `world_opening` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A saved world is being opened from the title
    /// (`WorldOpenFlows.openWorldCheckVersionCompatibility`): its data reads and nothing has touched
    /// it yet. `version` is the game version that saved it last, as the list shows it, and `older`
    /// whether its data comes from before this game's (`LevelSummary.backupStatus` compares the same
    /// data versions). `backup` is whether the player is asked to back it up first: true for a world
    /// whose files must be fixed or that a newer game saved. Write true to ask for another one too,
    /// with vanilla's question for `BackupStatus.UPGRADE_TO_SNAPSHOT`; a question vanilla asks itself
    /// stays. The player may still turn back there or at a later question. A new world fires
    /// `world_created` instead. No host: it fires inside the title screen. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_lib::list_hooks::native_world_opening",
        neoforge = "none (vanilla WorldOpenFlows.openWorldCheckVersionCompatibility)"
    )]
    fn world_opening(level_id: &str, name: &str, version: &str, older: bool, backup: &mut bool);
}
