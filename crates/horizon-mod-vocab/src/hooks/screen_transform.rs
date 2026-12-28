//! The `screen_transform` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The open screen was drawn and is about to be shown (a pose and an opacity around
    /// `Screen.extractRenderStateWithTooltipAndSubtitles`), for an opening animation for example.
    /// Asked once a frame while a screen is up, after `screen_render_post`; `screen` is its
    /// `ScreenView.id` and `rect` its panel, x, y, width and height in GUI pixels, the whole window
    /// for a screen with none. Not asked for a prompt or a dialog over one, nor for a book or a sign
    /// being read or written.
    ///
    /// Write `pose` to move all of the screen but its full-window background: the panel, slots,
    /// items, widgets, tooltips, the carried stack and what mods drew on it. It is a row-major 2x3
    /// matrix in GUI pixels from the centre of `rect`, the identity on entry (`[1, 0, 0, 0, 1, 20]`
    /// draws it 20 pixels low); one with a non-finite value is ignored. Write `alpha`, 1 on entry and
    /// kept inside `0..=1`, for the opacity of the same, and `background_alpha` for that of the
    /// background (the menu's or the dark gradient; the blur is `menu_background`'s). The mouse stays:
    /// hit tests go by where the screen is without the pose. To move that along use `screen_offset`,
    /// which adds to this. Every listener sees what the ones before it wrote. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla Screen.extractRenderStateWithTooltipAndSubtitles)"
    )]
    fn screen_transform(
        screen: &str,
        rect: [f32; 4],
        pose: &mut [f32; 6],
        alpha: &mut f32,
        background_alpha: &mut f32,
    );
}
