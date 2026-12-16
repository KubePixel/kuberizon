use super::*;

impl Game<'_> {
    /// Asks the mods for the pose of the block entity at `pos`, of state `state`, this frame
    /// (`pose`: row-major 3x4, in blocks from the block's corner, the identity on entry).
    pub(in crate::game) fn native_block_entity_pose(
        &self,
        pos: [i32; 3],
        state: BlockStateId,
        pose: &mut [f32; 12],
    ) {
        self.fire_block_entity_pose(pos, state, pose);
    }
}
