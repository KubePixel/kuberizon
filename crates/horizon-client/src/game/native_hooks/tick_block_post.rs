use super::*;

impl GameLevel<'_> {
    /// `ServerLevel.tickBlock` ran for the block `old` at `pos`; `new` is there now.
    pub(in crate::game) fn native_tick_block_post(
        &mut self,
        ticks: &mut Ticks,
        dimension: LevelDimension,
        pos: BlockPos,
        old: BlockStateId,
        new: BlockStateId,
    ) {
        self.fire_tick_block_post(ticks, dimension, pos, old, new);
    }
}
