//! The `widget_draw` hook for native mods (declared in `horizon-mod-vocab/src/hooks/`): where and
//! how strongly a screen's widgets, list rows and title pieces draw. Screens draw them with no game
//! at hand, so it is dispatched directly, with no host.
use crate::{hud::HudBatch, screen_draw::Draw};
use mod_api::{
    __private::{WidgetDrawCall, WidgetLayoutCall},
    HookId, WidgetKind,
};
use std::cell::RefCell;

/// Hook point for native mods (`widget_draw`, vanilla's `AbstractWidget.extractRenderState`).
#[inline(never)]
pub fn native_widget_draw(call: WidgetDrawCall<'_>) {
    mod_api::dispatch_widget_draw(call);
}

/// Hook point for native mods (`widget_layout`, a mod's setters on a screen's widgets).
#[inline(never)]
pub fn native_widget_layout(call: WidgetLayoutCall<'_>) {
    mod_api::dispatch_widget_layout(call);
}

/// Where a button of the title or pause screen goes once the mods answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub rect: [f32; 4],
    pub label: String,
    pub visible: bool,
    pub active: bool,
}

/// Whether a mod lays out the menus, so [`place`] is worth asking.
pub fn places() -> bool {
    mod_api::__private::listened(HookId::WidgetLayout)
}

/// The button `widget` of `screen`, which the game has at `rect`, as the mods' `widget_layout`
/// leave it.
pub fn place(
    screen: &str,
    size: (f32, f32),
    widget: &str,
    rect: [f32; 4],
    label: String,
) -> Placed {
    let mut placed = Placed {
        rect,
        label,
        visible: true,
        active: true,
    };
    native_widget_layout(WidgetLayoutCall {
        screen,
        size: [size.0.ceil(), size.1.ceil()],
        widget,
        rect: &mut placed.rect,
        label: &mut placed.label,
        visible: &mut placed.visible,
        active: &mut placed.active,
    });
    let [.., w, h] = placed.rect;
    if !placed.rect.iter().all(|v| v.is_finite()) || w <= 0.0 || h <= 0.0 {
        placed.rect = rect;
    }
    placed
}

/// A row-major 2x3 pose that moves nothing.
pub const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// `pose` when it is one and moves something.
pub fn moving(pose: [f32; 6]) -> Option<[f32; 6]> {
    (pose != IDENTITY && pose.iter().all(|v| v.is_finite())).then_some(pose)
}
/// An opacity a mod wrote, 1 for no number.
pub fn opacity(alpha: f32) -> f32 {
    if alpha.is_finite() {
        alpha.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

thread_local! {
    /// The kind and name of each widget of the frame being drawn. Empty while no mod listens.
    static DRAWN: RefCell<Vec<(WidgetKind, String)>> = const { RefCell::new(Vec::new()) };
    /// The box and look of each list of that frame.
    static LISTS: RefCell<Vec<([f32; 4], Look)>> = const { RefCell::new(Vec::new()) };
}

/// How a widget draws once the mods answered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// About `centre`, row-major 2x3; None leaves it where it is.
    pose: Option<[f32; 6]>,
    centre: [f32; 2],
    alpha: f32,
}

impl Look {
    const STILL: Self = Self {
        pose: None,
        centre: [0.0; 2],
        alpha: 1.0,
    };
    /// Whether no mod changed it.
    pub fn is_still(&self) -> bool {
        self.pose.is_none() && self.alpha == 1.0
    }
    /// Poses and fades what `batch` holds of the widget, drawn since vertex `start`.
    pub fn apply(&self, batch: &mut HudBatch, start: usize) {
        if let Some(pose) = self.pose {
            batch.pose_since(start, self.centre, pose);
        }
        batch.alpha_since(start, self.alpha);
    }
    /// The same for a draw list: what is pushed until [`Look::pop`].
    pub fn push(&self, out: &mut Vec<Draw>) {
        if !self.is_still() {
            out.push(Draw::PushPose {
                pose: self.pose,
                centre: self.centre,
                hidden: false,
                alpha: self.alpha,
            });
        }
    }
    pub fn pop(&self, out: &mut Vec<Draw>) {
        if !self.is_still() {
            out.push(Draw::PopPose);
        }
    }
}

/// The look of the `kind` widget `label` at `rect`, about to be drawn. Those that share a name
/// (the label up to a `: value`) are told apart by their order.
pub fn look(kind: WidgetKind, label: &str, rect: [f32; 4]) -> Look {
    named(kind, label, rect, false)
}
/// The look of the tab `label`, the open one when `selected`.
pub fn tab(label: &str, rect: [f32; 4], selected: bool) -> Look {
    named(WidgetKind::Tab, label, rect, selected)
}
/// The look of the list in the box `rect`, which its background, separators and scrollbar share:
/// the mods answer once a frame.
pub fn list(rect: [f32; 4]) -> Look {
    if !mod_api::__private::listened(HookId::WidgetDraw) {
        return Look::STILL;
    }
    drawn_list(|r| *r == rect).unwrap_or_else(|| {
        let look = look(WidgetKind::List, "", rect);
        LISTS.with_borrow_mut(|lists| lists.push((rect, look)));
        look
    })
}
/// The look of the list from `top` to `bottom`, if one was drawn: a scrollbar is not always one's.
pub(crate) fn list_between(top: f32, bottom: f32) -> Look {
    drawn_list(|r| r[1] == top && r[1] + r[3] == bottom).unwrap_or(Look::STILL)
}
fn drawn_list(is: impl Fn(&[f32; 4]) -> bool) -> Option<Look> {
    LISTS.with_borrow(|lists| lists.iter().find(|(r, _)| is(r)).map(|(_, look)| *look))
}
fn named(kind: WidgetKind, label: &str, rect: [f32; 4], selected: bool) -> Look {
    if !mod_api::__private::listened(HookId::WidgetDraw) {
        return Look::STILL;
    }
    let name = label.split(": ").next().unwrap_or_default();
    let id = DRAWN.with_borrow_mut(|drawn| {
        let same = |w: &&(WidgetKind, String)| w.0 == kind && w.1 == name;
        let n = drawn.iter().filter(same).count();
        drawn.push((kind, name.to_owned()));
        crate::ui::text_field_id(name, n)
    });
    ask(kind, id, label, rect, selected)
}
/// The look of row `index` of a list, with all that is on it.
pub fn row(index: usize, label: &str, rect: [f32; 4]) -> Look {
    if !mod_api::__private::listened(HookId::WidgetDraw) {
        return Look::STILL;
    }
    ask(WidgetKind::Row, index as u64, label, rect, false)
}
fn ask(kind: WidgetKind, widget: u64, label: &str, rect: [f32; 4], selected: bool) -> Look {
    let (mut pose, mut alpha) = (IDENTITY, 1.0);
    native_widget_draw(WidgetDrawCall {
        kind,
        widget,
        label,
        rect,
        selected,
        pose: &mut pose,
        alpha: &mut alpha,
    });
    let [x, y, w, h] = rect;
    Look {
        pose: moving(pose),
        centre: [x + w / 2.0, y + h / 2.0],
        alpha: opacity(alpha),
    }
}

/// A new frame was drawn.
pub(crate) fn end_frame() {
    DRAWN.with_borrow_mut(Vec::clear);
    LISTS.with_borrow_mut(Vec::clear);
}

#[cfg(test)]
#[path = "widget_hooks_tests.rs"]
mod tests;
