use super::*;

impl Game<'_> {
    /// A player's death message in `ServerPlayer.die`, built and not yet sent.
    pub(in crate::game) fn native_player_death_message(
        &mut self,
        player: u128,
        message: &mut Option<Text>,
    ) {
        self.fire_player_death_message(player, message);
    }
}
