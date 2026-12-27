//! What a mod's world draw context draws besides plain lines and quads (`WorldDrawContext::draw_item`,
//! `draw_block`, `draw_sprite`, `draw_text`, `draw_entity`), which a picture-in-picture element
//! uses to draw what vanilla's picture-in-picture elements do. Each reuses the generator the
//! world draws that content with (`BlockEntityDraw`'s item, block, quad and text helpers; the
//! entity route of `DrawContext::entity`) and appends its quads to the view's atlas quads, far
//! to near because the pass writes no depth for them.
use super::{
    Game,
    minecarts::{PreparedModelFace, emit_model_faces, scale_tint_alpha},
    native_block_entity_draw::BlockEntityDraw,
    native_scene::{face_shade, shaded},
};
use glam::{DVec3, Mat4, Vec3, Vec4};
use horizon_assets::item_model::DisplayContext;
use horizon_client::{
    block_entity_render::diffuse_lights,
    items::ItemStack,
    mesher::Vertex,
    text::Text,
    world_geometry::{WorldGeometry, pack_light, pack_overlay, row_major_3x4, validate_instances},
};
use mod_api::{
    GuiEntity, GuiEntityError, GuiEntityView, InstanceError, LightCoords, ModelError,
    ModelInstance, ModelRef, TerrainShade, WorldDepth,
};

/// Add `quads` (four vertices each) to `draw`, nearest last, as plain atlas quads: the world
/// shader reads only position, UV and colour, and these carry no light or layer of their own.
fn push_far_to_near(draw: &mut WorldGeometry, mut quads: Vec<Vertex>) -> bool {
    for v in &mut quads {
        v.layer = 0;
        v.light = 0;
        v.normal = [0; 4];
    }
    let sorted = draw.far_to_near(&quads);
    draw.atlas_quads(WorldDepth::Tested, &sorted).is_ok()
}

