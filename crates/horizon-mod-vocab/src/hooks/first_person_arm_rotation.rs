//! The `first_person_arm_rotation` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// How this window's player's empty first-person `left` or right arm is turned
    /// (`AvatarRenderer.renderHand`, after `resetPose`): `rotation` is the arm part's
    /// `[xRot, yRot, zRot]` in radians, vanilla's 0.1 outwards when asked. Asked after
    /// `render_arm`, for the arms it did not cancel. Numbers that are not finite keep
    /// vanilla's. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla AvatarRenderer.renderHand)"
    )]
    fn first_person_arm_rotation(left: bool, rotation: &mut [f32; 3]);
}
