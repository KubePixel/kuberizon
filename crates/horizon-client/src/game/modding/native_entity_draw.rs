//! `entity_draw`: the mods asked about each vanilla entity right before it is drawn, and what
//! they answered applied to its geometry. With no listener an entity pays one flag test.
use super::{Game, native_block_entity_draw::BlockEntityDraw};
use glam::{DVec3, Mat4, Vec3};
use horizon_client::{block_entity_render::diffuse_lights, items::ItemStack, mesher::Vertex};
use horizon_world::registry::BlockStateId;
use mod_api::HookId;
use std::borrow::Cow;

/// A row-major 3x4 pose that moves nothing.
const IDENTITY: [f32; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];

/// An entity about to be drawn, as `entity_draw` tells the mods.
pub(in crate::game) struct DrawnEntity<'a> {
    pub id: u32,
    pub kind: Cow<'a, str>,
    /// Where it is drawn this frame, in the world.
    pub at: DVec3,
    pub light: u32,
    pub rotation: [f32; 2],
    pub velocity: [f64; 3],
    pub on_ground: bool,
    pub in_ground: bool,
    pub shake: f32,
    pub stack: Option<Cow<'a, ItemStack>>,
    pub state: Option<BlockStateId>,
}

impl<'a> DrawnEntity<'a> {
    pub fn new(id: u32, kind: impl Into<Cow<'a, str>>, at: DVec3, light: u32) -> Self {
        Self {
            id,
            kind: kind.into(),
            at,
            light,
            rotation: [0.0; 2],
            velocity: [0.0; 3],
            on_ground: false,
            in_ground: false,
            shake: 0.0,
            stack: None,
            state: None,
        }
    }
}

/// What the mods made of one entity's draw.
#[must_use]
#[derive(Clone, Copy)]
pub(in crate::game) struct EntityDraw {
    pub hidden: bool,
    /// Where its drawn position moved, in blocks.
    pub offset: Vec3,
    /// Camera-relative; None leaves the entity where vanilla draws it.
    matrix: Option<Mat4>,
    /// Where the entity's own vertices start, after what the mods drew.
    start: usize,
}

impl EntityDraw {
    pub fn moved(&self) -> bool {
        self.matrix.is_some()
    }
    /// The camera-relative `pose` a renderer draws under, moved.
    pub fn place(&self, pose: Mat4) -> Mat4 {
        self.matrix.map_or(pose, |m| m * pose)
    }
    /// Moves what the entity drew in `out` since the mods were asked.
    #[inline]
    pub fn apply(&self, out: &mut [Vertex]) {
        if self.matrix.is_some() {
            self.apply_to(&mut out[self.start..]);
        }
    }
    /// Moves all of the camera-relative `vertices`.
    pub fn apply_to(&self, vertices: &mut [Vertex]) {
        let Some(m) = self.matrix else {
            return;
        };
        // `PoseStack.Pose.normal`: the inverse transpose, so a squashed block stays lit right.
        let normals = glam::Mat3::from_mat4(m).inverse().transpose();
        let normals = normals.is_finite().then_some(normals);
        for v in vertices {
            v.pos = m.transform_point3(Vec3::from_array(v.pos)).to_array();
            let [x, y, z, w] = v.normal;
            if let Some(normals) = normals
                && [x, y, z] != [0; 3]
            {
                let n = normals * Vec3::new(x.into(), y.into(), z.into());
                let n = (n.normalize_or_zero() * 127.0).round();
                v.normal = [n.x as i8, n.y as i8, n.z as i8, w];
            }
        }
    }
}

impl Game<'_> {
    /// Asks the mods' `entity_draw` about `entity`, about to be drawn into `out`; what they draw
    /// goes to `out` first. The caller skips the entity's draw when `hidden`, else draws it and
    /// calls [`EntityDraw::apply`] before its vertices are culled or outlined.
    #[inline]
    pub(in crate::game) fn entity_draw<'a>(
        &self,
        camera: DVec3,
        partial: f32,
        out: &mut Vec<Vertex>,
        entity: impl FnOnce() -> DrawnEntity<'a>,
    ) -> EntityDraw {
        if !mod_api::__private::listened(HookId::EntityDraw) {
            return EntityDraw {
                hidden: false,
                offset: Vec3::ZERO,
                matrix: None,
                start: out.len(),
            };
        }
        self.ask_entity_draw(camera, partial, out, entity())
    }

    #[inline(never)]
    fn ask_entity_draw(
        &self,
        camera: DVec3,
        partial: f32,
        out: &mut Vec<Vertex>,
        e: DrawnEntity<'_>,
    ) -> EntityDraw {
        let origin = (e.at - camera).as_vec3();
        let mut draw = BlockEntityDraw::posed(
            partial,
            self.world.game_time,
            e.light,
            e.at.to_array().map(|c| c.floor() as i32),
            Mat4::from_translation(origin),
            diffuse_lights(self.nether_lighting()),
            std::mem::take(out),
        )
        .animated(self.animation_time())
        .with_subject(e.id);
        let (mut pose, mut offset, mut hidden) = (IDENTITY, [0.0; 3], false);
        self.native_entity_draw(super::native_hooks::EntityDrawCall {
            entity: e.id,
            kind: &e.kind,
            partial,
            position: e.at.to_array(),
            rotation: e.rotation,
            velocity: e.velocity,
            on_ground: e.on_ground,
            in_ground: e.in_ground,
            shake: e.shake,
            stack: e.stack.as_deref(),
            state: e.state,
            light: e.light,
            draw: &mut crate::game::host::draw::GameBlockEntityDrawContext::new(self, &mut draw),
            pose: &mut pose,
            offset: &mut offset,
            hidden: &mut hidden,
        });
        *out = draw.into_vertices();
        if !pose.iter().all(|v| v.is_finite()) {
            pose = IDENTITY;
        }
        if !offset.iter().all(|v| v.is_finite()) {
            offset = [0.0; 3];
        }
        let offset = Vec3::from_array(offset);
        let matrix = (pose != IDENTITY || offset != Vec3::ZERO).then(|| {
            Mat4::from_translation(origin + offset)
                * crate::world_geometry::row_major_3x4(pose)
                * Mat4::from_translation(-origin)
        });
        EntityDraw {
            hidden,
            offset,
            matrix,
            start: out.len(),
        }
    }
}
