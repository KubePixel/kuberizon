//! `button_draw` and `button_pressed` on the shared button drawers.
use super::*;
use crate::text::Text;
use mod_api::{ButtonDrawEvent, ButtonPressedEvent, Hooks, ModEntry};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Wish {
    pose: Option<[f32; 6]>,
    highlighted: Option<bool>,
    hidden: bool,
    drawn: Vec<(u64, String, [f32; 4], [bool; 3])>,
    pressed: Vec<(u64, String, [f32; 4])>,
}
struct Bouncy(Arc<Mutex<Wish>>);
#[mod_api::__subscriptions]
impl Hooks for Bouncy {
    fn button_draw(&self, event: &mut ButtonDrawEvent<'_>) {
        let mut wish = self.0.lock().unwrap();
        wish.drawn.push((
            event.button,
            event.label.to_owned(),
            event.rect,
            [event.active, event.hovered, event.focused],
        ));
        if let Some(pose) = wish.pose {
            *event.pose = pose;
        }
        if let Some(on) = wish.highlighted {
            event.highlighted = on;
        }
        event.hidden = wish.hidden;
    }
    fn button_pressed(&self, event: &mut ButtonPressedEvent<'_>) {
        self.0
            .lock()
            .unwrap()
            .pressed
            .push((event.button, event.label.to_owned(), event.rect));
    }
}

fn atlas() -> HudAtlas {
    HudAtlas::build(&horizon_assets::resource_source::ResourceSource::directory(
        std::path::Path::new("/nonexistent/horizon-test-assets").to_owned(),
    ))
    .unwrap()
}
/// A frame of one `label` button at (10, 20), 100 by 20.
fn frame(atlas: &HudAtlas, label: &str, active: bool, hover: bool) -> HudBatch {
    let mut batch = HudBatch::scratch([854, 480]);
    let label = Text::literal(label);
    crate::ui::button(
        &mut batch, atlas, 10.0, 20.0, 100.0, 20.0, &label, active, hover,
    );
    end_frame();
    batch
}
fn with_bouncy(check: impl FnOnce(&HudAtlas, &Mutex<Wish>)) {
    let wish: Arc<Mutex<Wish>> = Arc::default();
    let mods = vec![ModEntry::new("bouncy", Box::new(Bouncy(wish.clone())))].into();
    mod_platform::testing::with_mods(mods, || check(&atlas(), &wish));
}

#[test]
fn a_mod_scales_a_button_about_its_centre_and_hides_it() {
    let plain = frame(&atlas(), "Done", true, false);
    with_bouncy(|atlas, wish| {
        let same = frame(atlas, "Done", true, false);
        let at = |b: &HudBatch| b.vertices.iter().map(|v| v.pos).collect::<Vec<_>>();
        assert_eq!(at(&same), at(&plain), "nothing answered, nothing moved");
        // Half again as big and 3 px down, about (60, 30).
        wish.lock().unwrap().pose = Some([1.5, 0.0, 0.0, 0.0, 1.5, 3.0]);
        let scaled = at(&frame(atlas, "Done", true, false));
        assert_eq!(scaled.len(), plain.vertices.len());
        for (scaled, [x, y]) in scaled.iter().zip(at(&plain)) {
            let wanted = [60.0 + (x - 60.0) * 1.5, 33.0 + (y - 30.0) * 1.5];
            assert!((scaled[0] - wanted[0]).abs() < 1e-3 && (scaled[1] - wanted[1]).abs() < 1e-3);
        }
        wish.lock().unwrap().hidden = true;
        let hidden = at(&frame(atlas, "Done", true, false));
        assert!(hidden.iter().all(|p| *p == [0.0, 0.0]));
    });
}

/// `AbstractButton.setOverrideRenderHighlightedSprite`: a hovered button keeps the plain sprite.
#[test]
fn a_mod_overrides_the_highlighted_sprite_of_an_active_button_only() {
    with_bouncy(|_, wish| {
        let sprite = |active, hovered| {
            button_look("Done", [0.0, 0.0, 200.0, 20.0], active, hovered, false).sprite
        };
        assert_eq!(sprite(true, true), "gui/sprites/widget/button_highlighted");
        assert_eq!(sprite(true, false), "gui/sprites/widget/button");
        wish.lock().unwrap().highlighted = Some(false);
        assert_eq!(sprite(true, true), "gui/sprites/widget/button");
        wish.lock().unwrap().highlighted = Some(true);
        assert_eq!(sprite(true, false), "gui/sprites/widget/button_highlighted");
        assert_eq!(sprite(false, false), "gui/sprites/widget/button_disabled");
        end_frame();
    });
}

