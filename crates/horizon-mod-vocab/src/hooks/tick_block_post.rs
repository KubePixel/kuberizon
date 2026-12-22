//! The `tick_block_post` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// An authoritative server's `ServerLevel.tickBlock` just ran for the block at `pos`: `old` is
    /// the block its scheduled tick was due for, `new` the one there now (a leaf whose distance
    /// went to 7, air once a block fell). After `tick_block` and the block's own tick, also when
    /// a mod handled the tick in its place. Asked once per scheduled block tick, so keep it cheap.
    /// Server-side.
    #[hook(
        side = "server",
        contract = "listen",
        cancellable = false,
        target = "horizon_client::game::native_hooks::tick_block_post::GameLevel<'_>::native_tick_block_post",
        neoforge = "none (vanilla ServerLevel.tickBlock; NeoForge adds no event for it)"
    )]
    fn tick_block_post();
}
