//! The `screen_offset` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// How far the open screen is moved this frame (a pose translation around
    /// `Screen.extractRenderStateWithTooltipAndSubtitles`): `offset`, in GUI pixels, starts at
    /// `[0, 0]`, and `[0, -24]` draws the screen 24 pixels up. Asked once a frame while a screen
    /// draws, before `screen_render_pre`; `screen` is its `ScreenView.id`. Not asked while playing
    /// with no screen, nor for a prompt or a dialog over one. Client-side.
    ///
    /// The whole screen moves: its panel, slots, items, widgets, tooltips and carried stack, the
    /// scissors it draws in and what mods draw in `screen_render_background`,
    /// `screen_render_foreground` and `screen_render_post`. Its full-window background (the
    /// dark gradient, the menu background) and the toasts stay. The mouse goes along: hit tests,
    /// `ScreenView.mouse` and the mouse hooks have the pointer in the moved screen's own pixels, so
    /// a click hits what is drawn under it. Every listener sees what the ones before it wrote; a
    /// value that is not finite counts as 0.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla Screen.extractRenderStateWithTooltipAndSubtitles)"
    )]
    fn screen_offset(screen: &str, offset: &mut [f32; 2]);
}
