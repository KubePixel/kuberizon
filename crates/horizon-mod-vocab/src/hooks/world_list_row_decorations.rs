//! Decorations and hover tooltips for the rows of the Select World screen.

pub trait Hooks {
    /// Draw over one visible row of the Select World list (`WorldSelectionList.WorldListEntry`),
    /// after the list draws its entries and before its tooltips. Does not run for worlds the search
    /// hides, rows scrolled out of view, or other pages such as Create New World.
    ///
    /// `level_id` is the world's folder under `saves` (`LevelSummary.getLevelId`), one per world,
    /// and `name` the name it shows, which two worlds can share. `rect` is the full scrolled row in
    /// GUI pixels, `[x, y, width, height]`, 270 by 36, and `visible_rect` its intersection with the
    /// list viewport. Draw using `rect` as the origin; drawing is clipped to `visible_rect`. To draw
    /// beside a row, or to take clicks on a decoration, keep its `rect` until `screen_render_post` or
    /// `screen_mouse_button_pressed_pre` of the screen `world_select`; canceling that press keeps the
    /// row from being selected.
    ///
    /// `mouse` is the pointer in the same GUI coordinates when inside `visible_rect`, otherwise
    /// `None`. If hovered, append lines to `tooltip` to show them at the pointer after the screen
    /// contents, below the row icon's own lines. Lines supplied when not hovered are ignored.
    #[hook(
        side = "client",
        contract = "collect",
        out = "tooltip",
        neoforge = "none (vanilla WorldSelectionList.WorldListEntry.extractContent)"
    )]
    fn world_list_row_decorations(
        level_id: &str,
        name: &str,
        rect: [f32; 4],
        visible_rect: [f32; 4],
        mouse: Option<[f32; 2]>,
        draw: &mut dyn DrawContext,
        tooltip: &mut Vec<Text>,
    );
}
