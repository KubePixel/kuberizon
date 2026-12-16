//! The `wither_skull_check_spawn` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A wither skeleton skull was just placed at `pos` in `level` and the game is about to look for
    /// a wither there (`WitherSkullBlock.checkSpawn`, HEAD): from a player's placement
    /// (`setPlacedBy`) and from a dispenser's. Fired before vanilla's Peaceful check and pattern
    /// search, so the skull is in place and every block of a would-be T can be read and changed
    /// with the host. Set `cancel` and the game looks for nothing: no wither, no blocks cleared, no
    /// `summoned_entity` (Wither Spawn Animation starts its altar here instead). Server-side.
    #[hook(
        side = "server",
        contract = "cancel",
        out = "cancel",
        cancellable = true,
        neoforge = "none (vanilla WitherSkullBlock.checkSpawn; NeoForge adds no event for it)"
    )]
    fn wither_skull_check_spawn();
}
