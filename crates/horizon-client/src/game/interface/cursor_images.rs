//! The mouse pointer on the window: the system's cursor of the shape a frame asked for, or the
//! picture a mod gave that shape (`ClientHost::set_cursor_image`).
use super::*;
use horizon_client::widgets::Cursor;
use mod_api::CursorImage;
use std::sync::Arc;
use winit::window::{CursorIcon, CustomCursor, CustomCursorSource};

/// The pictures ready to show: an animation's frames come round again.
const READY: usize = 64;

/// A shape and its picture.
type Shown = (Cursor, Option<Arc<CursorImage>>);

#[derive(Default)]
pub(in crate::game) struct CursorImages {
    images: HashMap<Cursor, Arc<CursorImage>>,
    ready: Vec<(Arc<CursorImage>, CustomCursor)>,
    wanted: Shown,
    /// What the window has.
    shown: Shown,
}

fn source(image: &CursorImage) -> Option<CustomCursorSource> {
    let ([w, h], [x, y]) = (image.size, image.hotspot);
    CustomCursor::from_rgba(image.rgba.clone(), w, h, x, y).ok()
}

impl CursorImages {
    pub(in crate::game) fn set(&mut self, shape: Cursor, image: Option<&CursorImage>) -> bool {
        match image {
            None => _ = self.images.remove(&shape),
            Some(image) if self.images.get(&shape).is_some_and(|i| **i == *image) => {}
            Some(image) if image.size.contains(&0) || source(image).is_none() => return false,
            Some(image) => _ = self.images.insert(shape, Arc::new(image.clone())),
        }
        true
    }
    pub(super) fn want(&mut self, shape: Cursor) {
        self.wanted = (shape, self.images.get(&shape).cloned());
    }
    /// The pointer for `horizon-ctl status`.
    pub(in crate::game) fn status(&self) -> serde_json::Value {
        let (shape, image) = &self.wanted;
        serde_json::json!({
            "shape": format!("{shape:?}"),
            "image": image.as_ref().map(|i| serde_json::json!({
                "size": i.size,
                "hotspot": i.hotspot,
                "crc32": crc32fast::hash(&i.rgba),
            })),
        })
    }
}

fn icon(shape: Cursor) -> CursorIcon {
    match shape {
        Cursor::PointingHand => CursorIcon::Pointer,
        Cursor::Ibeam => CursorIcon::Text,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::ResizeNs => CursorIcon::NsResize,
        Cursor::ResizeEw => CursorIcon::EwResize,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::ResizeAll => CursorIcon::AllScroll,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::Busy => CursorIcon::Wait,
        Cursor::ResizeNwse => CursorIcon::NwseResize,
        Cursor::ResizeNesw => CursorIcon::NeswResize,
        _ => CursorIcon::Default,
    }
}

impl Game<'_> {
    /// `GuiGraphicsExtractor.applyCursor` -> `Window.selectCursor` at the end
    /// of a frame: the cursor the frame's widgets asked for.
    pub(in crate::game) fn apply_cursor_icon(&mut self) {
        let mut shape = horizon_client::widgets::take_cursor();
        if !self.keyboard_mouse {
            return;
        }
        if !self.settings.allow_cursor_changes {
            shape = Cursor::Arrow;
        } else {
            // The widgets under the keyboard's hidden pointer aren't under the
            // mouse (`handleCursor` asks only for a hovered widget).
            if self.key_focus_driving() {
                shape = Cursor::Arrow;
            }
            if !self.captured {
                self.native_pointer_shape(mod_api::__private::PointerShapeCall {
                    shape: &mut shape,
                });
            }
        }
        self.cursor_images.want(shape);
    }
    /// Sets the wanted cursor on the window, only when it changes. A picture becomes a cursor
    /// through the event loop.
    pub(in crate::game) fn show_cursor_icon(&mut self, event_loop: &dyn EventLoopCtl) {
        let cursors = &mut self.cursor_images;
        if cursors.wanted == cursors.shown {
            return;
        }
        let cursor = match &cursors.wanted {
            (shape, None) => Some(winit::window::Cursor::Icon(icon(*shape))),
            (_, Some(image)) => {
                if !cursors.ready.iter().any(|(i, _)| i == image) {
                    let made = source(image).and_then(|s| event_loop.custom_cursor(s));
                    if cursors.ready.len() == READY {
                        cursors.ready.remove(0);
                    }
                    cursors.ready.extend(made.map(|made| (image.clone(), made)));
                }
                let ready = cursors.ready.iter().find(|(i, _)| i == image);
                ready.map(|(_, cursor)| cursor.clone().into())
            }
        };
        if let (Some(window), Some(cursor)) = (&self.window, cursor) {
            window.set_cursor(cursor);
        }
        cursors.shown = cursors.wanted.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{ClientHost, Hooks, ModEntry, PointerShape, PointerShapeEvent};

    #[test]
    fn a_shape_shows_the_picture_it_was_given_until_it_is_taken_away() {
        let mut cursors = CursorImages::default();
        let image = |v: u8, size: [u16; 2]| CursorImage::new(vec![v; 64], size, [1, 2]);
        assert!(cursors.set(Cursor::Custom(3), Some(&image(9, [4, 4]))));
        cursors.want(Cursor::Custom(3));
        let status = cursors.status();
        assert_eq!(status["shape"], "Custom(3)");
        assert_eq!(status["image"]["size"], serde_json::json!([4, 4]));
        assert_eq!(status["image"]["hotspot"], serde_json::json!([1, 2]));
        // Refused, and the one before stays: too few bytes, no size, a hot spot outside.
        for bad in [
            image(1, [5, 4]),
            image(1, [0, 0]),
            CursorImage::new(vec![1; 64], [4, 4], [4, 0]),
        ] {
            assert!(!cursors.set(Cursor::Custom(3), Some(&bad)));
        }
        cursors.want(Cursor::Custom(3));
        assert_eq!(cursors.status(), status);
        assert!(cursors.set(Cursor::Custom(3), None));
        cursors.want(Cursor::Custom(3));
        assert_eq!(cursors.status()["image"], serde_json::Value::Null);
    }

    struct Hold;
    #[mod_api::__subscriptions]
    impl Hooks for Hold {
        fn pointer_shape(&self, _: &dyn ClientHost, event: &mut PointerShapeEvent<'_>) {
            if *event.shape == PointerShape::PointingHand {
                *event.shape = PointerShape::Grabbing;
            }
        }
    }

    /// `pointer_shape` changes what the frame asked for, and not with Allow Cursor Changes off.
    #[test]
    #[ignore = "daily"]
    fn a_mod_changes_the_pointers_shape_after_a_frame() {
        let mods = vec![ModEntry::new("hold", Box::new(Hold))];
        let run = |game: &mut Game<'_>| {
            game.keyboard_mouse = true;
            for (asked, allowed, shown) in [
                (Cursor::PointingHand, true, "Grabbing"),
                (Cursor::Ibeam, true, "Ibeam"),
                (Cursor::PointingHand, false, "Arrow"),
            ] {
                game.settings.allow_cursor_changes = allowed;
                horizon_client::widgets::request_cursor(asked);
                game.apply_cursor_icon();
                assert_eq!(game.cursor_images.status()["shape"], shown);
            }
        };
        mod_platform::testing::with_mods(mods.into(), || {
            crate::game::native_entity_refs::tests::with_client_game(run)
        });
    }
}
