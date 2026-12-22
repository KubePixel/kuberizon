//! The `button_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A button of one of the game's own screens is about to be drawn
    /// (`AbstractButton.extractWidgetRenderState`): the title, pause, options, world, server and
    /// container screens', dialogs', and those mods draw with `DrawContext::widget_button`. Asked
    /// once a frame for each one drawn, in draw order. `button` names it: the same number each
    /// frame while its screen draws the same buttons, moved or resized included, and in
    /// `button_pressed`, so keep per-button state (a spring) under it. It comes from the label up
    /// to a cycle button's `: value` and the button's place among those of that label, so two
    /// screens' `Done` share it: start afresh on `screen_opening`. `rect` is x, y, width and height
    /// in GUI pixels, `label` its message, `active` whether it can be pressed, `hovered` whether the
    /// pointer is on it (the keyboard's and the controller's focus move the pointer with them)
    /// and `focused` whether it has the focus.
    ///
    /// Write `pose` to move what is drawn, background and label: a row-major 2x3 matrix in GUI
    /// pixels from the button's centre, the identity on entry (`[s, 0, 0, 0, s, 0]` scales it by
    /// `s` about its centre); one with a non-finite value is ignored. Presses still go by `rect`.
    /// Write `highlighted` for whether the highlighted sprite is drawn (vanilla's
    /// `isHoveredOrFocused`; an inactive button has none). Set `sprite` to the id of a GUI sprite to
    /// draw as its background instead (`mymod:widget/button`), nine-sliced as its `gui.scaling`
    /// says; one the atlas lacks is ignored. Set `hidden` to draw nothing of it: it still takes
    /// presses, so a mod can draw its own in `screen_render_post`. Every listener sees what the
    /// ones before it wrote. Not asked for buttons that draw only an icon of their own (the recipe
    /// book's, the beacon's, page arrows), tabs, sliders and check boxes. No host: it fires while
    /// the screen draws. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_render::button_hooks::native_button_draw",
        neoforge = "none (vanilla AbstractButton.extractWidgetRenderState)"
    )]
    fn button_draw(
        button: u64,
        label: &str,
        rect: [f32; 4],
        active: bool,
        hovered: bool,
        focused: bool,
        pose: &mut [f32; 6],
        highlighted: &mut bool,
        sprite: &mut Option<String>,
        hidden: &mut bool,
    );
}
