//! The `client_block_landing` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// This window's player landed on the block `state` at `pos` after falling `distance` blocks
    /// (`Block.fallOn` on the client, where `Entity.checkFallDamage` runs only for the body this
    /// client moves itself): once a landing, in the client tick of the move, any height above 0, a
    /// jump on the spot included, and none in water or while flying. For what only this screen shows,
    /// as a ring on the water round a lily pad. The server's own moment, for every player and mob, is
    /// `BlockPart::fall_on`, which also changes the damage. A mount's landing is not told.
    /// Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla Block.fallOn on the client)"
    )]
    fn client_block_landing(entity: u32, state: BlockState, pos: BlockPos, distance: f64);
}
