//! What a mod's world draw context draws besides plain lines and quads (`WorldDrawContext::draw_item`,
//! `draw_block`, `draw_sprite`, `draw_text`, `draw_entity`), which a picture-in-picture element
//! uses to draw what vanilla's picture-in-picture elements do. Each reuses the generator the
//! world draws that content with (`BlockEntityDraw`'s item, block, quad and text helpers; the
//! entity route of `DrawContext::entity`) and appends its quads to the view's atlas quads, far
//! to near because the pass writes no depth for them.
use super::{
    Game,
    native_block_entity_draw::BlockEntityDraw,
    native_scene::{face_shade, shaded},
};
use glam::{Vec3, Vec4};
use horizon_assets::item_model::DisplayContext;
use horizon_client::{
    block_entity_render::diffuse_lights,
    items::ItemStack,
    mesher::Vertex,
    text::Text,
    world_geometry::{WorldGeometry, row_major_3x4},
};
use mod_api::{GuiEntity, GuiEntityError, GuiEntityView, WorldDepth};

/// Add `quads` (four vertices each) to `draw`, nearest last, as plain atlas quads: the world
/// shader reads only position, UV and colour, and these carry no light or layer of their own.
fn push_far_to_near(draw: &mut WorldGeometry, mut quads: Vec<Vertex>) -> bool {
    for v in &mut quads {
        v.layer = 0;
        v.light = 0;
        v.normal = [0; 4];
    }
    let depth = |q: &[Vertex]| q.iter().map(|v| draw.view_depth(v.pos)).sum::<f32>() / 4.0;
    let mut order: Vec<(f32, usize)> = quads
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .map(|(i, q)| (depth(q), i))
        .collect();
    // Stable: quads at one depth keep the model's order.
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let sorted: Vec<Vertex> = order
        .iter()
        .flat_map(|&(_, i)| quads[i * 4..i * 4 + 4].iter().copied())
        .collect();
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
