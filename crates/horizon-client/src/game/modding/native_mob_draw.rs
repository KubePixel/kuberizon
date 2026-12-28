//! Mobs and players drawn with the mods' render hooks on the client, the pair NeoForge has around
//! a living entity's render: `render_player_pre` (a player's, `RenderPlayerEvent.Pre`) then
//! `render_living_pre` (`RenderLivingEvent.Pre`) before its model, each with the entity's render
//! state and a [`BlockEntityDraw`] posed at its feet and turned with its body, so a mod draws with
//! the helpers block entities draw with; then its model and vanilla layers, or in their place the
//! renderer a mod registered for its type (`register_entity_renderers`); after them, the layers mods added
//! to its type or player model (`register_entity_layers`, `EntityRenderersEvent.AddLayers`), then
//! `render_living_post` and `render_player_post`. A canceled pre hook skips all of the entity's
//! drawing this frame, the later passes' name tag, shadow, flames and leash included: they ask
//! [`Game::render_canceled`], which the frame's entity pass starts afresh.
pub use mod_api::game::{MobRender, PlayerRender};

use super::{Game, native_block_entity_draw::BlockEntityDraw};
use glam::{DVec3, Mat4};
use horizon_client::{
    block_entity_render::diffuse_lights,
    fast_hash::{FxHashMap, FxHashSet},
    mesher::Vertex,
    mobs::{Mob, Species, anim, render, villager},
};
use horizon_core::geometry::Vec3;
use mod_api::{
    EntityRenderState, EquipmentRender, FirstPersonBody, HiddenParts, HookId, PosedParts,
};
use std::{borrow::Cow, cell::RefCell};

/// A row-major 3x4 pose that moves nothing.
const IDENTITY_3X4: [f32; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];

/// What a player's `CapeLayer` and `WingsLayer` draw ([`Game::cape_look`]): atlas sprites.
pub(in crate::game) struct CapeLook<'m> {
    pub cape: Option<Cow<'m, str>>,
    pub elytra: Option<String>,
    pub show_cape: bool,
    /// A mod chose the cape.
    pub modded: bool,
}

impl CapeLook<'_> {
    /// `WingsLayer.getPlayerElytraTexture`.
    pub fn wings(&self) -> Option<&str> {
        let cape = self.cape.as_deref().filter(|_| self.show_cape);
        let name = self.elytra.as_deref().or(cape)?;
        Some(horizon_client::item_render::sprite_name(name))
    }
}

/// Which of the four mob/player render hooks have at least one listener this frame.
#[derive(Clone, Copy, Default)]
pub(in crate::game) struct MobRenderHooks {
    living_pre: bool,
    living_post: bool,
    player_pre: bool,
    player_post: bool,
}

impl MobRenderHooks {
    #[inline]
    pub(in crate::game) fn any_pre(self) -> bool {
        self.living_pre || self.player_pre
    }
    #[inline]
    pub(in crate::game) fn any_post(self) -> bool {
        self.living_post || self.player_post
    }
    #[inline]
    pub(in crate::game) fn any_post_for(self, is_player: bool) -> bool {
        self.living_post || (is_player && self.player_post)
    }
}

/// What the frame's entity pass decided about the mods' render hooks: which hooks have
/// listeners (asked once a frame), whether any listens to `render_worn_equipment`, and the
/// entities a pre hook canceled.
#[derive(Default)]
struct EntityFrame {
    listened: MobRenderHooks,
    equipment: bool,
    canceled: FxHashSet<u32>,
    /// How far a mod's `entity_draw` moved an entity's drawn position, by id.
    moved: FxHashMap<u32, Vec3>,
}

thread_local! {
    /// The frame being drawn on this thread.
    static FRAME: RefCell<EntityFrame> = RefCell::default();
}

/// Starts a frame's entity pass: asks once which render hooks have listeners, and
/// forgets the last frame's canceled entities.
pub(in crate::game) fn begin_entity_frame() {
    let hooks = MobRenderHooks {
        living_pre: mod_api::__private::listened(HookId::RenderLivingPre),
        living_post: mod_api::__private::listened(HookId::RenderLivingPost),
        player_pre: mod_api::__private::listened(HookId::RenderPlayerPre),
        player_post: mod_api::__private::listened(HookId::RenderPlayerPost),
    };
    let equipment = mod_api::__private::listened(HookId::RenderWornEquipment);
    super::native_render_data::begin_entity_frame();
    FRAME.with_borrow_mut(|frame| {
        frame.listened = hooks;
        frame.equipment = equipment;
        frame.canceled.clear();
        frame.moved.clear();
    });
}

