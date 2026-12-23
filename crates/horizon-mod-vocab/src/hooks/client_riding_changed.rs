//! The `client_riding_changed` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A server's `ClientboundSetPassengersPacket` changed what an entity rides on this client
    /// (`Entity.startRiding`, `Entity.stopRiding`), single player included: `rider` got on `vehicle`,
    /// or got off with `vehicle` none. `was` is the vehicle it left, if any, and `position` where its
    /// feet were just before, not yet moved to the seat. Told once per rider, the local player too,
    /// after the seats are set and before the next frame. Not told for a player's own guess at boarding
    /// until the server confirms it. A vehicle the client removes (killed, out of range) lets its
    /// riders off too, before it is gone. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla Entity.startRiding; EntityMountEvent is the server's here)"
    )]
    fn client_riding_changed();
}
