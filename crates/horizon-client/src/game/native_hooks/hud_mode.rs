use super::*;

impl Game<'_> {
    /// Effective HUD and first-person hand visibility.
    pub(in crate::game) fn hud_mode(&self) -> mod_api::HudMode {
        self.ui.hud_mode()
    }

    /// Set HUD and hand visibility outside a borrowed server guest's turn.
    pub(in crate::game) fn set_hud_mode(&mut self, mode: mod_api::HudMode) {
        if self.native_window() && self.lan_acting.is_none() {
            self.ui.set_hud_mode(mode);
        }
    }

    /// `Minecraft.getUser()`: the name and UUID the player joins with.
    pub(in crate::game) fn account(&self) -> Option<(String, u128)> {
        if !self.native_window() || self.lan_acting.is_some() {
            return None;
        }
        Some(match self.auth() {
            Some(account) => (account.name.clone(), account.uuid),
            None => {
                let name = self.options.player_name();
                let uuid = horizon_protocol::crypto::offline_uuid(&name);
                (name, uuid)
            }
        })
    }

    /// `Options.smoothCamera`: the cinematic camera.
    pub(in crate::game) fn smooth_camera(&self) -> bool {
        self.smooth_camera
    }

    /// Sets `Options.smoothCamera` outside a borrowed server guest's turn.
    pub(in crate::game) fn set_smooth_camera(&mut self, on: bool) {
        if self.native_window() && self.lan_acting.is_none() {
            self.smooth_camera = on;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{ClientHost, ClientTickPreEvent, Hooks, HudMode, ModEntry};
    use mod_platform::testing::with_mods;

    struct ThreeState;
    #[mod_api::__subscriptions]
    impl Hooks for ThreeState {
        fn client_tick_pre(&self, host: &mut dyn ClientHost, _: &mut ClientTickPreEvent) {
            host.set_hud_mode(match host.hud_mode() {
                HudMode::AllVisible => HudMode::NoHud,
                HudMode::NoHud => HudMode::AllHidden,
                _ => HudMode::AllVisible,
            });
        }
    }

    #[test]
    #[ignore = "daily"]
    fn hud_mode_game_bridge_respects_client_and_guest_guards() {
        let mods: mod_api::Mods = vec![ModEntry::new("three-state", Box::new(ThreeState))].into();
        with_mods(mods, || {
            crate::game::native_entity_refs::tests::with_game(|game| {
                for role in [
                    ExecutionRole::IntegratedServer,
                    ExecutionRole::DedicatedServer,
                ] {
                    game.options.execution_role = role;
                    game.set_hud_mode(HudMode::NoHud);
                    assert_eq!(game.hud_mode(), HudMode::AllVisible);
                }
                game.options.execution_role = ExecutionRole::Client;
                for mode in [HudMode::NoHud, HudMode::AllHidden, HudMode::AllVisible] {
                    game.fire_client_tick_pre();
                    assert_eq!(game.hud_mode(), mode);
                }
                game.lan_acting = Some(17);
                game.fire_client_tick_pre();
                assert_eq!(game.hud_mode(), HudMode::AllVisible);
                game.lan_acting = None;
                game.fire_client_tick_pre();
                assert_eq!(game.hud_mode(), HudMode::NoHud);
                assert!(game.ui.hands_drawn(false, false, true, true, false));
                game.toggle_hide_gui();
                assert_eq!(game.hud_mode(), HudMode::AllVisible);
                game.toggle_hide_gui();
                assert_eq!(game.hud_mode(), HudMode::AllHidden);
                // The account, under the same guards.
                game.options.player_name = Some("Steve".into());
                let steve = horizon_protocol::crypto::offline_uuid("Steve");
                assert_eq!(game.account(), Some(("Steve".into(), steve)));
                game.options.split_guest = true;
                let signed_in =
                    horizon_client::auth::AuthSession::new("Alex", 0x2a, "made-up-token");
                game.split_auth = Some(std::sync::Arc::new(signed_in));
                assert_eq!(game.account(), Some(("Alex".into(), 0x2a)));
                game.options.split_guest = false;
                game.lan_acting = Some(17);
                assert_eq!(game.account(), None);
                game.lan_acting = None;
                // The cinematic camera, under the same guards.
                game.set_smooth_camera(true);
                assert!(game.smooth_camera());
                game.lan_acting = Some(17);
                game.set_smooth_camera(false);
                assert!(game.smooth_camera());
                game.lan_acting = None;
                game.options.execution_role = ExecutionRole::DedicatedServer;
                game.set_smooth_camera(false);
                assert!(game.smooth_camera());
                assert_eq!(game.account(), None);
            });
        });
    }
}
