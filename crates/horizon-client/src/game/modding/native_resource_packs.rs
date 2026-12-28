//! A mod's requests about the player's resource packs, carried out between frames.
use super::api_values::TryIntoApi;
use super::{Game, Screen};
use horizon_client::pack_screen::{Compat, PackInfo};
use horizon_client::packs::{self, Pack, SelectionModel};
use std::cell::{Cell, RefCell};

/// What mods asked since the last frame.
#[derive(Default)]
pub(in crate::game) struct Request {
    pub(in crate::game) reload: Cell<bool>,
    /// The open pack screen's selection applies without closing it.
    apply: Cell<bool>,
    selection: RefCell<Option<Vec<String>>>,
    /// The repository's packs as last listed, whose files mods read.
    pub(in crate::game) listed: RefCell<Option<Vec<Pack>>>,
    /// Create World's data packs as `pack_screen_packs` last listed them.
    listed_data: RefCell<Vec<Pack>>,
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

    /// The packs `resource_pack_infos` lists, `vanilla` aside.
    fn list_packs(&self) -> Vec<Pack> {
        let mut packs = packs::discover(&self.vanilla_root(), &super::packs::packs_dir());
        let client = mod_api::PackType::ClientResources;
        packs.extend(super::pack_finders::discover(client, &self.mods));
        packs.extend(self.server_packs.active.iter().cloned());
        packs
    }

    pub(in crate::game) fn available_resource_packs(&self) -> Vec<String> {
        if !self.options.is_client_start() {
            return Vec::new();
        }
        let packs = self.list_packs();
        let ids = packs.iter().map(|pack| pack.id.clone()).collect();
        *self.resource_pack_request.listed.borrow_mut() = Some(packs);
        ids
    }

    pub(in crate::game) fn resource_pack_bytes(&self, pack: &str, path: &str) -> Option<Vec<u8>> {
        if !self.options.is_client_start() {
            return None;
        }
        if self.resource_pack_request.listed.borrow().is_none() {
            let packs = self.list_packs();
            *self.resource_pack_request.listed.borrow_mut() = Some(packs);
        }
        let listed = self.resource_pack_request.listed.borrow();
        let pack = listed.as_ref()?.iter().find(|listed| listed.id == pack)?;
        pack.file(path, mod_api::MAX_RESOURCE_BYTES)
    }

    pub(in crate::game) fn pack_screen_dir(&self) -> Option<std::path::PathBuf> {
        if self.resource_pack_screen_up() {
            return Some(super::packs::packs_dir());
        }
        self.options_up()
            .then(|| self.ui.options.data_pack_dir())
            .flatten()
    }

    /// What the pack screen that is up lists; None with none up.
    fn pack_screen_infos(&self) -> Option<Vec<PackInfo>> {
        if self.resource_pack_screen_up() {
            let kind = mod_api::PackType::ClientResources;
            let additional = super::pack_finders::discover(kind, &self.mods);
            let server = &self.server_packs.active;
            return Some(super::packs::pack_infos(
                &self.vanilla_root(),
                server,
                &additional,
            ));
        }
        self.pack_screen_dir()
            .map(|_| self.ui.options.data_pack_infos())
    }

    pub(in crate::game) fn pack_screen_packs(&self) -> Vec<mod_api::PackScreenPack> {
        let Some(infos) = self.pack_screen_infos() else {
            return Vec::new();
        };
        if self.resource_pack_screen_up() {
            *self.resource_pack_request.listed.borrow_mut() = Some(self.list_packs());
        } else if let Some(dir) = self.pack_screen_dir() {
            let mut packs = packs::folder(&dir, horizon_core::version::DATA_PACK_FORMAT);
            let kind = mod_api::PackType::ServerData;
            packs.extend(super::pack_finders::discover(kind, &self.mods));
            *self.resource_pack_request.listed_data.borrow_mut() = packs;
        }
        infos.into_iter().map(screen_pack).collect()
    }

