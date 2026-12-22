//! The `button_pressed` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// An active button of one of the game's own screens was pressed (`AbstractWidget.onClick`, and
    /// `AbstractButton.keyPressed` returning true): with the left mouse button, Enter or Space, or
    /// a controller, right before it acts. `button`, `label` and `rect` are those of its last
    /// `button_draw`, and the same buttons are told of. Not fired for a press that
    /// `screen_mouse_button_pressed_pre` canceled. No host. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_render::button_hooks::native_button_pressed",
        neoforge = "none (vanilla AbstractWidget.onClick, AbstractButton.keyPressed)"
    )]
    fn button_pressed(button: u64, label: &str, rect: [f32; 4]);
}
