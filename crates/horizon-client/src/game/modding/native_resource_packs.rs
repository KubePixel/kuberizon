//! A mod's requests about the player's resource packs, carried out between frames.
use super::{Game, Screen};
use horizon_client::pack_screen::PackInfo;
use horizon_client::packs::SelectionModel;
use std::cell::{Cell, RefCell};

/// What mods asked since the last frame.
#[derive(Default)]
pub(in crate::game) struct Request {
    pub(in crate::game) reload: Cell<bool>,
    selection: RefCell<Option<Vec<String>>>,
}

impl Game<'_> {
    pub(in crate::game) fn reload_resource_packs(&self) -> bool {
        let asked = self.options.is_client_start();
        if asked {
            self.resource_pack_request.reload.set(true);
        }
        asked
    }

    pub(in crate::game) fn selected_resource_packs(&self) -> Vec<String> {
        if self.resource_pack_screen_up() {
            return self.ui.options.chosen_packs();
        }
        self.settings.resource_packs.clone()
    }

    pub(in crate::game) fn set_selected_resource_packs(&self, ids: &[String]) -> bool {
        let asked = self.options.is_client_start();
        if asked {
            *self.resource_pack_request.selection.borrow_mut() = Some(ids.to_vec());
        }
        asked
    }

    /// The Resource Packs screen, or a mod's screen opened over it.
    fn resource_pack_screen_up(&self) -> bool {
        self.ui.options.resource_packs_open()
            && (self.screen == Screen::Options
                || self.native_mod_screen_parent == Some(Screen::Options))
    }

    pub(in crate::game) fn drain_resource_pack_request(&mut self) {
        let selection = self.resource_pack_request.selection.take();
        if let Some(ids) = selection {
            let infos = self.resource_pack_infos();
            let settle = |ids: &[String]| {
                let packs = infos.iter().map(PackInfo::selectable).collect();
                SelectionModel::new(packs, ids).commit()
            };
            let ids = settle(&ids);
            if self.resource_pack_screen_up() {
                self.ui.options.choose_packs(infos, ids);
            } else if ids != settle(&self.settings.resource_packs) {
                self.settings.resource_packs = ids;
                self.settings.save(&Self::options_path());
                self.refresh_pack_lists();
                self.reload_packs();
            }
        }
        if self.resource_pack_request.reload.get() && !self.resource_pack_screen_up() {
            self.reload_packs();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::game::{
        Game,
        native_entity_refs::tests::{run_fresh_cases, with_client_game},
    };
    use horizon_client::options_ui::Page;

    fn write(pack: &str, text: &str) {
        let dir = super::super::packs::packs_dir().join(pack);
        std::fs::create_dir_all(dir.join("assets/demo")).unwrap();
        let meta = br#"{"pack":{"description":"test","pack_format":97}}"#;
        std::fs::write(dir.join("pack.mcmeta"), meta).unwrap();
        std::fs::write(dir.join("assets/demo/which.txt"), text).unwrap();
    }
    fn ids(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }
    /// The next frame's reload, applied, and the text the packs now give.
    fn reloaded(game: &mut Game<'_>) -> String {
        game.drain_resource_pack_request();
        assert!(game.pack_reload.is_some(), "a reload started");
        while game.pack_reload.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(20));
            game.drive_pack_reload();
        }
        game.drain_resource_pack_request();
        assert!(game.pack_reload.is_none(), "one reload");
        let id = mod_api::Identifier::parse("demo:which.txt").unwrap();
        let bytes = game.resource(mod_api::PackType::ClientResources, &id);
        String::from_utf8(bytes.unwrap()).unwrap()
    }
    fn leave_screen(game: &mut Game<'_>) {
        let events = game.ui.options.back(&mut game.settings);
        game.handle_option_events(events).unwrap();
    }

    #[test]
    #[ignore = "daily"]
    fn a_mod_selects_resource_packs_and_loads_them_again() {
        let name = concat!(
            module_path!(),
            "::a_mod_selects_resource_packs_and_loads_them_again"
        );
        let name = name.split_once("::").unwrap().1;
        if run_fresh_cases(name, "HORIZON_RESOURCE_PACKS_CASE", &["packs"]) {
            return;
        }
        write("low", "low");
        write("high", "high");
        with_client_game(|game| {
            assert!(game.set_selected_resource_packs(&ids(&["file/low", "file/no", "file/high"])));
            assert_eq!(reloaded(game), "high");
            let first = ids(&["vanilla", "file/low", "file/high"]);
            assert_eq!(game.selected_resource_packs(), first);
            assert!(game.set_selected_resource_packs(&first[1..]));
            game.drain_resource_pack_request();
            assert!(game.pack_reload.is_none(), "the same selection");
            write("high", "new");
            assert!(game.reload_resource_packs());
            assert_eq!(reloaded(game), "new");

            // Over the open screen both wait for it, and make one reload.
            game.open_options_at(true, Page::Packs);
            assert!(game.set_selected_resource_packs(&ids(&["file/high", "file/low"])));
            assert!(game.reload_resource_packs());
            game.drain_resource_pack_request();
            assert!(game.pack_reload.is_none());
            let second = ids(&["vanilla", "file/high", "file/low"]);
            assert_eq!(game.selected_resource_packs(), second);
            assert_eq!(game.settings.resource_packs, first);
            leave_screen(game);
            assert_eq!(reloaded(game), "low");
            assert_eq!(game.settings.resource_packs, second);

            // A reload asked for there comes when it closes, with no pack moved.
            write("low", "again");
            game.open_options_at(true, Page::Packs);
            assert!(game.reload_resource_packs());
            game.drain_resource_pack_request();
            assert!(game.pack_reload.is_none());
            leave_screen(game);
            assert_eq!(reloaded(game), "again");
        });
    }
}
