//! The particles of any block mined or broken (see `hooks/mod.rs`).
pub trait Hooks {
    /// `add_hit_effects` for every block, whether or not a part is on it: asked before the crumb
    /// particle of the face being mined (`ClientLevel.addBreakingBlockEffect`), after the block's
    /// own parts unless one of them drew it. Set `cancel` to keep vanilla's crumb out. Not asked
    /// while the player hides block particles. Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "cancel",
        neoforge = "none (vanilla ClientLevel.addBreakingBlockEffect)"
    )]
    fn block_hit_particles(state: BlockState, pos: BlockPos, face: Direction, cancel: &mut bool);
    /// `add_destroy_effects` for every block, whether or not a part is on it: asked before the
    /// burst of a broken block (`ClientLevel.addDestroyBlockEffect`), after the block's own parts
    /// unless one of them drew it. Set `cancel` to keep vanilla's burst out. Not asked while the
    /// player hides block particles. Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "cancel",
        neoforge = "none (vanilla ClientLevel.addDestroyBlockEffect)"
    )]
    fn block_destroy_particles(state: BlockState, pos: BlockPos, cancel: &mut bool);
}
