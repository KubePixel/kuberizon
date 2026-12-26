//! The mods' general entities drawn by the renderer a mod registered for their type
//! (`register_entity_renderers`, NeoForge's `EntityRenderersEvent.RegisterRenderers`): this
//! window's own rows and, on a remote client, the tracked ones (`remote_general_poses`), each
//! blended between its last two ticks. A type without a renderer draws nothing.

use super::super::Game;
use super::super::native_entity_renderers::general_renderer;
use glam::DVec3;
use horizon_client::mesher::Vertex;

impl Game<'_> {
    /// Draws the general entities whose type has a registered renderer, at `alpha` between their
    /// last two ticks, relative to `camera`.
    pub(in crate::game) fn general_entity_geometry(
        &self,
        camera: DVec3,
        alpha: f64,
        out: &mut Vec<Vertex>,
    ) {
        if !super::super::native_entity_renderers::any_general_renderer() {
            return;
        }
        let partial = alpha as f32;
        for g in self.resident_entities.general.rows.iter() {
            let feet = g.previous.lerp(g.position, alpha);
            // shortcut: a row keeps no previous rotation nor tick count (its common tick has
            // no such field yet), so it draws at its current rotation and an age of the partial
            // tick; add both to `GeneralRow` when a renderer needs them smooth.
            let [yaw, pitch] = g.rotation;
            self.general_entity_draw(
                g.id,
                g.type_slot,
                [feet.x, feet.y, feet.z],
                [yaw, pitch],
                partial,
                partial,
                camera,
                out,
            );
        }
        for (id, pose) in self.remote_general_poses() {
            let feet = std::array::from_fn(|i| {
                pose.previous[i] + (pose.position[i] - pose.previous[i]) * alpha
            });
            let rotation = std::array::from_fn(|i| {
                let (from, to) = (pose.previous_rotation[i], pose.rotation[i]);
                from + partial * (to - from)
            });
            let age = pose.age as f32 + partial;
            self.general_entity_draw(
                id as u32, pose.slot, feet, rotation, age, partial, camera, out,
            );
        }
    }

    /// One general entity standing at `feet`, turned to `rotation` (yaw, pitch), drawn by its
    /// type's renderer when one is registered and has not failed.
    #[allow(clippy::too_many_arguments)]
    fn general_entity_draw(
        &self,
        id: u32,
        slot: usize,
        feet: [f64; 3],
        rotation: [f32; 2],
        age: f32,
        partial: f32,
        camera: DVec3,
        out: &mut Vec<Vertex>,
    ) {
        let Some(resolved) = general_renderer(slot) else {
            return;
        };
        let entity: mod_api::EntityRenderState = mod_api::__private::built::EntityRenderState {
            id,
            partial,
            age,
            yaw: rotation[0],
            pitch: rotation[1],
            living: None,
        }
        .into();
        let block = feet.map(|c| c.floor() as i32);
        // EntityRenderer.getPackedLightCoords: the block it stands in.
        let light = self.entity_light(id, block[0], block[1], block[2]);
        let packed = (u32::from(light >> 4) * 16) | ((u32::from(light & 15) * 16) << 8);
        let start = out.len();
        let at = DVec3::from_array(feet) - camera;
        if self.mod_entity_renderer_geometry(&resolved, &entity, at, block, packed, out) {
            self.lit_entity(start..out.len());
        }
    }
}
