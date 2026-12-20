//! The `camera_shake` hook: declarations the mod API generator reads (see `hooks/mod.rs`).
// catalog-order: 0095

pub trait Hooks {
    /// The camera shake native mods ask for in this frame, `partial` ticks
    /// past the last tick (0 to 1): add your pitch, yaw and roll in degrees
    /// and your offset in blocks, along the camera's right, up and back, to
    /// `shake`, so several mods' shakes add up. Read while playing only.
    /// The sum applies whole, as a Java mod's `Camera` mixin turns and moves
    /// the camera: not scaled by Distortion Effects and not bounded (a value
    /// that isn't finite counts as none).
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "ViewportEvent.ComputeCameraAngles"
    )]
    fn camera_shake();
}
