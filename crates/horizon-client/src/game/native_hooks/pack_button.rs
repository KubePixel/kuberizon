use super::*;

impl Game<'_> {
    /// Whether a mod puts a button on `pack`'s row of the Resource Packs screen, and what it says.
    pub(in crate::game) fn native_pack_button(
        &self,
        pack: &str,
        button: &mut Option<Answered<mod_api::Text>>,
    ) {
        self.fire_pack_button(pack, button);
    }
}

impl Game<'_> {
    /// Asks the mods for their buttons on the listed packs' rows, before the screen is made.
    pub(in crate::game) fn ask_pack_buttons(&mut self) {
        use crate::game::api_values::TryIntoEngine;
        let options = &self.ui.options;
        if options.pack_screen.is_some()
            || options.lists_data_packs()
            || options.page() != horizon_client::options_ui::Page::Packs
            || !mod_api::__private::listened(mod_api::HookId::PackButton)
        {
            return;
        }
        let ask = |pack: &str| {
            let mut button = None;
            self.native_pack_button(pack, &mut button);
            let Answered { mod_id, answer, .. } = button?;
            let label = answer.try_into_engine(&()).ok()?;
            Some((pack.to_owned(), (mod_id.to_owned(), label)))
        };
        let buttons: std::collections::BTreeMap<_, _> = (options.pack_infos.iter())
            .filter_map(|p| ask(&p.id))
            .collect();
        let mut icons = std::collections::BTreeMap::new();
        for (pack, (mod_id, _)) in &buttons {
            let mut sprite = None;
            self.native_pack_button_icon(mod_id, pack, &mut sprite);
            let drawn = |id: &str| {
                let key = horizon_client::button_hooks::gui_sprite_key(id);
                self.gui.atlas.sprites.contains_key(&key)
            };
            if let Some(sprite) = sprite.filter(|id| drawn(id)) {
                let hovered = Some(format!("{sprite}_highlighted")).filter(|id| drawn(id));
                let hovered = hovered.unwrap_or_else(|| sprite.clone());
                icons.insert(pack.clone(), [sprite, hovered]);
            }
        }
        self.ui.options.pack_buttons = buttons;
        self.ui.options.pack_button_icons = icons;
    }
    /// A press of the button a mod put on `pack`'s row: the mod hears of it, then its own screen
    /// opens over the list. False when nothing opened.
    pub(in crate::game) fn press_pack_button(&mut self, pack: &str) -> bool {
        let Some((mod_id, _)) = self.ui.options.pack_buttons.get(pack) else {
            return false;
        };
        let mod_id = mod_id.clone();
        self.audio.play_button_click();
        self.native_pack_button_pressed(&mod_id, pack);
        self.open_mod_screen_over(&mod_id)
    }
}

#[cfg(test)]
mod tests {
    use crate::game::native_entity_refs::tests::with_client_game;
    use horizon_client::options_ui::{Event, Page};
    use mod_api::{ClientHost, Hooks, PackButtonEvent, PackButtonPressedEvent, Text};
    use std::sync::{Arc, Mutex};

    /// `asks` is the pack it wants a button for; what it is told of goes to `heard`.
    struct Options(&'static str, Arc<Mutex<Vec<String>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Options {
        fn pack_button(&self, _: &dyn ClientHost, event: &mut PackButtonEvent<'_>) -> Option<Text> {
            (event.pack == self.0).then(|| Text::literal(self.0))
        }
        fn pack_button_pressed(
            &self,
            _: &mut dyn ClientHost,
            event: &mut PackButtonPressedEvent<'_>,
        ) {
            self.1.lock().unwrap().push(event.pack.to_owned());
        }
        fn pack_button_icon(
            &self,
            _: &dyn ClientHost,
            event: &mut mod_api::PackButtonIconEvent<'_>,
        ) {
            assert_eq!((event.mod_id, event.pack), ("options", "vanilla"));
            *event.sprite = Some("minecraft:widget/button".into());
        }
    }

    /// The Resource Packs screen has the button of the mod that answered for a pack, and its
    /// press tells that mod alone which pack it was.
    #[test]
    #[ignore = "daily"]
    fn a_mods_button_on_a_packs_row_tells_it_the_pack() {
        let heard = [Arc::default(), Arc::default()];
        let entry = |name, pack, i: usize| {
            mod_api::ModEntry::new(name, Box::new(Options(pack, Arc::clone(&heard[i]))))
        };
        let mods = vec![
            entry("other", "file/absent", 0),
            entry("options", "vanilla", 1),
        ];
        mod_platform::testing::with_mods(mods.into(), || {
            with_client_game(|game| {
                game.open_options_at(true, Page::Packs);
                game.ask_pack_buttons();
                let buttons = &game.ui.options.pack_buttons;
                assert_eq!(buttons.keys().collect::<Vec<_>>(), ["vanilla"]);
                let (owner, label) = &buttons["vanilla"];
                assert_eq!(
                    (owner.as_str(), label.plain().as_str()),
                    ("options", "vanilla")
                );
                assert_eq!(
                    game.ui.options.pack_button_icons["vanilla"],
                    [
                        "minecraft:widget/button",
                        "minecraft:widget/button_highlighted"
                    ]
                );
                game.handle_option_events(vec![Event::PackButton("vanilla".into())])
                    .unwrap();
                assert!(!game.press_pack_button("file/absent"));
            });
        });
        assert!(heard[0].lock().unwrap().is_empty());
        assert_eq!(*heard[1].lock().unwrap(), ["vanilla"]);
    }
}
