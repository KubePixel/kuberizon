//! The `view_bob` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The walking bob of a frame (`GameRenderer.bobView`), once for both the world and the
    /// first-person hand, while the player's steps would move the view.
    /// `partial_tick` is the camera's tick fraction. `strength` starts at 1, or at 0 with View
    /// Bobbing off, and multiplies how far the view sways, rolls and nods: 0.5 for half of
    /// vanilla's, 0 for none, 1 for all of it even with the option off, which stays as the player
    /// set it. A value that is not finite leaves vanilla's. The damage tilt
    /// (`hurt_camera`) and `camera_shake` are unaffected. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla GameRenderer.bobView)"
    )]
    fn view_bob(partial_tick: f32, strength: &mut f32);
}
