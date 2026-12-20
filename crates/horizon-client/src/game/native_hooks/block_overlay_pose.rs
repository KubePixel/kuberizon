use super::*;

impl Game<'_> {
    /// Asks the mods for the pose of the crack and outline of the block at `pos`, of state
    /// `state`, this frame (`pose`: row-major 3x4, in blocks from the block's corner, the
    /// identity on entry).
    pub(in crate::game) fn native_block_overlay_pose(
        &self,
        pos: [i32; 3],
        state: BlockStateId,
        pose: &mut [f32; 12],
    ) {
        self.fire_block_overlay_pose(pos, state, pose);
    }
}
