//! The `mod_toast_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A toast of `ClientHost::show_toast` was just drawn: `id` is the one it was shown with,
    /// `size` its width and height in GUI pixels. What you push to `draws` is drawn over it,
    /// `(0, 0)` its top left corner, and slides in and out with it, as a `SystemToast` whose
    /// `extractRenderState` draws more. Asked each frame for each such toast in a slot, every
    /// mod's; not under F1 or when `toast_render_pre` hid them. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla SystemToast.extractRenderState)"
    )]
    fn mod_toast_draw(id: &str, size: [f32; 2], draws: &mut Vec<GuiDraw>);
}
