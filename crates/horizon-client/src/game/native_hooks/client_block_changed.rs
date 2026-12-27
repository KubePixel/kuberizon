use super::*;

impl Game<'_> {
    /// The block at `pos` of the client's level went from `old` to `new`.
    pub(in crate::game) fn native_client_block_changed(&mut self, call: ClientBlockChangedCall) {
        self.fire_client_block_changed(call);
    }
}
