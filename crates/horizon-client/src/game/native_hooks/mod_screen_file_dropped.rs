use super::*;

/// The largest dropped file a mod is given.
const LARGEST: u64 = 16 << 20;

impl Game<'_> {
    /// The file `name` holding `data` was dropped on `mod_id`'s own screen.
    pub(in crate::game) fn native_mod_screen_file_dropped(
        &mut self,
        mod_id: &str,
        name: &str,
        data: &[u8],
    ) {
        self.fire_mod_screen_file_dropped(mod_id, name, data);
    }

    /// `Screen.onFilesDrop` on a mod's own screen: the file goes to that mod.
    pub(in crate::game) fn drop_file_on_mod_screen(&mut self, path: &std::path::Path) {
        use std::io::Read;
        let Some(owner) = self.mod_screen().map(str::to_owned) else {
            return;
        };
        if self.screen_over_playing()
            || !path.is_file()
            || !mod_api::__private::listened(mod_api::HookId::ModScreenFileDropped)
        {
            return;
        }
        let mut data = Vec::new();
        let read = std::fs::File::open(path)
            .and_then(|file| file.take(LARGEST + 1).read_to_end(&mut data));
        if read.is_err() || data.len() as u64 > LARGEST {
            log::warn!("Horizon: a file dropped on {owner}'s screen is unreadable or over 16 MiB");
            return;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.native_mod_screen_file_dropped(&owner, &name, &data);
    }
}

#[cfg(test)]
mod tests {
    use crate::game::{Screen, native_entity_refs::tests::with_client_game};
    use mod_api::{ClientHost, Hooks, ModEntry, ModScreenFileDroppedEvent};
    use std::sync::{Arc, Mutex};

    type Files = Arc<Mutex<Vec<(String, Vec<u8>)>>>;
    struct Drops(Files);
    #[mod_api::__subscriptions]
    impl Hooks for Drops {
        fn mod_screen_file_dropped(
            &self,
            _: &mut dyn ClientHost,
            event: &mut ModScreenFileDroppedEvent<'_>,
        ) {
            let file = (event.name.to_owned(), event.data.to_vec());
            self.0.lock().unwrap().push(file);
        }
    }

    #[test]
    #[ignore = "daily"]
    fn a_file_dropped_on_a_mods_screen_reaches_that_mod_alone() {
        let (mine, others) = (Files::default(), Files::default());
        let mods = vec![
            ModEntry::new("mine", Box::new(Drops(mine.clone()))),
            ModEntry::new("other", Box::new(Drops(others.clone()))),
        ];
        let dir = tempfile::tempdir().unwrap();
        let (cape, large) = (dir.path().join("cape.png"), dir.path().join("large.png"));
        std::fs::write(&cape, b"png").unwrap();
        let file = std::fs::File::create(&large).unwrap();
        file.set_len(super::LARGEST + 1).unwrap();
        mod_platform::testing::with_mods(mods.into(), || {
            with_client_game(|game| {
                game.screen = Screen::Playing;
                game.drop_file_on_mod_screen(&cape);
                assert!(mine.lock().unwrap().is_empty(), "no mod's screen is open");
                game.native_mod_screen = Some("mine".into());
                game.screen = Screen::Mod;
                for path in [cape.as_path(), &large, dir.path(), &dir.path().join("gone")] {
                    game.drop_file_on_mod_screen(path);
                }
                let png = ("cape.png".to_owned(), b"png".to_vec());
                assert_eq!(*mine.lock().unwrap(), [png]);
                assert!(others.lock().unwrap().is_empty());
            });
        });
    }
}
