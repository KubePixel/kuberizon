//! A mob's model draws as a mod's `render_entity_models` sees them
//! (`SubmitNodeCollection.submitModel`): the body, then each layer, and what the mods changed of
//! them, which [`super::render_visible`] reads while an [`ModelScope`] is entered.
use super::{Layer, Mob, Species, body, body_color, layers, translucent_body, translucent_layer};
use mod_api::{ModelPartDraw, ModelRenderType, ModelSubmit};
use std::cell::RefCell;

/// What a mod changed of one model draw: only the fields it changed are set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelAnswer {
    pub texture: Option<String>,
    pub color: Option<u32>,
    pub render_type: Option<ModelRenderType>,
    pub emissive: Option<String>,
    pub canceled: bool,
}

impl ModelAnswer {
    /// The answer for a draw the game filled as `before` and the mods left as `after`; None
    /// when they changed nothing.
    pub fn of(before: &ModelSubmit, after: &ModelSubmit) -> Option<Self> {
        let answer = Self {
            texture: (after.texture != before.texture).then(|| after.texture.clone()),
            color: (after.color != before.color).then_some(after.color),
            render_type: (after.render_type != before.render_type).then_some(after.render_type),
            emissive: after.emissive.clone(),
            canceled: after.canceled,
        };
        (answer != Self::default()).then_some(answer)
    }

    /// Whether it draws translucent and full bright: the render type it was given, or `vanilla`'s
    /// pair.
    pub fn blend(answer: Option<&Self>, vanilla: (bool, bool)) -> (bool, bool) {
        match answer.and_then(|a| a.render_type) {
            Some(ModelRenderType::Cutout) => (false, false),
            Some(ModelRenderType::Translucent) => (true, false),
            Some(ModelRenderType::Eyes) => (true, true),
            _ => vanilla,
        }
    }
}

/// Each draw's answer, matched by index to `before` (the list the mods saw): None when no draw
/// changed.
pub fn model_answers(
    before: &[ModelSubmit],
    after: &[ModelSubmit],
) -> Option<Vec<Option<ModelAnswer>>> {
    if before.len() != after.len() {
        return None;
    }
    let answers: Vec<_> = before
        .iter()
        .zip(after)
        .map(|(b, a)| ModelAnswer::of(b, a))
        .collect();
    answers.iter().any(Option::is_some).then_some(answers)
}

/// The model layer `key` of `m`'s type as `ModelLayerLocation` names it: `minecraft:wolf#main`
/// for `wolf#main`, `minecraft:zombie#main` for a type's own `main`.
pub fn layer_id(m: &Mob, key: &str) -> String {
    if key.contains('#') {
        format!("minecraft:{key}")
    } else {
        format!("{}#{key}", m.kind.id)
    }
}

/// The layers [`super::render_visible`] draws over `m`'s body, in order: its type's layers, and
/// the warden's fading emissive ones.
pub(super) fn drawn_layers(m: &Mob, alpha: f32, age: f32, worn: &super::WornArmor) -> Vec<Layer> {
    let mut all = layers(m, age, worn);
    // WardenRenderer: the translucent emissive layers fade with the animations. They are
    // `LivingEntityEmissiveLayer`s that aren't `alwaysVisible`: none on an invisible body.
    if m.species() == Species::Warden && !m.is_invisible() {
        for (model, texture, a) in super::super::warden::emissive_layers(m, alpha) {
            if a > 0.0 {
                all.push(Layer {
                    model: model.into(),
                    texture: texture.into(),
                    color: ((a.clamp(0.0, 1.0) * 255.0) as u32) << 24 | 0x00FF_FFFF,
                    full_bright: true,
                    scroll: 0.0,
                    worn: None,
                });
            }
        }
    }
    all
}

/// `m`'s model draws as vanilla submits them, for the mods' `render_entity_models`: its body (with
/// `body_color`), then [`drawn_layers`]. `worn` is the mob's [`super::WornArmor`].
pub fn model_submits(m: &Mob, alpha: f32, worn: &super::WornArmor) -> Vec<ModelSubmit> {
    let (model, texture) = body(m);
    let color = body_color(m, alpha);
    let body_type = if translucent_body(m) || color >> 24 != 0xFF {
        ModelRenderType::Translucent
    } else {
        ModelRenderType::Cutout
    };
    let mut submits = vec![ModelSubmit::new(
        layer_id(m, &model),
        &*texture,
        color,
        body_type,
    )];
    let age = super::anim::state(m, alpha).age;
    for layer in drawn_layers(m, alpha, age, worn) {
        let render_type = if layer.full_bright && m.species() != Species::Warden {
            ModelRenderType::Eyes
        } else if translucent_layer(m, &layer) {
            ModelRenderType::Translucent
        } else {
            ModelRenderType::Cutout
        };
        submits.push(ModelSubmit::new(
            layer_id(m, &layer.model),
            &*layer.texture,
            layer.color,
            render_type,
        ));
    }
    submits
}

