//! The scrolling hooks for native mods (`scroll_area_frame`, `scroll_area_scrolled`,
//! `scroll_area_scroller`, declared in `horizon-mod-vocab/src/hooks/`). Lists scroll inside screens
//! that have no game at hand, so each calls its dispatch directly, with no host.
//!
//! A list takes part by calling [`frame`] where it would keep its amount inside the content: that
//! gives it a number, and the other two hooks ask nothing about a list without one.
use mod_api::{
    __private::{ScrollAreaFrameCall, ScrollAreaScrolledCall, ScrollAreaScrollerCall},
    HookId,
};
use std::{cell::Cell, time::Instant};

/// Hook point for native mods (`scroll_area_frame`): a list is about to be drawn.
#[inline(never)]
pub fn native_scroll_area_frame(call: ScrollAreaFrameCall<'_>) {
    mod_api::dispatch_scroll_area_frame(call);
}

/// Hook point for native mods (`scroll_area_scrolled`, vanilla's
/// `AbstractScrollArea.mouseScrolled`): the wheel turned over a list.
#[inline(never)]
pub fn native_scroll_area_scrolled(call: ScrollAreaScrolledCall<'_>) {
    mod_api::dispatch_scroll_area_scrolled(call);
}

/// Hook point for native mods (`scroll_area_scroller`, vanilla's
/// `AbstractScrollArea.extractScrollbar`): a list's scroller is about to be drawn.
#[inline(never)]
pub fn native_scroll_area_scroller(call: ScrollAreaScrollerCall<'_>) {
    mod_api::dispatch_scroll_area_scroller(call);
}

thread_local! {
    /// When the last frame ended and how many ticks it took; None while no mod listens.
    static CLOCK: Cell<Option<(Instant, f32)>> = const { Cell::new(None) };
    static LAST_AREA: Cell<u64> = const { Cell::new(0) };
}

fn heard() -> bool {
    use mod_api::__private::listened;
    listened(HookId::ScrollAreaFrame)
        || listened(HookId::ScrollAreaScrolled)
        || listened(HookId::ScrollAreaScroller)
}

/// A frame was drawn: the time to the next one is its `delta`.
pub(crate) fn end_frame() {
    if !mod_api::__private::listened(HookId::ScrollAreaFrame) {
        return;
    }
    let now = Instant::now();
    CLOCK.with(|clock| {
        let ticks = clock
            .get()
            .map_or(0.0, |(last, _)| (now - last).as_secs_f32() * 20.0);
        clock.set(Some((now, ticks)));
    });
}

/// A list scrolled `amount` of `max` is about to be drawn: how far it is scrolled now. `area` is the
/// list's number, 0 until a mod listens.
pub fn frame(area: &mut u64, amount: f32, max: f32) -> f32 {
    let inside = amount.clamp(0.0, max);
    if !heard() {
        *area = 0;
        return inside;
    }
    if *area == 0 {
        *area = LAST_AREA.get() + 1;
        LAST_AREA.set(*area);
    }
    let mut scroll = inside;
    let delta = CLOCK.get().map_or(0.0, |(_, ticks)| ticks);
    native_scroll_area_frame(ScrollAreaFrameCall {
        area: *area,
        max,
        delta,
        scroll: &mut scroll,
    });
    if max > 0.0 && scroll.is_finite() {
        scroll
    } else {
        inside
    }
}

/// The wheel scrolls the list `area` from `amount` to `target`: where it goes.
pub fn wheeled(area: u64, amount: f32, target: f32, max: f32) -> f32 {
    let mut answer = Some(target);
    if area != 0 {
        native_scroll_area_scrolled(ScrollAreaScrolledCall {
            area,
            scroll: amount,
            max,
            target: &mut answer,
        });
    }
    match answer.filter(|v| v.is_finite()) {
        Some(target) => target.clamp(0.0, max),
        None => amount,
    }
}

/// The scroller of the list `area`, drawn at `thumb` (y, height).
pub fn scroller(
    area: u64,
    amount: f32,
    max: f32,
    (top, bottom): (f32, f32),
    thumb: (f32, f32),
) -> (f32, f32) {
    if area == 0 {
        return thumb;
    }
    let (mut y, mut height) = thumb;
    native_scroll_area_scroller(ScrollAreaScrollerCall {
        area,
        scroll: amount,
        max,
        top,
        bottom,
        y: &mut y,
        height: &mut height,
    });
    if y.is_finite() && height.is_finite() && height >= 0.0 {
        (y, height)
    } else {
        thumb
    }
}

#[cfg(test)]
#[path = "scroll_hooks_tests.rs"]
mod tests;
