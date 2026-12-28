use super::*;

impl Game<'_> {
    /// Whether lightning lights this frame's sky: a flash is on, the player does not hide it and no mod cancels it.
    pub(in crate::game) fn sky_flashes(&self) -> bool {
        if self.flash == 0 || self.settings.file.bool("hideLightningFlashes") {
            return false;
        }
        let mut cancel = false;
        self.native_sky_flash(mod_api::__private::SkyFlashCall {
            cancel: &mut cancel,
        });
        !cancel
    }
    /// Lightning is about to light the sky; a mod may leave it dark.
    pub(in crate::game) fn native_sky_flash(&self, call: mod_api::__private::SkyFlashCall<'_>) {
        self.fire_sky_flash(call);
    }
}

#[cfg(test)]
mod tests {
    use crate::game::native_entity_refs::tests::with_client_game;

    struct Dry;
    #[mod_api::__subscriptions]
    impl mod_api::Hooks for &'static Dry {
        fn sky_flash(
            &self,
            _: &dyn mod_api::ClientHost,
            _: &mut mod_api::SkyFlashEvent,
        ) -> mod_api::Flow {
            mod_api::Flow::Cancel
        }
    }

    /// A flash lights the sky until a mod cancels it or the player hides flashes.
    #[test]
    #[ignore = "daily"]
    fn a_mod_leaves_out_the_flash_of_lightning() {
        with_client_game(|game| {
            game.flash = 0;
            assert!(!game.sky_flashes());
            game.flash = 2;
            assert!(game.sky_flashes());
            let mods = vec![mod_api::ModEntry::new("dry", Box::new(&Dry))];
            mod_platform::testing::with_mods(mods.into(), || assert!(!game.sky_flashes()));
            game.settings.file.set(
                "hideLightningFlashes",
                horizon_client::options_file::V::Bool(true),
            );
            assert!(!game.sky_flashes());
        });
    }
}
