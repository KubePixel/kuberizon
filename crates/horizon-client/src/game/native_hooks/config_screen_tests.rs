#![cfg(test)]
//! `config_screen` (NeoForge's `IConfigScreenFactory`): only the named mod is asked, its answer
//! turns its Config button on, and a press tells it its screen opens.
use crate::game::native_entity_refs::tests::with_client_game;
use mod_api::{ClientHost, ConfigScreenEvent, Hooks, ModEntry};
use std::sync::{Arc, Mutex};

struct Tweaks(Arc<Mutex<Vec<(String, bool)>>>);

#[mod_api::__subscriptions]
impl Hooks for Tweaks {
    fn config_screen(&self, _: &mut dyn ClientHost, event: &mut ConfigScreenEvent<'_>) {
        self.0
            .lock()
            .unwrap()
            .push((event.mod_id.to_owned(), event.open));
        event.provides = true;
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_declares_its_config_screen_and_hears_it_open() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mods: mod_api::Mods = vec![
        ModEntry::new("tweaks", Box::new(Tweaks(heard.clone()))),
        ModEntry::new("other", Box::new(Tweaks(Arc::default()))),
    ]
    .into();
    crate::game::api_values::install_parts(&mods).unwrap();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            assert!(game.mod_has_config_screen("tweaks"));
            assert_eq!(*heard.lock().unwrap(), [("tweaks".to_owned(), false)]);
            // Pressed: the mod hears it opens; a test game has no window for the screen itself.
            assert!(!game.open_mod_config_screen("tweaks"));
            assert_eq!(
                *heard.lock().unwrap().last().unwrap(),
                ("tweaks".to_owned(), true)
            );
            // No such mod: nobody is asked, and nothing opens.
            let asked = heard.lock().unwrap().len();
            assert!(!game.open_mod_config_screen("missing"));
            assert_eq!(heard.lock().unwrap().len(), asked);
        });
    });
}
