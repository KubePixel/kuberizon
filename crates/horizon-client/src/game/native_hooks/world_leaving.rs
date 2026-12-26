use super::*;
use horizon_client::Result;
use std::time::Instant;

/// The longest the mods hold up leaving a world.
const LONGEST: Duration = Duration::from_secs(5);

impl Game<'_> {
    /// The player leaves the world: whether a mod holds it up.
    pub(in crate::game) fn native_world_leaving(
        &mut self,
        call: mod_api::__private::WorldLeavingCall<'_>,
    ) {
        self.fire_world_leaving(call);
    }

    /// Whether the mods hold up leaving the world (`world_leaving`); `resume_leaving` goes on.
    pub(in crate::game) fn leaving_held(&mut self, quit: bool) -> bool {
        let (since, was_quit) = self.leaving.take().unwrap_or((Instant::now(), false));
        if self.title.is_some()
            || self.saved_for_exit
            || self.pending_save.is_some()
            // The system may not wait: the save goes first.
            || horizon_threads::stop_requests() > 0
            || !mod_api::__private::listened(mod_api::HookId::WorldLeaving)
            || since.elapsed() >= LONGEST
        {
            return false;
        }
        let (quit, mut hold) = (quit || was_quit, false);
        self.native_world_leaving(mod_api::__private::WorldLeavingCall {
            quit,
            hold: &mut hold,
        });
        if hold {
            self.leaving = Some((since, quit));
        }
        hold
    }

    /// Between frames: asks again about a world the mods held.
    pub(in crate::game) fn resume_leaving(&mut self) -> Result<()> {
        match self.leaving {
            Some((_, true)) => self.begin_closing_save(true),
            Some((_, false)) if self.title.is_none() => self.close_world(),
            // Kicked meanwhile.
            _ => {
                self.leaving = None;
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LONGEST;
    use crate::game::native_entity_refs::tests::with_client_game;
    use mod_api::{ClientHost, Hooks, ModEntry, WorldLeavingEvent};
    use std::sync::{Arc, Mutex};

    /// Holds the world this many more times, and what it was asked.
    type State = Arc<Mutex<(u32, Vec<bool>)>>;
    struct Picture(State);
    #[mod_api::__subscriptions]
    impl Hooks for Picture {
        fn world_leaving(&self, _: &mut dyn ClientHost, event: &mut WorldLeavingEvent) {
            let mut state = self.0.lock().unwrap();
            state.1.push(event.quit);
            if state.0 > 0 {
                state.0 -= 1;
                event.hold = true;
            }
        }
    }

    #[test]
    #[ignore = "daily"]
    fn a_mod_holds_up_leaving_a_world_for_a_few_frames() {
        let state = State::default();
        let mods = vec![ModEntry::new("picture", Box::new(Picture(state.clone())))];
        mod_platform::testing::with_mods(mods.into(), || {
            with_client_game(|game| {
                state.lock().unwrap().0 = 2;
                assert!(game.leaving_held(false));
                assert!(game.leaving_held(false));
                assert!(!game.leaving_held(false), "released");
                assert!(game.leaving.is_none());
                assert_eq!(state.lock().unwrap().1, [false; 3]);

                // The window is closed while the mod still holds the world: a quit stays one.
                *state.lock().unwrap() = (u32::MAX, vec![]);
                assert!(game.leaving_held(false));
                game.begin_closing_save(true).unwrap();
                assert!(game.leaving_held(false));
                assert_eq!(state.lock().unwrap().1, [false, true, true]);
                assert!(game.pending_save.is_none(), "the world is still there");
                // Five seconds are enough for anyone.
                let (since, quit) = game.leaving.unwrap();
                game.leaving = Some((since - LONGEST, quit));
                game.resume_leaving().unwrap();
                assert!(game.leaving.is_none() && game.pending_save.is_some());
                assert_eq!(state.lock().unwrap().1.len(), 3);

                // A replay takes the world's place: nobody is asked, not even about a world held
                // before, and nothing closes the world a second time.
                game.pending_save = None;
                assert!(game.leaving_held(false));
                game.close_world_now().unwrap();
                assert!(game.leaving.is_none() && game.pending_save.is_some());
                assert_eq!(state.lock().unwrap().1.len(), 4);
            });
        });
    }
}
