use super::*;
use crate::game::api_values::TryIntoApi;
use glam::Mat4;
use horizon_client::{item_render::ItemRenderState, mesher::Vertex};

impl Game<'_> {
    /// An item in a hand is about to be drawn: a mod poses, lights, tints or hides it, or draws
    /// its own under it (`Game::held_item_draw` asks, and applies it).
    pub(in crate::game) fn native_held_item_draw(
        &self,
        call: mod_api::__private::HeldItemDrawCall<'_>,
    ) {
        self.fire_held_item_draw(call);
    }
}

/// How an item in a hand draws once the mods answered.
#[derive(Clone, Copy)]
pub(in crate::game) struct HeldItemDraw {
    pub pose: Mat4,
    /// Packed as the item sinks take it.
    pub light: u32,
    pub tint: u32,
}

impl Game<'_> {
    /// Asks the mods' `held_item_draw` about `state`, `holder`'s `stack` about to be drawn at
    /// `pose` in `light`: how to draw it, `None` for not at all.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub(in crate::game) fn held_item_draw(
        &self,
        state: &ItemRenderState,
        stack: &ItemStack,
        context: horizon_assets::item_model::DisplayContext,
        holder: u32,
        off_hand: bool,
        partial: f32,
        pose: Mat4,
        light: u32,
        out: &mut Vec<Vertex>,
    ) -> Option<HeldItemDraw> {
        let vanilla = HeldItemDraw {
            pose,
            light,
            tint: 0xFF_FFFF,
        };
        if !mod_api::__private::listened(mod_api::HookId::HeldItemDraw) {
            return Some(vanilla);
        }
        self.ask_held_item_draw(
            state,
            stack,
            context,
            (holder, off_hand),
            partial,
            vanilla,
            out,
        )
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn ask_held_item_draw(
        &self,
        state: &ItemRenderState,
        stack: &ItemStack,
        context: horizon_assets::item_model::DisplayContext,
        (holder, off_hand): (u32, bool),
        partial: f32,
        vanilla: HeldItemDraw,
        out: &mut Vec<Vertex>,
    ) -> Option<HeldItemDraw> {
        let Ok(api_stack) = stack.try_into_api() else {
            return Some(vanilla);
        };
        let Ok(context) = context.try_into_api();
        let mut model = Vec::new();
        self.submit_item_unlit(state, Mat4::IDENTITY, vanilla.light, &mut model);
        let quads: Vec<_> = model
            .as_chunks::<4>()
            .0
            .iter()
            .map(|quad| mod_api::ItemQuad {
                corners: quad.each_ref().map(|v| v.pos),
            })
            .collect();
        let mut draw = BlockEntityDraw::posed(
            partial,
            self.world.game_time,
            vanilla.light,
            [0; 3],
            vanilla.pose,
            horizon_client::block_entity_render::diffuse_lights(self.nether_lighting()),
            std::mem::take(out),
        )
        .animated(self.animation_time())
        .with_subject(holder);
        const IDENTITY: [f32; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
        let (mut pose, mut hidden) = (IDENTITY, false);
        let mut answer = vanilla;
        self.native_held_item_draw(mod_api::__private::HeldItemDrawCall {
            stack: &api_stack,
            context,
            holder,
            off_hand,
            partial,
            quads: &quads,
            draw: &mut crate::game::host::draw::GameBlockEntityDrawContext::new(self, &mut draw),
            pose: &mut pose,
            light: &mut answer.light,
            tint: &mut answer.tint,
            hidden: &mut hidden,
        });
        *out = draw.into_vertices();
        if pose != IDENTITY && pose.iter().all(|v| v.is_finite()) {
            answer.pose *= crate::world_geometry::row_major_3x4(pose);
        }
        (!hidden).then_some(answer)
    }
}
