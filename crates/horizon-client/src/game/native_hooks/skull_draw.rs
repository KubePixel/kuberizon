use super::*;
use glam::Mat4;
use horizon_client::mesher::Vertex;
use std::ops::Range;

impl Game<'_> {
    /// A skull was drawn: a mod draws over it, or takes its hat or all of it out.
    pub(in crate::game) fn native_skull_draw(&self, call: mod_api::__private::SkullDrawCall<'_>) {
        self.fire_skull_draw(call);
    }
}

/// The vertices of one cube.
const CUBE: usize = 24;

/// A skull on its way to the screen: what it is and where.
pub(in crate::game) struct DrawnSkull<'a> {
    pub kind: &'a str,
    pub skin: &'a str,
    pub pos: Option<[i32; 3]>,
    pub wearer: Option<u32>,
    pub partial: f32,
    pub light: u32,
    /// The model's root, relative to the camera.
    pub pose: Mat4,
}

impl Game<'_> {
    /// Asks the mods' `skull_draw` about `skull`, which vanilla drew as `out[own]`.
    pub(in crate::game) fn ask_skull_draw(
        &self,
        skull: DrawnSkull<'_>,
        own: Range<usize>,
        out: &mut Vec<Vertex>,
    ) {
        if own.is_empty() || !mod_api::__private::listened(mod_api::HookId::SkullDraw) {
            return;
        }
        let mut draw = BlockEntityDraw::posed(
            skull.partial,
            self.world.game_time,
            skull.light,
            skull.pos.unwrap_or_default(),
            skull.pose,
            horizon_client::block_entity_render::diffuse_lights(self.nether_lighting()),
            std::mem::take(out),
        )
        .animated(self.animation_time());
        let (mut hat_hidden, mut hidden) = (false, false);
        self.native_skull_draw(mod_api::__private::SkullDrawCall {
            kind: skull.kind,
            skin: skull.skin,
            pos: skull.pos,
            wearer: skull.wearer,
            partial: skull.partial,
            light: skull.light,
            draw: &mut crate::game::host::draw::GameBlockEntityDrawContext::new(self, &mut draw),
            hat_hidden: &mut hat_hidden,
            hidden: &mut hidden,
        });
        *out = draw.into_vertices();
        if hidden {
            out.drain(own);
        } else if hat_hidden && matches!(skull.kind, "player" | "zombie") && own.len() == 2 * CUBE {
            // `SkullModel.createHumanoidHeadLayer`: the head's cube, then its child the hat's.
            out.drain(own.start + CUBE..own.end);
        }
    }
}
