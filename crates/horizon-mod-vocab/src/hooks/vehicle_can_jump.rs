//! The `vehicle_can_jump` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// `PlayerRideableJumping.canJump` for a vehicle the game does not jump natively (anything
    /// but a saddled horse, donkey, mule, camel or nautilus): may `rider`, the player steering
    /// `vehicle`, charge a jump on it? `can_jump` arrives false; set it true and the client
    /// shows the jump bar while the rider rides it and sends START_RIDING_JUMP with the bar's
    /// charge on release, exactly as for a horse. A server (LAN or dedicated) asks it too
    /// before it accepts such a packet, so the answer must agree on both sides. Asked each
    /// tick and frame of the ride on the client; answer from the two handles alone. Told nothing for
    /// the natively jumping mounts, whose rules stay vanilla's. Read-only `Host`.
    #[hook(
        side = "both",
        contract = "listen",
        host = "read",
        neoforge = "none (a Mixin making the vehicle implement PlayerRideableJumping)"
    )]
    fn vehicle_can_jump();
}
