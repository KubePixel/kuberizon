use super::*;

impl Game<'_> {
    /// The server placed the window's own player.
    pub(in crate::game) fn native_client_player_position(
        &mut self,
        call: mod_api::__private::ClientPlayerPositionCall,
    ) {
        self.fire_client_player_position(call);
    }
}
