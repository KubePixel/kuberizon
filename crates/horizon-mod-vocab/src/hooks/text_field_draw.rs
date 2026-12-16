//! The `text_field_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A text field of the game's own screens (`EditBox.renderWidget`: the chat input, the
    /// command block's command and previous output, the anvil's name, search boxes, world and
    /// server names, and the fields mods draw with `DrawContext::widget_text_field` before
    /// `screen_render_post`) was drawn this frame.
    /// Client side, once per field per frame, after the open screen drew itself and before
    /// `screen_render_post`, in the order the fields were drawn. `field` is the field as it drew
    /// (value, cursor, selection anchor, scroll, rect, focus, caret blink, text colour ARGB,
    /// hint, suggestion, bordered, and `spans`: the formatter's colours over the whole value, a
    /// chat or command block command's argument colours), `layout` the first shown character and the GUI x
    /// of each shown character boundary, and `id` the field's id: the same each frame while the
    /// screen draws the same fields (from the field's narrator name and its place among the
    /// fields of that name), so keep per-field state under it, keyed with the screen.
    /// Draw the field yourself with `draw` (`gui_paint` with `GuiDraw::Push` for a scaled or
    /// moved string, `gui_nine_slice` for its frame) and set `canceled` to take the stock
    /// drawing out. Limits: what mods draw here lands over the whole screen, its tooltips
    /// included, not in the field's place in the draw order; the stock drawing is still
    /// built, and a cancel collapses it.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "canceled",
        neoforge = "none (a mixin cancels EditBox.renderWidget at HEAD)",
        cancellable = true
    )]
    fn text_field_draw();
}
