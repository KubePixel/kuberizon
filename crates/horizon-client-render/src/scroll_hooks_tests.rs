//! The scrolling hooks on `ui::Scroll`: a list 10..110 holding 300 pixels scrolls up to 200.
use super::*;
use crate::{
    hud::{HudAtlas, HudBatch, Rect},
    ui::{Scroll, scrollbar},
};
use mod_api::{
    Hooks, ModEntry, ScrollAreaFrameEvent, ScrollAreaScrolledEvent, ScrollAreaScrollerEvent,
};
use std::sync::{Arc, Mutex};

const LIST: (f32, f32, f32) = (10.0, 110.0, 300.0);

#[derive(Default)]
struct Wish {
    /// Added to the list each frame.
    push: f32,
    keep_wheel: bool,
    squash: bool,
    frames: Vec<(u64, f32, f32)>,
    wheel: Vec<(u64, f32, f32, Option<f32>)>,
    bars: Vec<[f32; 6]>,
}
struct Glide(Arc<Mutex<Wish>>);
#[mod_api::__subscriptions]
impl Hooks for Glide {
    fn scroll_area_frame(&self, event: &mut ScrollAreaFrameEvent) {
        let mut wish = self.0.lock().unwrap();
        wish.frames.push((event.area, event.scroll, event.max));
        event.scroll += wish.push;
    }
    fn scroll_area_scrolled(&self, event: &mut ScrollAreaScrolledEvent<'_>) {
        let mut wish = self.0.lock().unwrap();
        wish.wheel
            .push((event.area, event.scroll, event.max, *event.target));
        if wish.keep_wheel {
            *event.target = None;
        }
    }
    fn scroll_area_scroller(&self, event: &mut ScrollAreaScrollerEvent) {
        let mut wish = self.0.lock().unwrap();
        let (y, height) = (event.y, event.height);
        let track = [event.scroll, event.max, event.top, event.bottom];
        wish.bars
            .push([track[0], track[1], track[2], track[3], y, height]);
        if wish.squash {
            event.height = height / 2.0;
        }
    }
}
/// The scroller's top and bottom as drawn.
fn drawn(scroll: Scroll) -> (f32, f32) {
    let missing = std::path::Path::new("/nonexistent/horizon-test-assets").to_owned();
    let source = horizon_assets::resource_source::ResourceSource::directory(missing);
    let mut atlas = HudAtlas::build(&source).unwrap();
    // Only the scroller's sprite, so all that is drawn is the scroller.
    let sprite = Rect {
        u1: 1.0,
        v1: 1.0,
        w: 6,
        h: 32,
        ..Default::default()
    };
    (atlas.sprites).insert("gui/sprites/widget/scroller".into(), sprite);
    let mut batch = HudBatch::scratch([854, 480]);
    let (top, bottom, content) = LIST;
    scrollbar(&mut batch, &atlas, 100.0, top, bottom, content, scroll);
    let ys = batch.vertices.iter().map(|v| v.pos[1]);
    (
        ys.clone().fold(f32::MAX, f32::min),
        ys.fold(f32::MIN, f32::max),
    )
}

#[test]
fn a_mod_glides_a_list_past_its_end_and_squashes_the_scroller() {
    let (top, bottom, content) = LIST;
    let mut stock = Scroll::default();
    stock.wheel(-2.0, 18.0, top, bottom, content);
    stock.amount += 1000.0;
    stock.frame(top, bottom, content);
    assert_eq!(stock.amount, 200.0, "no mod: kept inside");

    let wish: Arc<Mutex<Wish>> = Arc::default();
    let mods = vec![ModEntry::new("glide", Box::new(Glide(wish.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        let mut list = Scroll::default();
        // Not drawn yet: the wheel is vanilla's.
        list.wheel(-1.0, 18.0, top, bottom, content);
        assert_eq!(list.amount, 18.0);
        assert!(wish.lock().unwrap().wheel.is_empty());
        list.frame(top, bottom, content);
        let (area, ..) = wish.lock().unwrap().frames[0];
        assert_eq!(wish.lock().unwrap().frames, [(area, 18.0, 200.0)]);
        assert_eq!(list.amount, 18.0);

        // The mod takes the wheel and moves the list itself, past the top.
        wish.lock().unwrap().keep_wheel = true;
        list.wheel(-2.0, 18.0, top, bottom, content);
        assert_eq!(list.amount, 18.0);
        let asked = (area, 18.0, 200.0, Some(54.0));
        assert_eq!(wish.lock().unwrap().wheel, [asked]);
        wish.lock().unwrap().push = -25.0;
        list.frame(top, bottom, content);
        assert_eq!(list.amount, -7.0);
        // The scroller: 100 * 100 / 300 = 33 high, never above the track.
        assert_eq!(drawn(list), (10.0, 43.0));
        wish.lock().unwrap().squash = true;
        assert_eq!(drawn(list), (10.0, 26.5));
        let bar = [-7.0, 200.0, 10.0, 110.0, 10.0, 33.0];
        assert_eq!(wish.lock().unwrap().bars, [bar, bar]);

        // Held there it stays, frame after frame: the mod moves it from inside the list.
        wish.lock().unwrap().push = -7.0;
        for _ in 0..2 {
            list.frame(top, bottom, content);
            assert_eq!(
                wish.lock().unwrap().frames.last(),
                Some(&(area, 0.0, 200.0))
            );
            assert_eq!(list.amount, -7.0);
        }
        // Left alone it is kept inside again, as is a list with nothing to scroll.
        wish.lock().unwrap().push = 0.0;
        list.frame(top, bottom, content);
        assert_eq!(list.amount, 0.0);
        wish.lock().unwrap().push = 9.0;
        list.frame(top, bottom, 100.0);
        assert_eq!(list.amount, 0.0);

        // Another list, opened anew, has a number of its own.
        Scroll::default().frame(top, bottom, content);
        assert_ne!(wish.lock().unwrap().frames.last().unwrap().0, area);
    });
}

#[test]
fn the_wheel_is_kept_inside_the_list() {
    assert_eq!(wheeled(0, 190.0, 226.0, 200.0), 200.0);
    assert_eq!(wheeled(0, 10.0, -8.0, 200.0), 0.0);
}
