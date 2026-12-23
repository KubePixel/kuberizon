//! The `boat_step_height` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// How high a boat or raft steps up as it moves (`AbstractBoat.maxUpStep`): `step` arrives as
    /// vanilla's 0, in blocks. Asked each time the side that moves `boat` moves it, so the client that
    /// steers it too: answer alike on both. A step that is negative or not finite is ignored.
    /// `EntityRef::on_ground` tells one on land from one afloat.
    #[hook(
        side = "both",
        contract = "listen",
        host = "read",
        neoforge = "none (vanilla Entity.maxUpStep)"
    )]
    fn boat_step_height();
}
