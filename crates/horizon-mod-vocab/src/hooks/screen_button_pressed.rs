//! The `screen_button_pressed` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A left press landed on the button `mod_id` added to `screen` with
    /// `ScreenButton::with_action(.., action)` (`Button.OnPress`), after its click sound. Only that
    /// mod hears it. The screen stays open. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        owner = "mod_id",
        neoforge = "none (Button.OnPress of a ScreenEvent.Init.Post listener)"
    )]
    fn screen_button_pressed();
}