/// The entity id a mod is told for a drawn mob. This window's own player is
/// drawn from a model made for the frame (`Mob::new(0, ..)`), so it is told
/// `own_id` instead of the model's 0; every other entity carries its own id.
fn render_id(mob_id: u32, local: bool, own_id: i32) -> u32 {
    match local {
        true => u32::try_from(own_id).unwrap_or(mob_id),
        false => mob_id,
    }
}

/// The render state of `m` at `partial` (`LivingEntityRenderer.extractRenderState`),
/// told as entity `id`.
pub(super) fn mob_render<'a>(m: &'a Mob, id: u32, partial: f32) -> MobRender<'a> {
    let body = anim::body_rot(m, partial);
    // The walk cycle, head turn and age as the vanilla models read them:
    // no walking while riding or dead, a baby's legs three times as far
    // (`WalkAnimationState.position(partial)`, `positionScale`).
    let pose = anim::state(m, partial);
    MobRender {
        id,
        kind: &m.kind.id,
        custom_name: m.custom_name.as_deref(),
        baby: m.is_baby(),
        partial,
        age: pose.age,
        body_yaw: body,
        head_yaw: pose.y_rot,
        pitch: pose.x_rot,
        walk_position: pose.pos,
        walk_speed: pose.speed,
        hurt_time: m.hurt_time,
        death_time: m.death_time,
        on_ground: m.on_ground,
    }
}

/// The player `m` as `AvatarRenderer.extractRenderState` would give it in `pose`: what the model
/// and its layers read of a pose. `local` is this window's own, whose model already stands
/// `AvatarRenderer.getRenderOffset` lower while it crouches.
fn posed_as(m: &Mob, local: bool, pose: horizon_client::pose::Pose) -> Mob {
    let mut posed = m.clone();
    let crouching = pose == horizon_client::pose::Pose::Crouching;
    if local {
        let drop = |crouching: bool| if crouching { 0.125 } else { 0.0 };
        let up = drop(m.extra.crouching) - drop(crouching);
        posed.position.y += up;
        posed.previous.y += up;
    }
    posed.extra.crouching = crouching;
    posed.extra.avatar_pose = pose;
    if pose != horizon_client::pose::Pose::Sleeping {
        // The bed it lies in (`villager::sleep_pose`).
        posed.extra.ints[1] = 0;
    }
    posed
}

/// The frame of `m` at `partial` an entity renderer or layer reads, told as entity `id`:
/// `LivingEntityRenderer.extractRenderState`'s `LivingEntityRenderState`.
pub(super) fn entity_render_state(m: &Mob, id: u32, partial: f32) -> EntityRenderState {
    let body_rot = anim::body_rot(m, partial);
    let pose = anim::state(m, partial);
    // `isEntityUpsideDown` turns the head's angles over with the body.
    let upside_down = anim::upside_down(m);
    let flip = if upside_down { -1.0 } else { 1.0 };
    let baby = m.is_baby();
    let living = mod_api::__private::built::LivingRenderState {
        body_rot,
        y_rot: pose.y_rot * flip,
        x_rot: pose.x_rot * flip,
        death_time: if m.death_time > 0 {
            m.death_time as f32 + partial
        } else {
            0.0
        },
        walk_animation_pos: pose.pos,
        walk_animation_speed: pose.speed,
        scale: m.model_scale(),
        age_scale: if baby { 0.5 } else { 1.0 },
        is_upside_down: upside_down,
        is_baby: baby,
        is_in_water: m.fluids.in_water,
        has_red_overlay: render::red_overlay(m),
        pose: m.pose(),
        // A sleeping villager, or a player or mannequin lying in a bed, as the model lays it.
        bed_orientation: (m.species() == Species::Villager || render::avatar(m))
            .then(|| villager::bed_orientation(m))
            .flatten(),
    };
    mod_api::__private::built::EntityRenderState {
        id,
        partial,
        age: pose.age,
        yaw: m.previous_yaw + horizon_client::mobs::living::wrap(m.yaw - m.previous_yaw) * partial,
        pitch: pose.x_rot,
        living: Some(living.into()),
    }
    .into()
}

