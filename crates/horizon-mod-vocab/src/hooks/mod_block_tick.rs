//! The `mod_block_tick` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A tick a mod scheduled for the block at `pos` with `LevelRef::schedule_mod_tick` (or a
    /// level host's `schedule_mod_tick`) is due: `id` is the one it was scheduled under and
    /// `state` the block there now, which may be another than when it was scheduled. Right after
    /// the level's own block ticks (`ServerLevel.blockTicks`) and before its fluid ticks, in the
    /// order of their due time, only in a ticking chunk; one scheduled here for this tick runs in
    /// the next. The waiting ticks are saved with their chunk and count on when it is back. Every
    /// mod is told of every id, so a mod ignores those it does not own; a tick no mod answers is
    /// gone. Server-side.
    #[hook(
        side = "server",
        contract = "listen",
        cancellable = false,
        neoforge = "none (a mod's own vanilla LevelTicks; NeoForge adds no event for it)"
    )]
    fn mod_block_tick();
}
