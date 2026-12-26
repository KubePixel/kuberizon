//! The button hooks for native mods (`button_draw`, `button_pressed`, declared in
//! `horizon-mod-vocab/src/hooks/`): every screen's buttons draw through here, the title's too, so
//! no game is at hand and each calls its dispatch directly, with no host.
use crate::hud::{HudAtlas, HudBatch};
use mod_api::HookId;
use std::{borrow::Cow, cell::RefCell};

/// Hook point for native mods (`button_draw`, vanilla's
/// `AbstractButton.extractWidgetRenderState`): a button is about to be drawn.
#[inline(never)]
pub fn native_button_draw(call: mod_api::__private::ButtonDrawCall<'_>) {
    mod_api::dispatch_button_draw(call);
}

/// Hook point for native mods (`button_pressed`, vanilla's `AbstractWidget.onClick` and
/// `AbstractButton.keyPressed`): an active button was pressed.
#[inline(never)]
pub fn native_button_pressed(call: mod_api::__private::ButtonPressedCall<'_>) {
    mod_api::dispatch_button_pressed(call);
}

/// A row-major 2x3 pose that moves nothing.
const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// A button drawn this frame, for the press that lands on it.
#[derive(Clone)]
struct Drawn {
    id: u64,
    label: String,
    rect: [f32; 4],
    active: bool,
}

thread_local! {
    /// The buttons of the frame being drawn and of the last one drawn. Empty while no mod listens.
    static DRAWN: RefCell<(Vec<Drawn>, Vec<Drawn>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

/// How a button draws once the mods answered.
#[derive(Clone, Debug, PartialEq)]
pub struct ButtonLook {
    /// The background's atlas sprite.
    pub sprite: Cow<'static, str>,
    pub hidden: bool,
    /// About `centre`, row-major 2x3; None leaves it where it is.
    pub pose: Option<[f32; 6]>,
    pub centre: [f32; 2],
}

/// The buttons that share a name are told apart by their order; a cycle button's name is its
/// label up to the value.
fn button_id(label: &str, before: &[Drawn]) -> u64 {
    let name = |label: &str| label.split(": ").next().unwrap_or_default().to_owned();
    let own = name(label);
    let n = before.iter().filter(|b| name(&b.label) == own).count();
    crate::ui::text_field_id(&own, n)
}

/// The look of the button `label` at `rect`, about to be drawn, after the mods' `button_draw`.
pub fn button_look(
    label: &str,
    rect: [f32; 4],
    active: bool,
    hovered: bool,
    focused: bool,
) -> ButtonLook {
    let sprite = |highlighted: bool| match (active, highlighted) {
        (false, _) => "gui/sprites/widget/button_disabled",
        (true, true) => "gui/sprites/widget/button_highlighted",
        (true, false) => "gui/sprites/widget/button",
    };
    let [x, y, w, h] = rect;
    let mut look = ButtonLook {
        sprite: Cow::Borrowed(sprite(hovered || focused)),
        hidden: false,
        pose: None,
        centre: [x + w / 2.0, y + h / 2.0],
    };
    let draws = mod_api::__private::listened(HookId::ButtonDraw);
    if !draws && !mod_api::__private::listened(HookId::ButtonPressed) {
        return look;
    }
    let id = DRAWN.with_borrow_mut(|(drawn, _)| {
        let id = button_id(label, drawn);
        drawn.push(Drawn {
            id,
            label: label.to_owned(),
            rect,
            active,
        });
        id
    });
    if !draws {
        return look;
    }
    let (mut pose, mut highlighted, mut own) = (IDENTITY, hovered || focused, None);
    native_button_draw(mod_api::__private::ButtonDrawCall {
        button: id,
        label,
        rect,
        active,
        hovered,
        focused: focused || crate::widgets::narration_focused(rect),
        pose: &mut pose,
        highlighted: &mut highlighted,
        sprite: &mut own,
        hidden: &mut look.hidden,
    });
    look.sprite = match own {
        Some(id) => Cow::Owned(gui_sprite_key(&id)),
        None => Cow::Borrowed(sprite(highlighted)),
    };
    look.pose = (pose != IDENTITY && pose.iter().all(|v| v.is_finite())).then_some(pose);
    look
}

/// The atlas name of GUI sprite `id`: vanilla's by path alone, a mod's with its namespace.
pub fn gui_sprite_key(id: &str) -> String {
    match id.split_once(':') {
        Some(("minecraft", path)) => format!("gui/sprites/{path}"),
        Some((namespace, path)) => format!("{namespace}:gui/sprites/{path}"),
        None => format!("gui/sprites/{id}"),
    }
}

impl ButtonLook {
    /// The background sprite, vanilla's when a mod named one `atlas` lacks.
    pub fn sprite_in(&self, atlas: &HudAtlas) -> &str {
        match &self.sprite {
            Cow::Owned(name) if !atlas.sprites.contains_key(name.as_str()) => {
                "gui/sprites/widget/button"
            }
            name => name,
        }
    }
    /// Poses or takes out what `batch` holds of the button, drawn since vertex `start`.
    pub fn apply(&self, batch: &mut HudBatch, start: usize) {
        apply_look(batch, start, self.pose, self.centre, self.hidden);
    }
}

pub(crate) fn apply_look(
    batch: &mut HudBatch,
    start: usize,
    pose: Option<[f32; 6]>,
    [cx, cy]: [f32; 2],
    hidden: bool,
) {
    let Some(vertices) = batch.vertices.get_mut(start..) else {
        return;
    };
    if hidden {
        for v in vertices {
            v.pos = [0.0, 0.0];
        }
    } else if let Some([a, b, c, d, e, f]) = pose {
        for v in vertices {
            let (x, y) = (v.pos[0] - cx, v.pos[1] - cy);
            v.pos = [cx + a * x + b * y + c, cy + d * x + e * y + f];
        }
    }
}

/// A new frame was drawn: its buttons are the ones a press lands on.
pub(crate) fn end_frame() {
    DRAWN.with_borrow_mut(|(drawn, last)| {
        std::mem::swap(drawn, last);
        drawn.clear();
    });
}

/// A left press landed at `cursor` (GUI pixels): `button_pressed` for the topmost active button
/// of the last frame there.
pub fn pressed_at((x, y): (f32, f32)) {
    if !mod_api::__private::listened(HookId::ButtonPressed) {
        return;
    }
    let hit = DRAWN.with_borrow(|(_, last)| {
        let on = |b: &&Drawn| {
            let [bx, by, w, h] = b.rect;
            b.active && x >= bx && y >= by && x < bx + w && y < by + h
        };
        last.iter().rev().find(on).cloned()
    });
    if let Some(button) = hit {
        native_button_pressed(mod_api::__private::ButtonPressedCall {
            button: button.id,
            label: &button.label,
            rect: button.rect,
        });
    }
}

#[cfg(test)]
#[path = "button_hooks_tests.rs"]
mod tests;