/// The pose a mod's mob model starts from: at the feet, `at` (relative to the
/// camera), turned with the body so +z is the way it faces, +x its left and +y
/// up, in blocks.
pub(super) fn mob_pose(at: DVec3, body_yaw: f32) -> Mat4 {
    Mat4::from_translation(at.as_vec3()) * Mat4::from_rotation_y((-body_yaw).to_radians())
}

impl Game<'_> {
    /// Ask before the local player's span is classified as world-visible or shadow-only.
    pub(super) fn first_person_body(&self, partial: f32) -> Option<FirstPersonBody> {
        if self.own_body_in_view()
            || self.spectator()
            || !mod_api::__private::listened(HookId::RenderFirstPersonBody)
            || !self
                .player
                .as_ref()
                .is_some_and(|p| !p.health.dead_or_dying())
        {
            return None;
        }
        let mob = self.player_model.as_ref()?;
        let player =
            entity_render_state(mob, render_id(mob.id, true, self.own_entity_id()), partial);
        let mut body = FirstPersonBody::default();
        self.native_render_first_person_body(&player, self.riding.is_some(), &mut body);
        if !body.offset.into_iter().all(f32::is_finite) {
            body.offset = [0.0; 3];
        }
        body.show.then_some(body)
    }

    /// Which of the four render hooks have listeners this frame (asked once, when the frame's
    /// entity pass began): with none for a phase, nothing is posed or built for it per entity.
    pub(super) fn mob_render_listened(&self) -> MobRenderHooks {
        FRAME.with_borrow(|frame| frame.listened)
    }
    /// Whether a mod's pre hook canceled the drawing of entity `id` this frame: the later passes
    /// (flames, name tags, shadows, leashes) leave it out too.
    pub(in crate::game) fn render_canceled(&self, id: u32) -> bool {
        FRAME.with_borrow(|frame| !frame.canceled.is_empty() && frame.canceled.contains(&id))
    }
    /// Whether this window's own player was canceled this frame.
    pub(in crate::game) fn own_render_canceled(&self) -> bool {
        u32::try_from(self.own_entity_id()).is_ok_and(|id| self.render_canceled(id))
    }
    /// How far a mod's `entity_draw` moved entity `id`'s drawn position this frame: its flames,
    /// name tag and shadow go with it. Zero for one it left alone.
    pub(in crate::game) fn drawn_offset(&self, id: u32) -> Vec3 {
        FRAME.with_borrow(|frame| match frame.moved.is_empty() {
            true => Vec3::ZERO,
            false => frame.moved.get(&id).copied().unwrap_or(Vec3::ZERO),
        })
    }
    /// The mods' `entity_draw` for `mob` (`local` marks this window's own player), asked before
    /// its pre hooks.
    pub(in crate::game) fn mob_entity_draw(
        &self,
        mob: &Mob,
        local: bool,
        partial: f32,
        camera: DVec3,
        light: u32,
        out: &mut Vec<Vertex>,
    ) -> super::native_entity_draw::EntityDraw {
        let id = render_id(mob.id, local, self.own_entity_id());
        let drawn = self.entity_draw(camera, partial, out, || {
            let feet = mob.previous.lerp(mob.position, f64::from(partial));
            let pose = anim::state(mob, partial);
            super::native_entity_draw::DrawnEntity {
                rotation: [
                    mob.previous_yaw
                        + horizon_client::mobs::living::wrap(mob.yaw - mob.previous_yaw) * partial,
                    pose.x_rot,
                ],
                velocity: [mob.velocity.x, mob.velocity.y, mob.velocity.z],
                on_ground: mob.on_ground,
                ..super::native_entity_draw::DrawnEntity::new(
                    id,
                    &*mob.kind.id,
                    DVec3::new(feet.x, feet.y, feet.z),
                    light,
                )
            }
        });
        if drawn.offset != glam::Vec3::ZERO {
            let [x, y, z] = drawn.offset.to_array().map(f64::from);
            FRAME.with_borrow_mut(|frame| frame.moved.insert(id, Vec3::new(x, y, z)));
        }
        drawn
    }
    /// The mobs of the level a pre hook didn't cancel this frame.
    pub(in crate::game) fn drawn_mobs(&self) -> impl Iterator<Item = &Mob> {
        self.mobs.iter().filter(|m| !self.render_canceled(m.id))
    }
    /// The mods' pre hooks for `mob`, before any of its model is drawn, lit by `light` (packed as
    /// the entity pass packs it): `render_player_pre` for a player (`who`: its name, and whether
    /// it is this window's own), then `render_living_pre`, each from a draw posed at the feet and
    /// turned with the body, whose geometry is kept. None when one canceled: the entity draws
    /// nothing more this frame and its post hooks aren't asked, but for a player whose living pre
    /// alone canceled, whose `render_player_post` is asked here. Else the parts of the vanilla
    /// model the hooks hid, and the player to draw in its place when they gave it another pose.
    /// `hooks` is the frame's [`Game::mob_render_listened`].
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mod_render_pre(
        &self,
        mob: &Mob,
        who: Option<PlayerRender<'_>>,
        hooks: MobRenderHooks,
        partial: f32,
        camera: DVec3,
        light: u32,
        mut hidden: HiddenParts,
        out: &mut Vec<Vertex>,
    ) -> Option<(HiddenParts, Option<Box<Mob>>)> {
        if !hooks.any_pre() {
            return Some((hidden, None));
        }
        let local = who.as_ref().is_some_and(|who| who.local);
        let mut canceled = false;
        let mut posed = None;
        if hooks.player_pre
            && let Some(who) = &who
        {
            let own = mod_api::Pose::from(mob.extra.avatar_pose);
            let mut pose = own;
            self.mod_entity_draw(mob, local, partial, camera, light, out, |render, draw| {
                self.native_render_player_pre(
                    render,
                    who,
                    draw,
                    &mut hidden,
                    &mut canceled,
                    &mut pose,
                );
            });
            posed = (pose != own).then(|| Box::new(posed_as(mob, local, pose.into())));
        }
        let mob = posed.as_deref().unwrap_or(mob);
        if !canceled && hooks.living_pre {
            self.mod_entity_draw(mob, local, partial, camera, light, out, |render, draw| {
                self.native_render_living_pre(render, draw, &mut hidden, &mut canceled);
            });
            if canceled
                && hooks.player_post
                && let Some(who) = &who
            {
                self.mod_entity_draw(mob, local, partial, camera, light, out, |render, draw| {
                    self.native_render_player_post(render, who, None, draw);
                });
            }
        }
        if !canceled {
            return Some((hidden, posed));
        }
        let id = render_id(mob.id, local, self.own_entity_id());
        FRAME.with_borrow_mut(|frame| frame.canceled.insert(id));
        None
    }
    /// What player `mob`'s cape and wings draw this frame (`AvatarRenderState.skin`, `showCape`),
    /// as the mods' `player_cape_textures` leaves it; `who` is none for one that is no player.
    pub(in crate::game) fn cape_look<'m>(
        &self,
        mob: &'m Mob,
        who: Option<PlayerRender<'_>>,
        partial: f32,
    ) -> CapeLook<'m> {
        // `isModelPartShown(PlayerModelPart.CAPE)`, the first bit.
        let mut show_cape = mob.extra.hidden_model_parts & 1 == 0;
        let own = mob.cape.as_deref();
        // A mannequin wears its profile's skin as a player does.
        let mannequin = || {
            (mob.species() == horizon_client::mobs::Species::Mannequin).then(|| PlayerRender {
                name: (mob.profile.as_ref())
                    .and_then(|profile| profile.name.as_deref())
                    .unwrap_or_default(),
                local: false,
            })
        };
        let who = mod_api::__private::listened(HookId::PlayerCapeTextures)
            .then(|| who.or_else(mannequin))
            .flatten();
        let Some(who) = who else {
            return CapeLook {
                cape: own.map(Cow::Borrowed),
                elytra: None,
                show_cape,
                modded: false,
            };
        };
        let (mut cape, mut elytra) = (own.map(str::to_owned), None);
        self.native_player_cape_textures(mod_api::__private::PlayerCapeTexturesCall {
            player: &mob_render(
                mob,
                render_id(mob.id, who.local, self.own_entity_id()),
                partial,
            ),
            who: &who,
            cape: &mut cape,
            elytra: &mut elytra,
            show_cape: &mut show_cape,
        });
        CapeLook {
            modded: cape.as_deref() != own,
            cape: cape.map(Cow::Owned),
            elytra,
            show_cape,
        }
    }
    /// The mods' `player_model_pose` for player `mob` (`who`), asked after its pre hooks didn't
    /// cancel: a scope that draws every model of it (body, armour, cape, the arms its held items
    /// follow) with the parts and transforms the mods wrote until it is dropped;
    /// the parts they made invisible join `hidden`. None for a mob that is not a player, or when no mod listens or none wrote a
    /// pose.
    pub(super) fn mod_player_model_pose(
        &self,
        mob: &Mob,
        who: Option<PlayerRender<'_>>,
        partial: f32,
        hidden: &mut HiddenParts,
    ) -> Option<anim::PoseScope> {
        let who = who?;
        // Every player in view each frame: only when a mod listens.
        if !mod_api::__private::listened(HookId::PlayerModelPose) {
            return None;
        }
        let vanilla = render::humanoid_parts(mob, partial, self.res.mob_data())?;
        let mut parts = vanilla;
        let player = mob_render(
            mob,
            render_id(mob.id, who.local, self.own_entity_id()),
            partial,
        );
        // The whole model, the right and left held items, the cape and the elytra.
        let mut m = [IDENTITY_3X4; 5];
        let [transform, right_item, left_item, cape, elytra] = &mut m;
        let mut body_yaw = player.body_yaw;
        self.native_player_model_pose(mod_api::__private::PlayerModelPoseCall {
            player: &player,
            who: &who,
            parts: &mut parts,
            transform,
            right_item,
            left_item,
            cape,
            elytra,
            body_yaw: &mut body_yaw,
        });
        // A new body yaw turns the whole model (`setupRotations`); the head, whose yaw vanilla
        // keeps relative to the body, turns back so it looks where it did.
        let turn = body_yaw - player.body_yaw;
        if turn != 0.0 && turn.is_finite() {
            m[0] = turned_body(m[0], turn);
            if let Some(head) = parts.get_mut(mod_api::HumanoidPart::Head) {
                head.pose.y_rot -= turn.to_radians();
            }
        }
        let [transform, right_item, left_item, cape, elytra] = m.map(|t| {
            (t != IDENTITY_3X4 && t.iter().all(|v| v.is_finite()))
                .then(|| crate::world_geometry::row_major_3x4(t))
        });
        let mut pose = anim::ModPose {
            parts: Vec::new(),
            transform,
            right_item,
            left_item,
            cape,
            elytra,
        };
        for (before, after) in vanilla.parts.iter().zip(&parts.parts) {
            let (Some(before), Some(after)) = (before, after) else {
                continue;
            };
            let p = after.pose;
            let v = [
                p.x, p.y, p.z, p.x_rot, p.y_rot, p.z_rot, p.x_scale, p.y_scale, p.z_scale,
            ];
            if p != before.pose && v.iter().all(|v| v.is_finite()) {
                pose.parts.push((before.part.model_name(), v));
            }
            if before.visible && !after.visible {
                hidden.hide(before.part);
            }
        }
        let moved = [
            pose.transform,
            pose.right_item,
            pose.left_item,
            pose.cape,
            pose.elytra,
        ];
        (!pose.parts.is_empty() || moved.iter().any(Option::is_some))
            .then(|| anim::PoseScope::enter(mob.id, pose))
    }
    /// The mods' `mob_model_transform` for `mob`, no player, asked after its pre hooks didn't
    /// cancel: a scope that draws all its models moved until it is dropped. None when no mod
    /// listens or none moved it.
    pub(in crate::game) fn mod_mob_model_transform(
        &self,
        mob: &Mob,
        partial: f32,
    ) -> Option<anim::PoseScope> {
        if !mod_api::__private::listened(HookId::MobModelTransform) {
            return None;
        }
        let state = mob_render(mob, render_id(mob.id, false, self.own_entity_id()), partial);
        let mut transform = IDENTITY_3X4;
        self.native_mob_model_transform(mod_api::__private::MobModelTransformCall {
            mob: &state,
            transform: &mut transform,
        });
        (transform != IDENTITY_3X4 && transform.iter().all(|v| v.is_finite())).then(|| {
            let pose = anim::ModPose {
                transform: Some(crate::world_geometry::row_major_3x4(transform)),
                ..anim::ModPose::default()
            };
            anim::PoseScope::enter(mob.id, pose)
        })
    }
    /// The mods' `cem_animation_start` and `cem_animation_end` for `mob` (`local` marks this
    /// window's own player), asked after its pre hooks didn't cancel: a scope that draws its
    /// custom models as they answered until it is dropped. None when no mod listens or its body
    /// has no animated custom model.
    pub(super) fn mod_cem_animation(
        &self,
        mob: &Mob,
        local: bool,
        partial: f32,
    ) -> Option<horizon_client::mobs::cem_anim::ModScope> {
        if !mod_api::__private::listened(HookId::CemAnimationStart)
            && !mod_api::__private::listened(HookId::CemAnimationEnd)
        {
            return None;
        }
        let entity = mob_render(mob, render_id(mob.id, local, self.own_entity_id()), partial);
        render::cem_mod_answer(
            mob,
            partial,
            self.res.mob_data(),
            |model, parts, variables, use_vanilla, canceled| {
                self.native_cem_animation_start(mod_api::__private::CemAnimationStartCall {
                    entity: &entity,
                    model,
                    parts,
                    variables,
                    use_vanilla,
                    canceled,
                })
            },
            |model, parts, canceled| {
                self.native_cem_animation_end(mod_api::__private::CemAnimationEndCall {
                    entity: &entity,
                    model,
                    parts,
                    canceled,
                })
            },
        )
    }
    /// What the mods' `render_worn_equipment` left of what `mob` wears and holds, asked after
    /// its pre hooks didn't cancel (`local` marks this window's own player): a scope that draws
    /// its armour, body, wings and held items that way until it is dropped, or None when no mod
    /// listens or none hid or tinted anything.
    pub(super) fn mod_render_equipment(
        &self,
        mob: &Mob,
        local: bool,
        partial: f32,
    ) -> Option<render::EquipmentScope> {
        // Every mob in view each frame: only when a mod listens.
        if !FRAME.with_borrow(|frame| frame.equipment) {
            return None;
        }
        let entity = mob_render(mob, render_id(mob.id, local, self.own_entity_id()), partial);
        let mut equipment = EquipmentRender::new();
        self.native_render_worn_equipment(&entity, &mut equipment);
        (!equipment.is_empty()).then(|| render::EquipmentScope::enter(equipment))
    }
    /// What the mods' `render_entity_models` changed of `mob`'s model draws (`local` marks this
    /// window's own player; `worn` is what it wears): a scope that draws them that way until it is
    /// dropped, or None when no mod listens or none changed anything.
    pub(in crate::game) fn mod_render_models(
        &self,
        mob: &Mob,
        local: bool,
        partial: f32,
        worn: &render::WornArmor,
    ) -> Option<render::ModelScope> {
        // Every mob in view each frame: only when a mod listens.
        if !mod_api::__private::listened(HookId::RenderEntityModels) {
            return None;
        }
        let id = render_id(mob.id, local, self.own_entity_id());
        let submits = render::model_submits(mob, partial, worn);
        let answers = self.model_answers(id, &mob.kind.id, submits)?;
        Some(render::ModelScope::enter(mob.id, answers))
    }
    /// What the mods' `render_entity_models` changed of `before`, the model draws of entity
    /// `entity` of type `kind`: one answer per draw, or None when no mod listens or none changed
    /// anything.
    pub(in crate::game) fn model_answers(
        &self,
        entity: u32,
        kind: &str,
        before: Vec<mod_api::ModelSubmit>,
    ) -> Option<Vec<Option<render::ModelAnswer>>> {
        if !mod_api::__private::listened(HookId::RenderEntityModels) {
            return None;
        }
        let mut after = before.clone();
        self.native_render_entity_models(entity, kind, &mut after);
        render::model_answers(&before, &after)
    }
    /// The renderer a mod registered for `mob`'s type (`register_entity_renderers`), drawn in place
    /// of its model and its vanilla layers, from a draw at its feet, not turned: true when it
    /// drew. False when none is registered for the type, and when it fails this frame (then it is
    /// asked no more until resources reload): the type draws its own model.
    pub(super) fn mod_living_renderer_geometry(
        &self,
        mob: &Mob,
        partial: f32,
        camera: DVec3,
        light: u32,
        out: &mut Vec<Vertex>,
    ) -> bool {
        let Some(resolved) = super::native_entity_renderers::living_renderer(mob) else {
            return false;
        };
        self.extract_entity_render_data(mob, mob.id, partial);
        let entity = entity_render_state(mob, mob.id, partial);
        let feet = mob.previous.lerp(mob.position, f64::from(partial));
        let feet = DVec3::new(feet.x, feet.y, feet.z);
        let block = [feet.x, feet.y, feet.z].map(|c| c.floor() as i32);
        self.mod_entity_renderer_geometry(&resolved, &entity, feet - camera, block, light, out)
    }
    /// The layers mods added to `mob`'s type or player model (`register_entity_layers`), drawn
    /// after its vanilla model and layers: `layers`, looked up once for the mob by `mod_layers`,
    /// whose answer also decided whether the draw kept its parts. `who` is set for a player, and
    /// `parts` are the humanoid parts as the vanilla draw posed them this frame, kept by it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mod_layer_geometry(
        &self,
        mob: &Mob,
        who: Option<PlayerRender<'_>>,
        parts: Option<PosedParts>,
        layers: Option<super::native_entity_layers::Layers>,
        partial: f32,
        camera: DVec3,
        light: u32,
        out: &mut Vec<Vertex>,
    ) {
        let local = who.as_ref().is_some_and(|who| who.local);
        let parts = parts.as_ref();
        if let Some(layers) = layers {
            let id = render_id(mob.id, local, self.own_entity_id());
            self.registered_layer_geometry(mob, id, &layers, parts, partial, camera, light, out);
        }
        // Worn armour a mod draws a model for (`armor_model_submit`), after the layers.
        self.mod_armor_model_geometry(mob, who.as_ref(), parts, partial, camera, light, out);
    }
    /// The mods' post hooks for `mob`, whose pre hooks weren't canceled: `render_living_post`,
    /// then, for a player (`who`), `render_player_post`. Asked whether or not its layers drew (a
    /// spectating player draws none). `parts` are the humanoid parts as the vanilla draw posed
    /// them this frame, kept by it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mod_render_post(
        &self,
        mob: &Mob,
        who: Option<PlayerRender<'_>>,
        parts: Option<PosedParts>,
        partial: f32,
        camera: DVec3,
        light: u32,
        out: &mut Vec<Vertex>,
    ) {
        let hooks = self.mob_render_listened();
        // Every mob in view each frame: only when a mod listens to a post hook.
        if !hooks.any_post() {
            return;
        }
        let local = who.as_ref().is_some_and(|who| who.local);
        if hooks.living_post {
            self.mod_entity_draw(mob, local, partial, camera, light, out, |render, draw| {
                self.native_render_living_post(render, parts.as_ref(), draw);
            });
        }
        if hooks.player_post
            && let Some(who) = &who
        {
            self.mod_entity_draw(mob, local, partial, camera, light, out, |render, draw| {
                self.native_render_player_post(render, who, parts.as_ref(), draw);
            });
        }
    }
    /// Gives `hook` the frame of `mob` and a draw posed at its feet, whose geometry is added to
    /// `out`. `local` marks this window's own player, whose frame carries its own entity id.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mod_entity_draw(
        &self,
        mob: &Mob,
        local: bool,
        partial: f32,
        camera: DVec3,
        light: u32,
        out: &mut Vec<Vertex>,
        hook: impl FnOnce(&MobRender<'_>, &mut BlockEntityDraw),
    ) {
        let render = mob_render(mob, render_id(mob.id, local, self.own_entity_id()), partial);
        self.extract_entity_render_data(mob, render.id, partial);
        let a = f64::from(partial);
        let feet = mob.previous.lerp(mob.position, a);
        let feet = DVec3::new(feet.x, feet.y, feet.z);
        let mut draw = BlockEntityDraw::posed(
            partial,
            self.world.game_time,
            light,
            [feet.x, feet.y, feet.z].map(|c| c.floor() as i32),
            mob_pose(feet - camera, render.body_yaw),
            diffuse_lights(self.nether_lighting()),
            std::mem::take(out),
        )
        .animated(self.animation_time())
        .with_subject(render.id)
        .with_model(horizon_client::mobs::render::base_transform(
            mob, partial, camera,
        ));
        hook(&render, &mut draw);
        *out = draw.into_vertices();
    }
}

