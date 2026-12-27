//! The `advancement_toast_item` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// How the item of an advancement's toast is drawn this frame (`AdvancementToast`'s
    /// `graphics.fakeItem`): asked for each such toast on screen. `advancement` is the
    /// advancement's id. `offset` moves the item in GUI pixels, right and down, and `rotation`
    /// turns it about its centre, in radians, clockwise; both 0 on entry. The toast itself and its
    /// text stay. A value that is not finite leaves the item where it is. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla AdvancementToast.extractRenderState)"
    )]
    fn advancement_toast_item(advancement: &str, offset: &mut [f32; 2], rotation: &mut f32);
}
