//! The `widget_draw` hook for native mods (declared in `horizon-mod-vocab/src/hooks/`): where and
//! how strongly a screen's widgets, list rows and title pieces draw. Screens draw them with no game
//! at hand, so it is dispatched directly, with no host.
use crate::{hud::HudBatch, screen_draw::Draw};
use mod_api::{__private::WidgetDrawCall, HookId, WidgetKind};
use std::cell::RefCell;

/// Hook point for native mods (`widget_draw`, vanilla's `AbstractWidget.extractRenderState`).
#[inline(never)]
pub fn native_widget_draw(call: WidgetDrawCall<'_>) {
    mod_api::dispatch_widget_draw(call);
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
    ask(kind, id, label, rect)
}
/// The look of row `index` of a list, with all that is on it.
pub fn row(index: usize, label: &str, rect: [f32; 4]) -> Look {
    if !mod_api::__private::listened(HookId::WidgetDraw) {
        return Look::STILL;
    }
    ask(WidgetKind::Row, index as u64, label, rect)
}
fn ask(kind: WidgetKind, widget: u64, label: &str, rect: [f32; 4]) -> Look {
    let (mut pose, mut alpha) = (IDENTITY, 1.0);
    native_widget_draw(WidgetDrawCall {
        kind,
        widget,
        label,
        rect,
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
}

#[cfg(test)]
#[path = "widget_hooks_tests.rs"]
mod tests;
