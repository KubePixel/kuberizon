//! `widget_draw` on the shared widget drawers, lists and draw lists.
use super::*;
use crate::{hud::HudAtlas, text::Text};
use mod_api::{Hooks, ModEntry, WidgetDrawEvent};
use std::sync::{Arc, Mutex};

type Drawn = (WidgetKind, u64, String, [f32; 4]);
/// What it answers for one kind, and what it was asked about.
#[derive(Default)]
struct Wish {
    answer: Option<(WidgetKind, [f32; 6], f32)>,
    drawn: Vec<Drawn>,
}
struct Opening(Arc<Mutex<Wish>>);
#[mod_api::__subscriptions]
impl Hooks for Opening {
    fn widget_draw(&self, event: &mut WidgetDrawEvent<'_>) {
        let mut wish = self.0.lock().unwrap();
        let label = event.label.to_owned();
        wish.drawn
            .push((event.kind, event.widget, label, event.rect));
        if let Some((_, pose, alpha)) = wish.answer.filter(|a| a.0 == event.kind) {
            (*event.pose, event.alpha) = (pose, alpha);
        }
    }
}
fn atlas() -> HudAtlas {
    let mut atlas = HudAtlas::build(&horizon_assets::resource_source::ResourceSource::directory(
        std::path::Path::new("/nonexistent/horizon-test-assets").to_owned(),
    ))
    .unwrap();
    for (name, w, h) in [
        ("gui/menu_list_background", 32, 32),
        ("gui/header_separator", 32, 2),
        ("gui/footer_separator", 32, 2),
        ("gui/sprites/widget/scroller_background", 6, 32),
        ("gui/sprites/widget/scroller", 6, 32),
        ("gui/sprites/widget/button", 200, 20),
        ("icon", 15, 15),
    ] {
        let (u0, v0, u1, v1) = (0.0, 0.0, 1.0, 1.0);
        let sprite = crate::hud::Rect {
            u0,
            v0,
            u1,
            v1,
            w,
            h,
        };
        atlas.sprites.insert(name.into(), sprite);
    }
    atlas
}
fn with_opening(check: impl FnOnce(&HudAtlas, &Mutex<Wish>)) {
    let wish: Arc<Mutex<Wish>> = Arc::default();
    let mods = vec![ModEntry::new("opening", Box::new(Opening(wish.clone())))].into();
    mod_platform::testing::with_mods(mods, || check(&atlas(), &wish));
}
/// Each vertex's place and opacity.
fn seen(batch: &HudBatch) -> Vec<([f32; 2], u32)> {
    let of = |v: &crate::hud::HudVertex| (v.pos, v.color >> 24);
    batch.vertices.iter().map(of).collect()
}

/// Half as strong and 15 pixels low, whichever way the button is drawn.
#[test]
fn a_mod_moves_and_fades_buttons_and_sliders() {
    use crate::screen_draw::{Measure, button, paint};
    let label = Text::literal("FOV: 70");
    let direct = |atlas: &HudAtlas, batch: &mut HudBatch| {
        crate::ui::button(batch, atlas, 10.0, 20.0, 100.0, 20.0, &label, true, false);
    };
    let listed = |atlas: &HudAtlas, batch: &mut HudBatch| {
        let mut list = Vec::new();
        let m = Measure(&atlas.font);
        button(&mut list, &m, &label, 10, 20, 100, 20, true, false, 0);
        paint(batch, atlas, &list);
    };
    let slider = |atlas: &HudAtlas, batch: &mut HudBatch| {
        crate::ui::slider(
            batch, atlas, 10.0, 20.0, 100.0, &label, 0.5, false, true, false,
        );
    };
    type Drawer<'a> = &'a dyn Fn(&HudAtlas, &mut HudBatch);
    let cases: [(WidgetKind, Drawer<'_>); 3] = [
        (WidgetKind::Button, &direct),
        (WidgetKind::Button, &listed),
        (WidgetKind::Slider, &slider),
    ];
    let frame = |atlas: &HudAtlas, draw: Drawer<'_>| {
        let mut batch = HudBatch::scratch([854, 480]);
        draw(atlas, &mut batch);
        end_frame();
        seen(&batch)
    };
    for (kind, draw) in cases {
        let plain = frame(&atlas(), draw);
        assert!(!plain.is_empty());
        with_opening(|atlas, wish| {
            assert_eq!(frame(atlas, draw), plain, "nothing answered");
            let low = [1.0, 0.0, 0.0, 0.0, 1.0, 15.0];
            wish.lock().unwrap().answer = Some((kind, low, 0.5));
            for ((at, alpha), (was, strong)) in frame(atlas, draw).iter().zip(&plain) {
                assert_eq!(*at, [was[0], was[1] + 15.0]);
                assert!(alpha.abs_diff(strong / 2) <= 1, "{alpha} of {strong}");
            }
            // No numbers: where it is, as strong as it is.
            wish.lock().unwrap().answer = Some((kind, [f32::NAN; 6], f32::NAN));
            assert_eq!(frame(atlas, draw), plain);
            let drawn = &wish.lock().unwrap().drawn;
            assert_eq!(drawn.len(), 3);
            assert!(drawn.iter().all(|d| *d == drawn[0]), "one number a widget");
            assert_eq!(drawn[0].2, "FOV: 70");
            assert_eq!(drawn[0].3, [10.0, 20.0, 100.0, 20.0]);
        });
    }
}

