use super::*;

impl Game<'_> {
    /// The time the clouds drift by, in ticks; a mod may change it.
    pub(in crate::game) fn native_cloud_time(&self, time: &mut f64) {
        self.fire_cloud_time(time);
    }
}

impl Game<'_> {
    /// [`Self::native_cloud_time`] for this frame, as the whole ticks and the rest.
    pub(in crate::game) fn cloud_time_now(&self, partial: f64) -> (i64, f64) {
        let game_time = self.world.game_time;
        if !mod_api::__private::listened(mod_api::HookId::CloudTime) {
            return (game_time, partial);
        }
        let mut time = game_time as f64 + partial;
        self.native_cloud_time(&mut time);
        if !time.is_finite() {
            return (game_time, partial);
        }
        (time.floor() as i64, time - time.floor())
    }
}

#[cfg(test)]
mod tests {
    use crate::game::native_entity_refs::tests::with_client_game;

    struct Fast;
    #[mod_api::__subscriptions]
    impl mod_api::Hooks for Fast {
        fn cloud_time(&self, _: &dyn mod_api::ClientHost, event: &mut mod_api::CloudTimeEvent) {
            event.time = if event.time < 1000.0 {
                event.time * 2.5
            } else {
                f64::NAN
            };
        }
    }

    /// The clouds drift by the time a mod gives, split into ticks and the rest, and by the
    /// game's for a time that is no number.
    #[test]
    #[ignore = "daily"]
    fn a_mod_speeds_up_the_clouds() {
        with_client_game(|game| {
            game.world.game_time = 101;
            assert_eq!(game.cloud_time_now(0.5), (101, 0.5));
            let mods = vec![mod_api::ModEntry::new("fast", Box::new(Fast))];
            mod_platform::testing::with_mods(mods.into(), || {
                assert_eq!(game.cloud_time_now(0.5), (253, 0.75));
                game.world.game_time = 2000;
                assert_eq!(game.cloud_time_now(0.5), (2000, 0.5));
            });
        });
    }
}