impl Game<'_> {
    /// Run `fill` on a `BlockEntityDraw` posed at `transform` (row-major 3x4 in the view's
    /// coordinates), then add what it drew. None for a transform that is not finite or a view
    /// that refuses the quads.
    fn pip_bake<R>(
        &self,
        draw: &mut WorldGeometry,
        transform: [f32; 12],
        fill: impl FnOnce(&mut BlockEntityDraw) -> R,
    ) -> Option<R> {
        if !transform.iter().all(|v| v.is_finite()) {
            return None;
        }
        let mut pose = row_major_3x4(transform);
        let camera = draw.camera().map(|c| c as f32);
        pose.w_axis -= Vec4::new(camera[0], camera[1], camera[2], 0.0);
        let mut posed = BlockEntityDraw::posed(
            0.0,
            self.world.game_time,
            240 | 240 << 8,
            [0; 3],
            pose,
            diffuse_lights(false),
            Vec::new(),
        );
        let result = fill(&mut posed);
        let mut quads = posed.into_vertices();
        quads.truncate(quads.len() / 4 * 4);
        for quad in quads.as_chunks_mut::<4>().0 {
            let [x, y, z, w] = quad[0].normal;
            // A face lit by its normal in the entity shader is shaded here as the GUI shades it.
            if w.unsigned_abs() >= 64 {
                let normal = Vec3::new(f32::from(x), f32::from(y), f32::from(z));
                let shade = face_shade(normal.normalize_or_zero());
                for v in quad {
                    v.color = shaded(v.color, shade);
                }
            }
        }
        push_far_to_near(draw, quads).then_some(result)
    }

    pub(super) fn native_pip_item(
        &self,
        draw: &mut WorldGeometry,
        stack: &ItemStack,
        display: DisplayContext,
        transform: [f32; 12],
    ) -> bool {
        self.pip_bake(draw, transform, |d| {
            self.native_draw_item(d, stack, display, None, 0)
        })
        .unwrap_or(false)
    }

    pub(super) fn native_pip_block(
        &self,
        draw: &mut WorldGeometry,
        block: &str,
        properties: &[(&str, &str)],
        transform: [f32; 12],
    ) -> bool {
        self.pip_bake(draw, transform, |d| {
            self.native_draw_block(d, block, properties)
        })
        .unwrap_or(false)
    }

    pub(super) fn native_pip_sprite(
        &self,
        draw: &mut WorldGeometry,
        sprite: &str,
        corners: [[f32; 3]; 4],
        uv: [f32; 4],
        tint: u32,
        transform: [f32; 12],
    ) -> bool {
        self.pip_bake(draw, transform, |d| {
            self.native_draw_quad(d, sprite, corners, uv, tint)
        })
        .unwrap_or(false)
    }

    pub(super) fn native_pip_text(
        &self,
        draw: &mut WorldGeometry,
        text: &Text,
        transform: [f32; 12],
        color: u32,
        outline: Option<u32>,
    ) -> f32 {
        self.pip_bake(draw, transform, |d| {
            self.native_draw_text(d, text, [0.0, 0.0], color, true, outline, 0)
        })
        .unwrap_or(0.0)
    }

    /// Run `fill` on a `BlockEntityDraw` of the world's entity stream, posed at `transform`
    /// (row-major 3x4, in blocks) from `origin` and lit by `light`. None for a place that is not
    /// finite, a light past 15, or a view with no such stream or no more room in it.
    fn world_bake<R>(
        &self,
        draw: &mut WorldGeometry,
        (origin, transform, light): (&[f64; 3], &[f32; 12], LightCoords),
        fill: impl FnOnce(&mut BlockEntityDraw) -> R,
    ) -> Option<R> {
        let at = (DVec3::from(*origin) - DVec3::from(draw.camera())).as_vec3();
        let pose = Mat4::from_translation(at) * row_major_3x4(*transform);
        if !pose.is_finite() || light.block > 15 || light.sky > 15 {
            return None;
        }
        let out = draw.block_entities()?;
        let mut posed = BlockEntityDraw::posed(
            0.0,
            self.world.game_time,
            pack_light(light),
            origin.map(|v| v.floor() as i32),
            pose,
            diffuse_lights(self.streaming.nether_shading),
            Vec::new(),
        );
        let result = fill(&mut posed);
        out.extend(posed.into_vertices());
        Some(result)
    }

    /// `WorldDrawContext::draw_item_lit`.
    pub(in crate::game) fn native_world_draw_item(
        &self,
        draw: &mut WorldGeometry,
        stack: &ItemStack,
        display: DisplayContext,
        place: (&[f64; 3], &[f32; 12], LightCoords),
    ) -> bool {
        self.world_bake(draw, place, |d| {
            self.native_draw_item(d, stack, display, None, 0)
        })
        .unwrap_or(false)
    }

    /// `WorldDrawContext::draw_sprite_lit`.
    pub(in crate::game) fn native_world_draw_sprite(
        &self,
        draw: &mut WorldGeometry,
        sprite: &str,
        (corners, uv, tint): ([[f32; 3]; 4], [f32; 4], u32),
        place: (&[f64; 3], &[f32; 12], LightCoords),
    ) -> bool {
        self.world_bake(draw, place, |d| {
            self.native_draw_quad(d, sprite, corners, uv, tint)
        })
        .unwrap_or(false)
    }

    /// `WorldDrawContext::draw_model_lit`.
    pub(in crate::game) fn native_world_draw_model(
        &self,
        draw: &mut WorldGeometry,
        model: ModelRef,
        copy: &ModelInstance,
        shade: TerrainShade,
    ) -> Result<(), InstanceError> {
        use mod_api::__private::game::Fields;
        validate_instances(std::slice::from_ref(copy))?;
        let fields = model.fields();
        if fields.generation != self.standalone_geometry.generation() {
            return Err(InstanceError::Model(ModelError::StaleModel));
        }
        let faces = self
            .standalone_geometry
            .faces(fields.slot)
            .ok_or(InstanceError::Model(ModelError::UnknownModel))?;
        let translucent = self
            .standalone_geometry
            .instance_slot(fields.slot)
            .is_some_and(|slot| slot.translucent);
        let tint = |index| (index >= 0).then_some(copy.tint & 0xFF_FFFF);
        self.draw_lit_faces(draw, faces, translucent, tint, copy, shade)
    }

    /// `WorldDrawContext::draw_block_lit`.
    pub(in crate::game) fn native_world_draw_state(
        &self,
        draw: &mut WorldGeometry,
        state: horizon_world::registry::BlockStateId,
        pos: [i32; 3],
        copy: &ModelInstance,
        shade: TerrainShade,
    ) -> Result<(), InstanceError> {
        validate_instances(std::slice::from_ref(copy))?;
        let mut models = Vec::new();
        let at = horizon_core::position::BlockPos::new(pos[0], pos[1], pos[2]);
        (self.pack.render.model_catalog)
            .models_at(state, at, &mut models)
            .map_err(|_| InstanceError::Model(ModelError::UnknownModel))?;
        let sprites = &self.gui.atlas.sprites;
        let faces: Vec<_> = (models.iter().flat_map(|model| &model.faces))
            .filter_map(|face| {
                let sprite = sprites.get(self.pack.layer_names.get(&face.layer)?)?;
                Some(PreparedModelFace::new(&face.quad, *sprite))
            })
            .collect();
        let translucent = (models.iter().flat_map(|model| &model.faces)).any(|f| f.translucent);
        let tint = |index| {
            let [r, g, b] = [16, 8, 0].map(|shift| {
                let block = self
                    .block_tint_color(state, index, pos)
                    .unwrap_or(0xFF_FFFF);
                (block >> shift & 255) * (copy.tint >> shift & 255) / 255
            });
            (index >= 0).then_some(r << 16 | g << 8 | b)
        };
        self.draw_lit_faces(draw, &faces, translucent, tint, copy, shade)
    }

    /// `faces` as `copy` places and lights them, shaded by `shade`.
    fn draw_lit_faces(
        &self,
        draw: &mut WorldGeometry,
        faces: &[PreparedModelFace],
        translucent: bool,
        tint: impl Fn(i32) -> Option<u32>,
        copy: &ModelInstance,
        shade: TerrainShade,
    ) -> Result<(), InstanceError> {
        let at = (DVec3::from(copy.origin) - DVec3::from(draw.camera())).as_vec3();
        let mut quads = Vec::new();
        emit_model_faces(
            faces.iter().map(|face| (*face, pack_light(copy.light))),
            Mat4::from_translation(at) * row_major_3x4(copy.transform),
            true,
            tint,
            &mut quads,
        );
        scale_tint_alpha(&mut quads, faces, copy.tint);
        let nether = self.streaming.nether_shading;
        let turn = row_major_3x4(copy.transform);
        for (face, quad) in faces.iter().zip(quads.as_chunks_mut::<4>().0) {
            for v in quad {
                v.layer = pack_overlay(copy.overlay);
                if shade != TerrainShade::Entity {
                    // The colour as it is, back faces culled as terrain's.
                    v.normal = [0, 0, 0, 1];
                }
                if shade == TerrainShade::Model {
                    v.color = shaded(v.color, face.block_shade(nether, turn));
                }
            }
        }
        if translucent {
            draw.translucent_quads(&quads)
        } else {
            draw.block_entities().map(|out| out.extend(quads)).is_some()
        }
        .then_some(())
        .ok_or(InstanceError::CapacityExceeded)
    }

    pub(super) fn native_pip_draw_entity(
        &self,
        draw: &mut WorldGeometry,
        entity: &GuiEntity,
        view: GuiEntityView,
    ) -> Result<(), GuiEntityError> {
        let mut quads = Vec::new();
        self.native_pip_entity(entity, view, &mut quads)?;
        // Already far to near and lit; the entity route sorted it.
        draw.atlas_quads(WorldDepth::Tested, &quads)
            .map_err(|_| GuiEntityError::BadView)
    }
}