    pub(in crate::game) fn pack_screen_selection(&self) -> Vec<String> {
        if self.pack_screen_dir().is_none() {
            return Vec::new();
        }
        self.ui.options.chosen_packs()
    }

    pub(in crate::game) fn set_pack_screen_selection(&mut self, ids: &[String]) -> bool {
        let Some(infos) = self.pack_screen_infos() else {
            return false;
        };
        let packs = infos.iter().map(PackInfo::selectable).collect();
        let ids = SelectionModel::new(packs, ids).commit();
        self.ui.options.choose_packs(infos, ids);
        true
    }

    pub(in crate::game) fn apply_pack_screen_selection(&mut self) -> bool {
        let asked = self.resource_pack_screen_up();
        if asked {
            self.resource_pack_request.apply.set(true);
        }
        asked
    }

    pub(in crate::game) fn pack_screen_bytes(&self, pack: &str, path: &str) -> Option<Vec<u8>> {
        self.pack_screen_dir()?;
        if pack == "vanilla" {
            return (path == "pack.png")
                .then(|| std::fs::read(self.vanilla_root().join(path)).ok())
                .flatten();
        }
        if self.resource_pack_screen_up() {
            return self.resource_pack_bytes(pack, path);
        }
        let listed = self.resource_pack_request.listed_data.borrow();
        let pack = listed.iter().find(|listed| listed.id == pack)?;
        pack.file(path, mod_api::MAX_RESOURCE_BYTES)
    }

    /// A pack page that just opened asks `screen_opening`, as the `setScreen` of vanilla's
    /// `PackSelectionScreen` does. Run before the page is drawn: a mod's own screen shows in its
    /// place, over the page, which closes with it (`close_replaced_pack_page`).
    pub(in crate::game) fn settle_pack_page(&mut self) {
        if self.screen != Screen::Options || !self.ui.options.take_new_pack_page() {
            return;
        }
        self.resource_pack_request.listed_data.borrow_mut().clear();
        let id = match self.ui.options.lists_data_packs() {
            true => "data_packs",
            false => "resource_packs",
        };
        match self.pack_page_opening(id) {
            Some((mod_api::ScreenOpening::Cancel, _)) => self.leave_pack_page(),
            Some((mod_api::ScreenOpening::ModScreen, owner)) => {
                self.native_mod_screen_for_packs = self.put_mod_screen_over(owner);
            }
            _ => {}
        }
    }

    /// A mod's screen closed: the pack page it stood in for closes as its Done closes it.
    pub(in crate::game) fn close_replaced_pack_page(&mut self) {
        if std::mem::take(&mut self.native_mod_screen_for_packs)
            && self.screen == Screen::Options
            && self.ui.options.page() == horizon_client::options_ui::Page::Packs
        {
            self.leave_pack_page();
        }
    }

    fn leave_pack_page(&mut self) {
        let events = self.ui.options.back(&mut self.settings);
        if let Err(e) = self.handle_option_events(events) {
            log::error!("could not close the pack screen: {e}");
        }
    }

    /// The options screens, or a mod's screen opened over them.
    fn options_up(&self) -> bool {
        self.screen == Screen::Options || self.native_mod_screen_parent == Some(Screen::Options)
    }

    fn resource_pack_screen_up(&self) -> bool {
        self.options_up() && self.ui.options.resource_packs_open()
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
        // Closed meanwhile, the screen applied its selection itself.
        if self.resource_pack_request.apply.take() && self.resource_pack_screen_up() {
            let ids = self.ui.options.applied_packs();
            if ids != self.settings.resource_packs {
                self.settings.resource_packs = ids;
                self.settings.save(&Self::options_path());
                self.reload_packs();
            }
        }
        if self.resource_pack_request.reload.get() && !self.resource_pack_screen_up() {
            self.reload_packs();
        }
    }
}

