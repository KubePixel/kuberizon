use super::*;

impl Game<'_> {
    /// A broken item frame is about to drop itself as `stack`.
    pub(in crate::game) fn native_item_frame_drop(
        &mut self,
        dimension: &str,
        entity: u32,
        pos: [i32; 3],
        stack: &mut ItemStack,
    ) {
        self.fire_item_frame_drop(dimension, entity, pos, stack);
    }
}
