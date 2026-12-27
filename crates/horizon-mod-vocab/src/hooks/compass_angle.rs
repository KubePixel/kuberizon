//! The `compass_angle` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The way `entity` faces for the needle of a compass it holds
    /// (`CompassAngleState.getWrappedVisualRotationY`): `yaw` arrives as the look's for this window's
    /// player (their hands, their model and the item slots) and the body's for a mob or another
    /// player, in degrees. Change it and the needle points as if they faced there, for example along
    /// a camera beside the player. Asked for each item such an entity is drawn with, compass or not,
    /// a few times a frame, so answer it quickly; the wobble of the player's own needle stays. A
    /// value that is not finite changes nothing. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla CompassAngleState)"
    )]
    fn compass_angle(entity: u32, yaw: &mut f32);
}
