//! The `waypoint_tracked` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The server is about to show the player `waypoint` on the locator bar of the player `viewer`, or
    /// to tell where they moved (`ClientboundTrackedWaypointPacket`, tracked and updated): both are
    /// UUIDs. Return `Flow::Cancel` and the viewer's bar does not have them: a waypoint already there
    /// is taken off. Asked again each time the waypoint moves for that viewer, so a mod that stops
    /// cancelling gives it back with the next move. For a bar of the mod's own, or a team's: the
    /// `locator_bar` game rule and the two waypoint range attributes stay as they are. Server-side.
    #[hook(
        side = "server",
        contract = "cancel",
        out = "cancel",
        neoforge = "none (vanilla ServerCommonPacketListenerImpl.send)"
    )]
    fn waypoint_tracked(viewer: u128, waypoint: u128, cancel: &mut bool);
}
