//! The `client_block_triggered` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The client ran a block event the server sent (`ClientboundBlockEventPacket` reaching
    /// `ClientLevel.blockEvent`, which runs `BlockState.triggerEvent` on the client's copy): `pos`
    /// is the block, `block` its id, `b0` and `b1` the event's two numbers. A chest, trapped
    /// chest, copper chest or ender chest sends `b0` 1 with its opener count in `b1` (0 closes
    /// the lid, `ChestBlockEntity.triggerEvent`); a shulker box the same; a bell, a note block,
    /// a piston and an end gateway their own events. Told after the game handled it, so the lid
    /// has started to move; only when the client's block at `pos` is `block`, as vanilla runs it.
    /// Play sounds and add particles through the `ClientHost`. In a world the window runs itself,
    /// told for each event its own client receives. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla ClientLevel.blockEvent / BlockState.triggerEvent on the client; NeoForge adds no event for it)"
    )]
    fn client_block_triggered();
}
