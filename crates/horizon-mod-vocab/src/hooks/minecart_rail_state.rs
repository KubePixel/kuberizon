//! The `minecart_rail_state` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The minecart `cart` reads the block `state` at `pos` for its rail logic: the track it
    /// stands on or moves onto in its tick (`OldMinecartBehavior.tick` and the new controller's
    /// `getBlockState` of the rail position), the rail below it and the slope it leaves. Write
    /// another state to `state` and the cart treats `pos` as holding it for that read: a rail
    /// state where the level has none (Underlay's overlay rails) makes the cart follow it, and a
    /// state that is no rail derails it there. The level is not changed. The shape the rail's
    /// parts answer (`rail_direction`) is asked of the written state. Not told for rail reads
    /// that name no cart (a placed rail's own shape, an explosion's or a dispenser's check).
    /// During the cart's own tick it is held out of the level, so `cart`'s reads and writes
    /// answer None or false then: answer from `pos` and the level.
    /// Asked for every rail read of every cart while a mod listens: answer fast. Server-side;
    /// the host is read-only.
    #[hook(
        side = "server",
        contract = "listen",
        host = "read",
        cancellable = false,
        neoforge = "none (vanilla OldMinecartBehavior.tick reads Level.getBlockState)"
    )]
    fn minecart_rail_state();
}
