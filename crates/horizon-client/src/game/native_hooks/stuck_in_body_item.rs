use super::*;
use horizon_client::mesher::Vertex;

impl Game<'_> {
    /// An arrow or stinger stuck in a player is about to be drawn: a mod leaves it out or draws
    /// its own there.
    pub(in crate::game) fn native_stuck_in_body_item(
        &self,
        call: mod_api::__private::StuckInBodyItemCall<'_>,
    ) {
        self.fire_stuck_in_body_item(call);
    }
}

impl Game<'_> {
    /// Asks the mods about the `index`th `kind` stuck in player `entity` at the camera-relative
    /// `pose`; whether they left vanilla's out.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::game) fn stuck_item_hidden(
        &self,
        entity: u32,
        kind: &str,
        index: u32,
        pose: glam::Mat4,
        direction: [f32; 3],
        partial: f32,
        light: u32,
        out: &mut Vec<Vertex>,
    ) -> bool {
        let mut draw = BlockEntityDraw::posed(
            partial,
            self.world.game_time,
            light,
            [0; 3],
            pose,
            horizon_client::block_entity_render::diffuse_lights(self.nether_lighting()),
            std::mem::take(out),
        )
        .animated(self.animation_time())
        .with_subject(entity);
        let mut hidden = false;
        self.native_stuck_in_body_item(mod_api::__private::StuckInBodyItemCall {
            entity,
            kind,
            index,
            direction,
            partial,
            light,
            draw: &mut crate::game::host::draw::GameBlockEntityDrawContext::new(self, &mut draw),
            hidden: &mut hidden,
        });
        *out = draw.into_vertices();
        hidden
    }
}