/// The scissor of what a pose moves goes along: twice as big about (100, 50).
#[test]
fn a_posed_scissor_keeps_round_what_it_cut() {
    use crate::hud::Blend;
    let mut batch = HudBatch::scratch([800, 400]);
    batch.scale = 2.0;
    let atlas = atlas();
    batch.fill(&atlas, 90.0, 40.0, 10.0, 10.0, u32::MAX);
    let end = batch.vertices.len() as u32;
    batch.blends.push((0..end, Blend::Depth([180, 80, 20, 20])));
    batch.pose_since(0, [100.0, 50.0], [2.0, 0.0, 0.0, 0.0, 2.0, 5.0]);
    assert_eq!(batch.vertices[0].pos, [80.0, 35.0]);
    assert_eq!(batch.blends[0].1, Blend::Depth([160, 70, 40, 40]));
}

/// A list's background, separators and scrollbar take one answer; a scrollbar of nothing that was
/// drawn as a list takes none. A tab says whether it is the open one.
#[test]
fn a_list_is_asked_about_once_and_fades_whole() {
    let frame = |atlas: &HudAtlas, top: f32| {
        let mut batch = HudBatch::scratch([400, 300]);
        crate::ui::list_background(&mut batch, atlas, top, 200.0, false);
        crate::ui::separators(&mut batch, atlas, top, 200.0, false);
        let own = batch.vertices.len();
        crate::ui::scrollbar(&mut batch, atlas, 300.0, 30.0, 200.0, 900.0, 0.0);
        end_frame();
        let mut seen = seen(&batch);
        (seen.split_off(own), seen)
    };
    let (bar, own) = frame(&atlas(), 30.0);
    assert!(!bar.is_empty() && !own.is_empty());
    with_opening(|atlas, wish| {
        let gone = [1.0, 0.0, 0.0, 0.0, 1.0, 7.0];
        wish.lock().unwrap().answer = Some((WidgetKind::List, gone, 0.0));
        let (faded_bar, faded) = frame(atlas, 30.0);
        for (now, was) in faded.iter().zip(&own).chain(faded_bar.iter().zip(&bar)) {
            assert_eq!(*now, ([was.0[0], was.0[1] + 7.0], 0));
        }
        let drawn = std::mem::take(&mut wish.lock().unwrap().drawn);
        let [(kind, _, label, rect)] = &drawn[..] else {
            panic!("{drawn:?}");
        };
        assert_eq!((*kind, label.as_str()), (WidgetKind::List, ""));
        assert_eq!(*rect, [0.0, 30.0, 400.0, 170.0]);
        assert_eq!(frame(atlas, 40.0).0, bar, "another box's scrollbar");
    });
}

/// The picture of an icon button goes with it.
#[test]
fn an_icon_moves_with_its_button() {
    let frame = |atlas: &HudAtlas| {
        let mut batch = HudBatch::scratch([400, 300]);
        crate::ui::icon_button(
            &mut batch,
            atlas,
            [10.0, 20.0, 20.0, 20.0],
            "icon",
            true,
            false,
        );
        batch.fill(atlas, 0.0, 0.0, 1.0, 1.0, u32::MAX);
        end_frame();
        seen(&batch)
    };
    let plain = frame(&atlas());
    with_opening(|atlas, wish| {
        let low = [1.0, 0.0, 0.0, 0.0, 1.0, 15.0];
        wish.lock().unwrap().answer = Some((WidgetKind::Button, low, 1.0));
        let moved = frame(atlas);
        let of_button = plain.len() - 6;
        assert!(of_button > 6);
        for (i, (now, was)) in moved.iter().zip(&plain).enumerate() {
            let down = if i < of_button { 15.0 } else { 0.0 };
            assert_eq!(now.0, [was.0[0], was.0[1] + down], "{i}");
        }
        assert_eq!(wish.lock().unwrap().drawn.len(), 1);
    });
}
