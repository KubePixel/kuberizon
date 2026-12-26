//! The `scroll_area_frame` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A list that can scroll (`AbstractScrollArea`) is about to be drawn: once a frame, before its
    /// rows are placed. Lists that answer: the Options pages, Select World, Multiplayer, the pack
    /// lists, the game rules, the debug options, the statistics and server dialogs. Horizon's own
    /// settings pages, the Mods page, Realms, the superflat and biome editors and the social screen
    /// keep their stock scrolling and fire none of the `scroll_area_` hooks.
    ///
    /// `area` names the list: the same number each frame while it stays open and in the other two
    /// hooks, a new one when it is opened again, so keep its speed under it. `scroll` is how far it
    /// is scrolled in GUI pixels (`scrollAmount`) and `max` how far it can be (`maxScrollAmount`),
    /// 0 when everything fits and there is no scrollbar. `delta` is the time since the last frame in
    /// ticks of 50 ms, whatever the tick rate (`DeltaTracker.getRealtimeDeltaTicks`), 0 on the first
    /// frame.
    ///
    /// Write `scroll` to move the list. It arrives kept inside `0..=max`, as vanilla keeps it, and
    /// what you write may lie outside: the list then draws past its end for this frame, so remember
    /// how far past it is and bring it back over the next ones. A value that is not finite, or for a
    /// list with nothing to scroll, is ignored. Rows are drawn at whole pixels and take clicks where
    /// they are drawn. No host: it fires while the screen draws. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_render::scroll_hooks::native_scroll_area_frame",
        neoforge = "none (vanilla AbstractScrollArea.scrollAmount)"
    )]
    fn scroll_area_frame(area: u64, max: f32, delta: f32, scroll: &mut f32);
}
