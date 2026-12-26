//! The `scroll_area_scroller` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The scrollbar of a list is about to be drawn (`AbstractScrollArea.extractScrollbar`).
    /// `area`, `scroll` and `max` are those of `scroll_area_frame`, which also says which lists
    /// answer; a list with nothing to scroll has no scrollbar. `top` and `bottom` bound its track.
    /// `y` and `height` arrive as vanilla's `scrollBarY()` and `scrollerHeight()`: write them to move
    /// or squash the scroller, which is drawn nine-sliced. Only the drawing changes, the scrollbar is
    /// still grabbed anywhere on its track. A value that is not finite, or a negative height, is
    /// ignored. No host: it fires while the screen draws. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_render::scroll_hooks::native_scroll_area_scroller",
        neoforge = "none (vanilla AbstractScrollArea.extractScrollbar)"
    )]
    fn scroll_area_scroller(
        area: u64,
        scroll: f32,
        max: f32,
        top: f32,
        bottom: f32,
        y: &mut f32,
        height: &mut f32,
    );
}
