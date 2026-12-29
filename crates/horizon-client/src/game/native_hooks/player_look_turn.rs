use super::*;

impl Game<'_> {
    pub(in crate::game) fn native_player_look_turn(
        &self,
        call: mod_api::__private::PlayerLookTurnCall<'_>,
    ) {
        self.fire_player_look_turn(call);
    }
}