thread_local! {
    /// The mob whose draws the mods changed on this thread, and the answers ([`ModelScope`]).
    static ANSWERS: RefCell<Option<(u32, Vec<Option<ModelAnswer>>)>> = const { RefCell::new(None) };
}

/// Draws mob `id`'s models as the mods' `render_entity_models` answered, until it is dropped.
#[must_use]
pub struct ModelScope(Option<(u32, Vec<Option<ModelAnswer>>)>);
impl ModelScope {
    /// Draws mob `id` with `answers` (one per [`model_submits`] entry) until the scope is dropped.
    pub fn enter(id: u32, answers: Vec<Option<ModelAnswer>>) -> Self {
        Self(ANSWERS.replace(Some((id, answers))))
    }
}
impl Drop for ModelScope {
    fn drop(&mut self) {
        ANSWERS.set(self.0.take());
    }
}

/// The answers for `m` drawing `draws` models (its body and its layers), when a scope holds them.
pub(super) fn answers_for(m: &Mob, draws: usize) -> Option<Vec<Option<ModelAnswer>>> {
    ANSWERS.with_borrow(|scope| {
        scope
            .as_ref()
            .filter(|(id, answers)| *id == m.id && answers.len() == draws)
            .map(|(_, answers)| answers.clone())
    })
}

/// Draws the model whose submit `before` lists its parts, once for each of `after` (the mods'
/// answer to it, then the submits they pushed): `part` posed by `poses`, `uv` its own texture.
#[allow(clippy::too_many_arguments)]
pub fn draw_submits(
    before: &ModelSubmit,
    after: &[ModelSubmit],
    atlas: super::Atlas,
    part: &super::Part,
    base: glam::Mat4,
    poses: &super::Poses,
    uv: [f32; 4],
    light: u32,
    out: &mut Vec<crate::mesher::Vertex>,
) {
    for submit in after {
        let mut answer = ModelAnswer::of(before, submit).unwrap_or_default();
        // Each colour is a draw of its own, of the parts that wear it.
        let mut colors: Vec<u32> = Vec::new();
        for p in submit.parts.iter().filter(|p| p.visible) {
            if !colors.contains(&p.color) {
                colors.push(p.color);
            }
        }
        for color in colors {
            let mut only = super::Poses::pooled();
            only.copy_from(poses);
            for known in &before.parts {
                let drawn =
                    |p: &ModelPartDraw| p.visible && p.color == color && p.name == known.name;
                only.visible(&known.name, true);
                if !submit.parts.iter().any(drawn) {
                    only.skip_draw(&known.name);
                }
            }
            answer.color = Some(crate::hud_layout::multiply(submit.color, color));
            draw_answered(
                Some(&answer),
                atlas,
                part,
                base,
                &only,
                uv,
                submit.color,
                light,
                0,
                out,
            );
        }
    }
}

/// Draws `part` as vanilla's plain draw with `uv`, `color` and `light` would, as `answer` changed
/// it (a renderer of its own's model, the ender dragon's or an end crystal's): its sprite, colour
/// and render type, then its emissive pass. False, drawing nothing, when it was canceled.
#[allow(clippy::too_many_arguments)]
pub fn draw_answered(
    answer: Option<&ModelAnswer>,
    atlas: super::Atlas,
    part: &super::Part,
    base: glam::Mat4,
    poses: &super::Poses,
    uv: [f32; 4],
    color: u32,
    light: u32,
    overlay: u32,
    out: &mut Vec<crate::mesher::Vertex>,
) -> bool {
    if answer.is_some_and(|a| a.canceled) {
        return false;
    }
    let uv = answer
        .and_then(|a| atlas(a.texture.as_deref()?))
        .unwrap_or(uv);
    let color = answer.and_then(|a| a.color).unwrap_or(color);
    let (translucent, bright) = ModelAnswer::blend(answer, (false, false));
    let light = if bright { super::FULL_BRIGHT } else { light };
    let start = out.len();
    super::draw(part, base, poses, uv, color, light, overlay, out);
    if let Some(glow) = answer.and_then(|a| atlas(a.emissive.as_deref()?)) {
        super::draw(part, base, poses, glow, color, super::FULL_BRIGHT, 0, out);
    }
    if bright {
        for vertex in &mut out[start..] {
            vertex.normal = [0; 4];
        }
    }
    if translucent {
        super::mark_oit(&mut out[start..]);
    }
    true
}
