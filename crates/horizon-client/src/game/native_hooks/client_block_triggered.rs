use super::*;

impl Game<'_> {
    /// The client ran block event (`b0`, `b1`) of the server's `block` at `pos`
    /// (`ClientLevel.blockEvent`), after the game's own handling. Client-side.
    pub(in crate::game) fn native_client_block_triggered(
        &mut self,
        pos: BlockPos,
        block: &str,
        b0: i32,
        b1: i32,
    ) {
        self.fire_client_block_triggered(pos, block, b0, b1);
    }
}
