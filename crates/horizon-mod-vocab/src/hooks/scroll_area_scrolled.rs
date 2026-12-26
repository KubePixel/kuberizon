//! The `scroll_area_scrolled` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The wheel turned over a list (`AbstractScrollArea.mouseScrolled` calling `setScrollAmount`).
    /// `area`, `scroll` and `max` are those of `scroll_area_frame`, which also says which lists
    /// answer. `target` is where vanilla scrolls to, before it is kept inside `0..=max`: `scroll`
    /// less the wheel's step times the list's rate. Write another target, or None to leave the list
    /// where it is, for example to turn `target - scroll` into a speed that `scroll_area_frame`
    /// spends. Dragging the scrollbar does not ask. No host. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_render::scroll_hooks::native_scroll_area_scrolled",
        neoforge = "none (vanilla AbstractScrollArea.mouseScrolled)"
    )]
    fn scroll_area_scrolled(area: u64, scroll: f32, max: f32, target: &mut Option<f32>);
}