/// A cycle button keeps its number as its value changes; two of one label have two.
#[test]
fn a_button_keeps_its_number_and_a_press_names_it() {
    with_bouncy(|atlas, wish| {
        frame(atlas, "Difficulty: Easy", true, true);
        frame(atlas, "Difficulty: Hard", true, false);
        frame(atlas, "Done", false, false);
        let drawn = std::mem::take(&mut wish.lock().unwrap().drawn);
        assert_eq!(drawn[0].0, drawn[1].0);
        assert_ne!(drawn[0].0, drawn[2].0);
        assert_eq!(drawn[0].2, [10.0, 20.0, 100.0, 20.0]);
        assert_eq!(drawn[0].3, [true, true, false]);
        assert_eq!(drawn[2].3, [false, false, false]);
        let twice = |label| button_look(label, [0.0; 4], true, false, false);
        twice("Edit");
        twice("Edit");
        end_frame();
        let drawn = std::mem::take(&mut wish.lock().unwrap().drawn);
        assert_ne!(drawn[0].0, drawn[1].0);

        frame(atlas, "Done", true, false);
        pressed_at((9.9, 25.0));
        pressed_at((110.0, 25.0));
        assert!(wish.lock().unwrap().pressed.is_empty(), "beside it");
        pressed_at((10.0, 39.9));
        let id = wish.lock().unwrap().drawn[0].0;
        let rect = [10.0, 20.0, 100.0, 20.0];
        assert_eq!(
            wish.lock().unwrap().pressed,
            [(id, "Done".to_owned(), rect)]
        );
        // An inactive button takes no press.
        frame(atlas, "Done", false, false);
        pressed_at((50.0, 30.0));
        assert_eq!(wish.lock().unwrap().pressed.len(), 1);
    });
}

/// A button built into a draw list (`screen_draw`) is posed where the list is painted.
#[test]
fn a_button_in_a_draw_list_is_posed_too() {
    use crate::screen_draw::{Draw, Measure, button, paint};
    let draw = |atlas: &HudAtlas| {
        let (mut list, mut batch) = (Vec::new(), HudBatch::scratch([854, 480]));
        let m = Measure(&atlas.font);
        let label = Text::literal("Done");
        button(&mut list, &m, &label, 10, 20, 100, 20, true, false, 0);
        list.push(Draw::Fill {
            x0: 0,
            y0: 0,
            x1: 1,
            y1: 1,
            color: -1,
        });
        paint(&mut batch, atlas, &list);
        end_frame();
        batch.vertices.iter().map(|v| v.pos).collect::<Vec<_>>()
    };
    let plain = draw(&atlas());
    with_bouncy(|atlas, wish| {
        assert_eq!(draw(atlas), plain);
        wish.lock().unwrap().pose = Some([1.0, 0.0, 7.0, 0.0, 1.0, 0.0]);
        let moved = draw(atlas);
        // The button moved, what is drawn after it did not.
        assert_eq!(moved.last(), plain.last());
        assert_eq!(moved[0], [plain[0][0] + 7.0, plain[0][1]]);
    });
}

/// A button of a draw list tells the pointer over it from the keyboard's focus on it.
#[test]
fn a_button_in_a_draw_list_tells_hover_from_focus() {
    use crate::screen_draw::{Measure, focusable_button};
    with_bouncy(|atlas, wish| {
        let (m, label) = (Measure(&atlas.font), Text::literal("Done"));
        for (hovered, focused) in [(true, false), (false, true), (false, false)] {
            let mut list = Vec::new();
            let state = (hovered, focused);
            focusable_button(&mut list, &m, &label, [10, 20, 100, 20], true, state, 0);
            let drawn = wish.lock().unwrap().drawn.pop().unwrap();
            assert_eq!(drawn.3, [true, hovered, focused]);
            // `isHoveredOrFocused` picks the sprite.
            let highlighted = format!("{list:?}").contains("button_highlighted");
            assert_eq!(highlighted, hovered || focused);
        }
        end_frame();
    });
}
