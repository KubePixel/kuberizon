//! The `widget_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A piece of one of the game's own screens is about to be drawn
    /// (`AbstractWidget.extractRenderState`, `AbstractSelectionList.extractItem`), for an opening
    /// animation for example: `kind` says what, `label` its text and `rect` where, x, y, width and
    /// height in GUI pixels. Asked once a frame for each one drawn, in draw order.
    ///
    /// `widget` names it among those of its `kind`, the same number each frame while its screen
    /// draws the same ones: from the label up to a `: value` and the place among those of that label,
    /// or a row's place in its list. Two screens' can share it: start afresh on `screen_opening`.
    ///
    /// Write `pose` to move what is drawn: a row-major 2x3 matrix in GUI pixels from the centre of
    /// `rect`, the identity on entry; one with a non-finite value is ignored. Write `alpha`, 1 on entry
    /// and kept inside `0..=1`, for its opacity, which multiplies that of all its colours. The mouse
    /// still goes by `rect`. A row holds the widgets on it: each is asked about too, and moves and
    /// fades with its row. A list cuts its rows at its edges where the pose puts them, and is asked about
    /// before them. A button's `button_draw` comes first and its pose stays. Every listener sees what
    /// the ones before it wrote.
    ///
    /// `label` is empty for a list, a row of widgets and most buttons of an icon alone. `selected` is
    /// whether a tab is the open one, false for the other kinds.
    ///
    /// Rows are asked about on the lists of the Options pages, Select World, Multiplayer, the pack
    /// screens, Statistics, Social Interactions, the game rules, the debug options and the Create World
    /// lists. Not asked for the Realms lists or the widgets of Horizon's own settings pages.
    /// `screen_transform` moves and fades the screen as a whole. No host: it fires
    /// while the screen draws. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_render::widget_hooks::native_widget_draw",
        neoforge = "none (vanilla AbstractWidget.extractRenderState)"
    )]
    fn widget_draw(
        kind: WidgetKind,
        widget: u64,
        label: &str,
        rect: [f32; 4],
        selected: bool,
        pose: &mut [f32; 6],
        alpha: &mut f32,
    );
}
