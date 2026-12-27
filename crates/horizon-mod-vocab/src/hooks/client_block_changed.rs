//! The `client_block_changed` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The block at `pos` of this client's level went from `old` to `new`, after the write
    /// (`ClientLevel.sendBlockUpdated`): a block the server changed, and one this player placed or
    /// broke, told once when the client foresees it and not again when the server agrees. Not told:
    /// a write of the state that is there already, the blocks a chunk arrives with
    /// (`client_chunk_load`), and the ones this client's own pistons lift before the server's word.
    /// With no listener nothing is asked. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla ClientLevel.sendBlockUpdated)"
    )]
    fn client_block_changed(pos: [i32; 3], old: BlockState, new: BlockState);
}
