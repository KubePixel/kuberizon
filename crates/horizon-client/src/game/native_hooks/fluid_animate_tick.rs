use super::*;

impl Game<'_> {
    /// The display tick reached `fluid` at `pos`, in the block `state`.
    pub(in crate::game) fn native_fluid_animate_tick(
        &mut self,
        fluid: mod_api::FluidState,
        state: BlockStateId,
        pos: horizon_core::position::BlockPos,
    ) {
        self.fire_fluid_animate_tick(fluid, state, pos);
    }
}
