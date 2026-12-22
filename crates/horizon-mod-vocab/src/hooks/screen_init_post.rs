//! The `screen_init_post` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A screen was observed opening or changing rectangle, at most once per frame
    /// (`ScreenEvent.Init.Post`). Client side. Push a `ScreenButton` to `buttons` to add a button
    /// to it (`addListener`): it shows while this screen stays open (on Options, while the page
    /// `ClientHost::options_page` named at this call stays), and a press opens your own screen
    /// over it, or with an `action` tells `screen_button_pressed`; the buttons of the last call are the screen's, so push them on every call.
    #[hook(
        side = "client",
        contract = "collect",
        out = "buttons",
        answered_by = "mod",
        neoforge = "ScreenEvent.Init.Post",
        cancellable = false,
        fabric = "ScreenEvents.AFTER_INIT",
    )]
    fn screen_init_post();
}
