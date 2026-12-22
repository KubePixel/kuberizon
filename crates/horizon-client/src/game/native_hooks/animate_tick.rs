use super::*;

impl Game<'_> {
    /// `Block.animateTick`: the client's random display tick picked `picks` (in pick order)
    /// around the player's block `player`; the parts of each picked block's state hear it.
    /// Client-side.
    pub(in crate::game) fn animate_ticked(&mut self, picks: Vec<[i32; 3]>, player: [i32; 3]) {
        let player = horizon_core::position::BlockPos::new(player[0], player[1], player[2]);
        let fluids = mod_api::__private::listened(mod_api::HookId::FluidAnimateTick);
        for [x, y, z] in picks {
            let state = self.world.block(x, y, z);
            if fluids
                && let Some(fluid) = self.client_fluid_state([x, y, z])
                && !fluid.is_empty()
            {
                let pos = horizon_core::position::BlockPos::new(x, y, z);
                self.native_fluid_animate_tick(fluid, state, pos);
            }
            if crate::game::api_values::block_state::block_listens(
                mod_api::HookId::AnimateTick,
                state,
            ) {
                self.native_animate_tick(super::fire::AnimateTickCall {
                    state,
                    pos: horizon_core::position::BlockPos::new(x, y, z),
                    player,
                });
            }
        }
    }

    pub(in crate::game) fn native_animate_tick(&mut self, call: super::fire::AnimateTickCall) {
        self.fire_animate_tick(call);
    }
}
