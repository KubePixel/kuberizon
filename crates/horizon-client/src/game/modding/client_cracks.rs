//! Client crack state belongs to one level and expires independently of new updates.
use super::Game;

impl Game<'_> {
    pub(super) fn expire_client_cracks(&mut self) {
        let now = self.world.game_time;
        self.destroying
            .retain(|_, crack| now.saturating_sub(crack.2) <= 400);
    }

    pub(super) fn reset_client_world(&mut self, seed: i64) {
        self.destroying.clear();
        // Which states the mods' block hooks answer for is the client's, not a level's.
        let positional = self.world.positional.clone();
        let shape_states = self.world.shape_states.clone();
        self.world = Game::world_for_mods(self.res.facts().air, seed);
        self.world.positional = positional;
        self.world.shape_states = shape_states;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "daily"]
    fn client_cracks_clear_expire_and_do_not_cross_worlds() {
        super::super::native_entity_refs::tests::with_client_game(|game| {
            game.destroy_block_progress(-10, [1, 64, 1], 4);
            game.destroy_block_progress(-11, [2, 64, 1], 9);
            assert_eq!(game.destroying.len(), 2);
            game.destroy_block_progress(-10, [1, 64, 1], -1);
            assert!(!game.destroying.contains_key(&-10));
            assert!(game.destroying.contains_key(&-11));
            game.world.game_time += 401;
            game.tick().unwrap();
            assert!(game.destroying.is_empty());
            game.destroy_block_progress(-11, [2, 64, 1], 3);
            game.reset_client_world(0);
            assert!(game.destroying.is_empty());
        });
    }

    /// `C::Login` fills the tables of the states that block hooks answer for, then makes the
    /// level: its world has them too, as after every change of dimension.
    #[test]
    #[ignore = "daily"]
    fn a_new_client_world_keeps_the_block_hook_tables() {
        super::super::native_entity_refs::tests::with_client_game(|game| {
            game.world.positional = [true, false].into();
            game.world.shape_states = [false, true].into();
            game.reset_client_world(0);
            assert_eq!(game.world.positional[..], [true, false]);
            assert_eq!(game.world.shape_states[..], [false, true]);
        });
    }
}
