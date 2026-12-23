//! The `vehicle_can_sprint` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Whether this window's player may sprint on what they ride (`LocalPlayer.vehicleCanSprint`):
    /// `can_sprint` arrives as `Entity.canSprint` has it (true for a horse, donkey, mule, camel or
    /// nautilus). Set it to true and the sprint key, or a double tap forward, sets the player's sprint
    /// flag, with its particles, field of view and packet, as on a horse; to false and it stops. Asked
    /// each tick of a ride this client moves (a mount or boat it steers); how fast the vehicle goes is
    /// its own (its movement speed attribute). Client-side.
    #[hook(side = "client", contract = "listen", neoforge = "none")]
    fn vehicle_can_sprint();
}
