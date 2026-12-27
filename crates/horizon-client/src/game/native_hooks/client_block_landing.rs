use super::*;

impl Game<'_> {
    /// `Block.fallOn` of the window's own player.
    pub(in crate::game) fn native_client_block_landing(
        &mut self,
        call: super::fire::ClientBlockLandingCall,
    ) {
        self.fire_client_block_landing(call);
    }
}
