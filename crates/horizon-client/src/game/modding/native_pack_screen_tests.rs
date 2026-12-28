//! A mod's own screen in place of Resource Packs and Create World's Data Packs.
use crate::game::{
    Game, Screen,
    native_entity_refs::tests::{run_fresh_cases, with_client_game},
    packs::packs_dir,
};
use horizon_client::options_ui::Page;
use mod_api::{ClientHost, Hooks, ModEntry, ScreenOpening, ScreenOpeningEvent};
use mod_platform::testing::with_mods;
use std::sync::{Arc, Mutex};

/// Answers what it is told to for the pack screens, and notes each time it is asked.
struct Packs(Arc<Mutex<(Option<ScreenOpening>, Vec<String>)>>);
#[mod_api::__subscriptions]
impl Hooks for Packs {
    fn screen_opening(
        &self,
        _host: &dyn ClientHost,
        event: &mut ScreenOpeningEvent<'_>,
    ) -> Option<ScreenOpening> {
        if !event.new.id.ends_with("_packs") {
            return None;
        }
        let mut state = self.0.lock().unwrap();
        state.1.push(event.new.id.to_owned());
        state.0.clone()
    }
}

fn write(folder: &std::path::Path, pack: &str) {
    let dir = folder.join(pack);
    std::fs::create_dir_all(&dir).unwrap();
    let meta = format!(r#"{{"pack":{{"description":"{pack}","pack_format":97}}}}"#);
    std::fs::write(dir.join("pack.mcmeta"), meta).unwrap();
    std::fs::write(dir.join("which.txt"), pack).unwrap();
}
fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}
fn listed(game: &Game<'_>) -> Vec<String> {
    let packs = game.pack_screen_packs();
    packs.into_iter().map(|pack| pack.id).collect()
}

#[test]
#[ignore = "daily"]
fn a_mods_screen_stands_in_for_the_pack_screens() {
    let name = concat!(
        module_path!(),
        "::a_mods_screen_stands_in_for_the_pack_screens"
    );
    let name = name.split_once("::").unwrap().1;
    if run_fresh_cases(name, "HORIZON_PACK_SCREEN_CASE", &["screen"]) {
        return;
    }
    write(&packs_dir(), "low");
    write(&packs_dir(), "high");
    let state = Arc::new(Mutex::new((Some(ScreenOpening::ModScreen), Vec::new())));
    let mods = vec![ModEntry::new("packs", Box::new(Packs(state.clone())))];
    with_mods(mods.into(), || {
        with_client_game(|game| {
            let at = horizon_core::geometry::Vec3::ZERO;
            game.player = Some(horizon_client::motion::PlayerMotion::new(game.motion, at).unwrap());
            assert!(listed(game).is_empty());
            assert!(!game.set_pack_screen_selection(&ids(&["file/low"])));

            // From Options: the mod's screen is up instead, and changes the selection.
            game.open_options_at(false, Page::Main);
            game.ui.options.show(Page::Packs);
            game.settle_title_mode();
            assert_eq!(game.mod_screen(), Some("packs"));
            assert_eq!(state.lock().unwrap().1, ["resource_packs"]);
            let packs = game.pack_screen_packs();
            let low = packs.iter().find(|pack| pack.id == "file/low").unwrap();
            assert_eq!(low.title, mod_api::Text::literal("low"));
            // A pack's description is a run of styled parts.
            assert!(format!("{:?}", low.description).contains(r#"Literal("low")"#));
            assert_eq!(low.source, mod_api::PackSource::Default);
            assert!(!low.required && !low.fixed && !low.hidden);
            assert!(
                packs
                    .iter()
                    .any(|pack| pack.id == "vanilla" && pack.required)
            );
            assert_eq!(
                game.pack_screen_bytes("file/low", "which.txt").unwrap(),
                b"low"
            );
            assert_eq!(game.pack_screen_bytes("vanilla", "pack.mcmeta"), None);
            assert!(game.set_pack_screen_selection(&ids(&["file/low", "file/no", "file/high"])));
            let chosen = ids(&["vanilla", "file/low", "file/high"]);
            assert_eq!(game.pack_screen_selection(), chosen);
            assert_ne!(game.settings.resource_packs, chosen);

            // Closing it closes the page below, which applies the selection.
            game.close_mod_screen();
            assert_eq!(game.screen, Screen::Options);
            assert_eq!(game.ui.options.page(), Page::Main);
            assert_eq!(game.settings.resource_packs, chosen);
            game.settle_title_mode();
            assert_eq!(state.lock().unwrap().1.len(), 1, "asked once");

            // The stock page from the mod's screen: shown, and not asked about again.
            game.ui.options.show(Page::Packs);
            game.settle_title_mode();
            assert_eq!(game.mod_screen(), Some("packs"));
            assert!(game.open_options_page("packs"));
            game.settle_title_mode();
            assert_eq!((game.screen, game.mod_screen()), (Screen::Options, None));
            assert_eq!(game.options_page().as_deref(), Some("packs"));
            assert_eq!(state.lock().unwrap().1.len(), 2);
            let events = game.ui.options.back(&mut game.settings);
            game.handle_option_events(events).unwrap();
            assert_eq!(game.ui.options.page(), Page::Main);

            // A refusal leaves Options where it was; no answer shows the stock page.
            state.lock().unwrap().0 = Some(ScreenOpening::Cancel);
            game.ui.options.show(Page::Packs);
            game.settle_title_mode();
            assert_eq!(
                (game.screen, game.ui.options.page()),
                (Screen::Options, Page::Main)
            );
            state.lock().unwrap().0 = None;
            game.ui.options.show(Page::Packs);
            game.settle_title_mode();
            assert_eq!(
                (game.screen, game.ui.options.page()),
                (Screen::Options, Page::Packs)
            );

            // Create World's Data Packs, over the title.
            state.lock().unwrap().0 = Some(ScreenOpening::ModScreen);
            let new_world = std::env::current_dir().unwrap().join("mcworld-1");
            write(&new_world, "data");
            game.player = None;
            game.title = Some(game.new_title(std::env::current_dir().unwrap().join("saves")));
            game.screen = Screen::Options;
            game.options_from_title = true;
            let resources = game.vanilla_root();
            let options = &mut game.ui.options;
            options.open_data_packs(new_world.clone(), ids(&["vanilla"]), resources, Vec::new());
            game.settle_title_mode();
            assert_eq!(game.mod_screen(), Some("packs"));
            assert_eq!(state.lock().unwrap().1.last().unwrap(), "data_packs");
            assert_eq!(game.pack_screen_dir(), Some(new_world));
            let listed = listed(game);
            for id in ["file/data", "vanilla", "trade_rebalance"] {
                assert!(listed.iter().any(|pack| pack == id), "{id}");
            }
            assert!(!listed.iter().any(|pack| pack == "file/low"));
            assert_eq!(
                game.pack_screen_bytes("file/data", "which.txt").unwrap(),
                b"data"
            );
            assert!(game.set_pack_screen_selection(&ids(&["vanilla", "file/data"])));
            assert_eq!(game.pack_screen_selection(), ["vanilla", "file/data"]);
            game.close_mod_screen();
            assert_eq!((game.screen, game.mod_screen()), (Screen::Playing, None));
            assert_eq!(game.pack_screen_dir(), None);
            assert_eq!(
                game.settings.resource_packs, chosen,
                "the resource packs stay"
            );
        });
    });
}