/// `transform` (row-major 3x4, in the model's space: +x the player's left, +y down, -z ahead)
/// once the body has turned `degrees` more (`LivingEntityRenderer.setupRotations`' `180 -
/// bodyRot`): there a turn about +y by `degrees`, after `transform`.
fn turned_body(t: [f32; 12], degrees: f32) -> [f32; 12] {
    let (s, c) = degrees.to_radians().sin_cos();
    let r = [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]];
    std::array::from_fn(|i| {
        let (row, column) = (i / 4, i % 4);
        (0..3).map(|k| r[row][k] * t[k * 4 + column]).sum()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    /// Yaw 0 faces south and 90 west (`Entity.getYRot`). The model's ahead (-z) is south at body
    /// yaw 0 (`setupRotations` turns it by 180 - 0, then the model's y and x flip), so after a
    /// 90 degree turn the old frame's ahead must point west: -x in the model at yaw 0 (its
    /// right, since +x is the player's left). A translation turns with it.
    #[test]
    fn a_body_yaw_turn_points_the_models_front_where_vanilla_does() {
        let turned = turned_body(IDENTITY_3X4, 90.0);
        let apply = |t: [f32; 12], p: [f32; 3]| {
            std::array::from_fn::<f32, 3, _>(|r| {
                t[r * 4] * p[0] + t[r * 4 + 1] * p[1] + t[r * 4 + 2] * p[2] + t[r * 4 + 3]
            })
        };
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
        assert!(close(apply(turned, [0.0, 0.0, -1.0]), [-1.0, 0.0, 0.0]));
        assert!(
            close(apply(turned, [0.0, -1.0, 0.0]), [0.0, -1.0, 0.0]),
            "up stays up"
        );
        let mut lifted = IDENTITY_3X4;
        lifted[11] = -2.0;
        assert!(close(
            apply(turned_body(lifted, 90.0), [0.0; 3]),
            [-2.0, 0.0, 0.0]
        ));
        assert_eq!(turned_body(IDENTITY_3X4, 0.0), IDENTITY_3X4);
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-5
    }

    #[test]
    fn this_windows_player_is_told_its_own_entity_id() {
        // The frame's model has id 0; the server gave this window 4321.
        assert_eq!(render_id(0, true, 4321), 4321);
    }

    #[test]
    fn every_other_entity_keeps_its_own_id() {
        assert_eq!(render_id(90, false, 4321), 90);
        assert_eq!(render_id(0, false, 4321), 0);
    }

    #[test]
    fn a_missing_own_id_leaves_the_models_id() {
        assert_eq!(render_id(7, true, -1), 7);
    }

    #[test]
    fn the_pose_faces_where_the_body_faces() {
        // Entity yaw 0 faces south (+z), 90 west (-x), 180 north, 270 east.
        for (yaw, ahead, left) in [
            (0.0, Vec3::Z, Vec3::X),
            (90.0, Vec3::NEG_X, Vec3::Z),
            (180.0, Vec3::NEG_Z, Vec3::NEG_X),
            (270.0, Vec3::X, Vec3::NEG_Z),
        ] {
            let pose = mob_pose(DVec3::ZERO, yaw);
            assert!(close(pose.transform_vector3(Vec3::Z), ahead), "{yaw}");
            assert!(close(pose.transform_vector3(Vec3::X), left), "{yaw}");
            assert!(close(pose.transform_vector3(Vec3::Y), Vec3::Y), "{yaw}");
        }
    }

    #[test]
    fn the_pose_starts_at_the_feet() {
        let at = DVec3::new(3.0, -1.5, 0.25);
        let pose = mob_pose(at, 37.0);
        assert!(close(pose.transform_point3(Vec3::ZERO), at.as_vec3()));
    }
}