fn screen_pack(info: PackInfo) -> mod_api::PackScreenPack {
    // A text too deep for the API reads as its plain words rather than dropping the pack.
    let text = |text: &horizon_client::text::Text| {
        text.try_into_api()
            .unwrap_or_else(|_| mod_api::Text::literal(text.plain()))
    };
    mod_api::PackScreenPack {
        title: text(&info.title),
        description: text(&info.description),
        id: info.id,
        source: super::native_resources::pack_source(info.source),
        compatibility: match info.compat {
            Compat::Compatible => mod_api::PackCompatibility::Compatible,
            Compat::TooOld => mod_api::PackCompatibility::TooOld,
            Compat::TooNew => mod_api::PackCompatibility::TooNew,
            Compat::Unknown => mod_api::PackCompatibility::Unknown,
        },
        required: info.required,
        position: match info.position {
            packs::Position::Top => mod_api::PackPosition::Top,
            packs::Position::Bottom => mod_api::PackPosition::Bottom,
        },
        fixed: info.fixed,
        hidden: info.hidden,
    }
}

#[cfg(test)]
mod tests {
    use super::super::packs::packs_dir;
    use crate::game::{
        Game, Screen,
        native_entity_refs::tests::{run_fresh_cases, with_client_game},
    };
    use horizon_client::options_ui::Page;

    fn write(pack: &str, text: &str) {
        let dir = packs_dir().join(pack);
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

            // Any pack of the repository is read by its id, and nothing outside it.
            write("off", "off");
            let available = game.available_resource_packs();
            for id in ["file/low", "file/high", "file/off", "high_contrast"] {
                assert!(available.iter().any(|listed| listed == id), "{id}");
            }
            let read = |path: &str| game.resource_pack_bytes("file/off", path);
            assert_eq!(read("assets/demo/which.txt").unwrap(), b"off");
            assert!(read("pack.mcmeta").is_some());
            for outside in ["../low/pack.mcmeta", "assets/demo/no.txt", "C:/pack.mcmeta"] {
                assert_eq!(read(outside), None, "{outside}");
            }
            assert_eq!(game.resource_pack_bytes("vanilla", "pack.mcmeta"), None);

            // Over the open screen both wait for it, and make one reload.
            assert_eq!(game.pack_screen_dir(), None);
            game.open_options_at(true, Page::Packs);
            assert_eq!(game.pack_screen_dir(), Some(packs_dir()));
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

            // Applied with the screen open: one reload, the screen stays, and its Done has
            // nothing left to load.
            assert!(!game.apply_pack_screen_selection(), "no pack screen up");
            game.open_options_at(true, Page::Packs);
            assert!(game.set_pack_screen_selection(&first));
            assert!(game.apply_pack_screen_selection());
            assert_eq!(reloaded(game), "new");
            assert_eq!(game.settings.resource_packs, first);
            assert_eq!(game.ui.options.page(), Page::Packs);
            assert_eq!(game.pack_screen_selection(), first);
            assert!(game.apply_pack_screen_selection());
            game.drain_resource_pack_request();
            assert!(game.pack_reload.is_none(), "the same selection");
            leave_screen(game);
            assert!(game.pack_reload.is_none(), "applied already");
            game.open_options_at(true, Page::Packs);
            assert!(game.set_pack_screen_selection(&second));
            leave_screen(game);
            assert_eq!(reloaded(game), "low");

            // A reload asked for there comes when it closes, with no pack moved.
            write("low", "again");
            game.open_options_at(true, Page::Packs);
            assert!(game.reload_resource_packs());
            game.drain_resource_pack_request();
            assert!(game.pack_reload.is_none());
            leave_screen(game);
            assert_eq!(reloaded(game), "again");

            let new_world = std::env::current_dir().unwrap().join("mcworld-1");
            let resources = game.vanilla_root();
            let options = &mut game.ui.options;
            options.open_data_packs(new_world.clone(), Vec::new(), resources, Vec::new());
            game.screen = Screen::Options;
            assert_eq!(game.pack_screen_dir(), Some(new_world));
            game.screen = Screen::Playing;
            assert_eq!(game.pack_screen_dir(), None);
        });
    }
}
