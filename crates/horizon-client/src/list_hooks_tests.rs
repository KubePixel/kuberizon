//! The title's list hooks on real lists of worlds and servers.
use crate::multiplayer::{Outcome, Screen, servers_file};
use crate::title::{Action, Mode, Title};
use horizon_core::nbt::Tag;
use horizon_protocol::servers::{self, ServerEntry};
use mod_api::{
    Flow, Hooks, ModEntry, NewWorldDataPacksEvent, ServerEditedEvent, ServerListOrderEvent,
    ServerListSwapEvent, ServerSelectedEvent, WorldListOrderEvent, WorldOpeningEvent,
    WorldSelectedEvent,
};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Favorites {
    worlds: Vec<&'static str>,
    asked: Vec<Vec<String>>,
    servers: Vec<&'static str>,
    swaps: Vec<(u32, String, u32, String)>,
    selected: Vec<String>,
    edited: Vec<[String; 4]>,
    opened: Vec<String>,
}
struct Lists(Arc<Mutex<Favorites>>);
#[mod_api::__subscriptions]
impl Hooks for Lists {
    fn world_list_order(&self, event: &mut WorldListOrderEvent<'_>) {
        let mut state = self.0.lock().unwrap();
        state.asked.push(event.worlds.clone());
        // Favorites first, then nothing about the rest but an id that is no world.
        event
            .worlds
            .retain(|id| state.worlds.contains(&id.as_str()));
        event.worlds.insert(0, "no such world".into());
    }
    fn new_world_data_packs(&self, event: &mut NewWorldDataPacksEvent<'_>) {
        let mut state = self.0.lock().unwrap();
        state.asked.push(std::mem::take(event.packs));
        event.packs.extend(state.worlds.iter().map(|&id| id.into()));
    }
    fn server_list_order(&self, event: &mut ServerListOrderEvent<'_>) {
        let state = self.0.lock().unwrap();
        assert_eq!(event.names.len(), event.addresses.len());
        let names = event.names;
        event
            .order
            .retain(|&i| state.servers.contains(&names[i as usize].as_str()));
        event.order.extend([99, 0, 0]);
    }
    fn world_selected(&self, event: &mut WorldSelectedEvent<'_>) {
        let mut state = self.0.lock().unwrap();
        state.selected.push(event.level_id.into());
        event.can_delete = !state.worlds.contains(&event.level_id);
    }
    fn server_selected(&self, event: &mut ServerSelectedEvent<'_>) {
        let mut state = self.0.lock().unwrap();
        let server = format!("{} {} {}", event.index, event.name, event.address);
        state.selected.push(server);
        event.can_delete = !state.servers.contains(&event.name);
    }
    fn server_edited(&self, event: &mut ServerEditedEvent<'_>) {
        let (old, new) = (
            (event.old_name, event.old_address),
            (event.name, event.address),
        );
        let edit = [old.0, old.1, new.0, new.1].map(str::to_owned);
        self.0.lock().unwrap().edited.push(edit);
    }
    fn world_opening(&self, event: &mut WorldOpeningEvent<'_>) {
        let mut state = self.0.lock().unwrap();
        let world = format!("{} {:?} {}", event.level_id, event.version, event.older);
        state.opened.push(world);
        event.backup = event.older;
    }
    /// A favorite does not cross into the others.
    fn server_list_swap(&self, event: &mut ServerListSwapEvent<'_>) -> Flow {
        let mut state = self.0.lock().unwrap();
        state.swaps.push((
            event.from,
            event.from_address.to_owned(),
            event.to,
            event.to_address.to_owned(),
        ));
        if state.servers.contains(&event.from_name) == state.servers.contains(&event.to_name) {
            Flow::Continue
        } else {
            Flow::Cancel
        }
    }
}
fn with_lists(check: impl FnOnce(&Mutex<Favorites>)) {
    let state: Arc<Mutex<Favorites>> = Arc::default();
    let mods = vec![ModEntry::new("lists", Box::new(Lists(state.clone())))].into();
    mod_platform::testing::with_mods(mods, || check(&state));
}
/// A title whose saves are `a` to `d`, `a` played last.
fn title(root: &std::path::Path) -> Title {
    for (i, name) in ["a", "b", "c", "d"].into_iter().enumerate() {
        let data = Tag::compound([
            ("LevelName", Tag::String(name.into())),
            ("LastPlayed", Tag::Long(5000 - i as i64)),
        ]);
        let file = root.join("saves").join(name).join("level.dat");
        crate::save::write_dat(&file, Tag::compound([("Data", data)])).unwrap();
    }
    Title::new(root.join("saves"), root, "")
}
fn shown(title: &Title) -> (String, Option<usize>) {
    let Mode::Select { worlds, selected } = &title.mode else {
        panic!("the world list is open")
    };
    (
        worlds.iter().map(|w| w.folder.as_str()).collect(),
        *selected,
    )
}

#[test]
fn a_mod_puts_its_favorite_worlds_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut title = title(dir.path());
    title.enter_singleplayer();
    assert_eq!(shown(&title).0, "abcd", "the last played first");
    with_lists(|state| {
        state.lock().unwrap().worlds = vec!["c", "d"];
        title.enter_singleplayer();
        assert_eq!(state.lock().unwrap().asked, [["a", "b", "c", "d"]]);
        assert_eq!(shown(&title).0, "cdab");
        // The favorite is gone: the next filling starts from vanilla's order again, and the
        // selection stays on its world.
        let Mode::Select { selected, .. } = &mut title.mode else {
            unreachable!()
        };
        *selected = Some(2);
        state.lock().unwrap().worlds = vec!["d"];
        title.order_lists();
        assert_eq!(state.lock().unwrap().asked[1], ["a", "b", "c", "d"]);
        assert_eq!(shown(&title), ("dabc".into(), Some(1)));
    });
}

#[test]
fn a_mod_chooses_the_data_packs_a_new_world_starts_with() {
    use crate::pack_screen::{Compat, PackInfo, Source};
    let dir = tempfile::tempdir().unwrap();
    let pack = |id: &str, required| {
        let source = crate::resource_source::ResourceSource::directory(dir.path().join(id));
        let mut pack = crate::datapack::DataPack::from_source(id.into(), source);
        pack.selection = Some(PackInfo {
            id: id.into(),
            title: crate::text::Text::literal(id),
            description: crate::text::Text::empty(),
            description_style: Default::default(),
            source: Source::Default,
            compat: Compat::Compatible,
            icon: None,
            required,
            position: crate::packs::Position::Top,
            fixed: false,
            hidden: false,
            default_enabled: id == "on",
        });
        Arc::new(pack)
    };
    let packs = [("on", false), ("off", false), ("must", true)];
    let mut title = Title::new(dir.path().join("saves"), dir.path(), "");
    title.set_additional_data_packs(packs.map(|(id, required)| pack(id, required)).into());
    let opened = |title: &mut Title| {
        title.enter_singleplayer();
        let mut ids = title.data_packs();
        assert_eq!(ids.remove(0), "vanilla");
        ids.sort();
        ids
    };
    assert_eq!(opened(&mut title), ["must", "on"]);
    with_lists(|state| {
        state.lock().unwrap().worlds = vec!["vanilla", "off", "no such pack"];
        assert_eq!(opened(&mut title), ["must", "off"]);
        // The list of worlds, empty, asks for its order first.
        let mut given = std::mem::take(&mut state.lock().unwrap().asked);
        given[1].sort();
        assert_eq!(given, [vec![], vec!["must", "on", "vanilla"]]);
        // The player's own choice on the page is not asked about.
        title.set_data_packs(vec!["vanilla".into()]);
        title.finish_preparing();
        assert_eq!(title.data_packs(), ["vanilla"]);
        assert!(state.lock().unwrap().asked.is_empty());
    });
}

/// At 427 by 240 the server rows start at x 61, y 35, 36 high; a row's icon is 2 pixels inside it.
#[test]
fn a_mod_keeps_its_favorite_servers_first() {
    const SIZE: (f32, f32) = (427.0, 240.0);
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    std::fs::create_dir_all(&saves).unwrap();
    let file = servers_file(&saves);
    let list: Vec<ServerEntry> = ["a", "b", "c", "d"]
        .iter()
        .map(|n| ServerEntry::new(n, &format!("127.0.0.1:{}", n.as_bytes()[0])))
        .collect();
    servers::save(&file, &list).unwrap();
    let saved = || -> String { servers::load(&file).into_iter().map(|s| s.name).collect() };
    let shown = |screen: &Screen| -> (String, Option<usize>) {
        let Screen::List {
            servers, selected, ..
        } = screen
        else {
            panic!("the server list is open")
        };
        (servers.iter().map(|s| s.name.as_str()).collect(), *selected)
    };
    with_lists(|state| {
        state.lock().unwrap().servers = vec!["b", "d"];
        let mut screen = Screen::list(&saves);
        assert_eq!(shown(&screen).0, "bdac");
        assert_eq!(saved(), "bdac", "Edit and Delete go by the row of the file");
        // Shift and Down: among the favorites, then not past them.
        screen.arrow(false, false, SIZE, &saves);
        screen.arrow(false, true, SIZE, &saves);
        assert_eq!(shown(&screen), ("dbac".into(), Some(1)));
        screen.arrow(false, true, SIZE, &saves);
        assert_eq!(shown(&screen), ("dbac".into(), Some(1)));
        let b = ("127.0.0.1:98".to_owned(), "127.0.0.1:97".to_owned());
        assert_eq!(state.lock().unwrap().swaps[1], (1, b.0, 2, b.1));
        // The up arrow of the icon of `a`, and a drag of `c` to the top: it stops below `b`.
        screen.click(None, 64.0, 35.0 + 72.0 + 3.0, SIZE, &saves);
        assert_eq!(shown(&screen), ("dbac".into(), Some(1)));
        screen.click(None, 150.0, 35.0 + 108.0 + 10.0, SIZE, &saves);
        screen.drag(40.0, SIZE);
        screen.release(&saves);
        assert_eq!(shown(&screen), ("dbca".into(), Some(2)));
        assert_eq!(saved(), "dbca");
        assert!(screen.move_selected(false, &saves));
        assert_eq!(saved(), "dbca", "a controller's move is refused too");
    });
}

/// The Delete buttons are 14 on Select World and 44 on Multiplayer.
#[test]
fn a_mod_greys_out_delete_for_its_favorites() {
    const SIZE: (f32, f32) = (427.0, 240.0);
    let dir = tempfile::tempdir().unwrap();
    let mut title = title(dir.path());
    let saves = dir.path().join("saves");
    let list = [
        ServerEntry::new("s", "1.2.3.4"),
        ServerEntry::new("t", "5.6.7.8"),
    ];
    servers::save(&servers_file(&saves), &list).unwrap();
    with_lists(|state| {
        state.lock().unwrap().worlds = vec!["b"];
        state.lock().unwrap().servers = vec!["t"];
        title.enter_singleplayer();
        let mut world = |row| {
            let Mode::Select { selected, .. } = &mut title.mode else {
                unreachable!()
            };
            *selected = row;
            let buttons = title.buttons(SIZE.0, SIZE.1);
            buttons.iter().find(|b| b.id == 14).unwrap().enabled
        };
        assert!(!world(None));
        assert!(state.lock().unwrap().selected.is_empty());
        // `b` is listed first.
        assert!(!world(Some(0)));
        assert!(world(Some(1)));
        assert_eq!(state.lock().unwrap().selected, ["b", "a"]);

        let mut screen = Screen::list(&saves);
        let mut server = |row| {
            let Screen::List { selected, .. } = &mut screen else {
                unreachable!()
            };
            *selected = row;
            let buttons = screen.buttons(SIZE.0, SIZE.1);
            buttons.iter().find(|b| b.5 == 44).unwrap().4
        };
        state.lock().unwrap().selected.clear();
        assert!(!server(None));
        assert!(!server(Some(0)));
        assert!(server(Some(1)));
        assert_eq!(
            state.lock().unwrap().selected,
            ["0 t 5.6.7.8", "1 s 1.2.3.4"]
        );
    });
}

/// Edit Server Info's Done is button 50.
#[test]
fn a_mod_hears_a_server_being_renamed() {
    const SIZE: (f32, f32) = (427.0, 240.0);
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    std::fs::create_dir_all(&saves).unwrap();
    servers::save(&servers_file(&saves), &[ServerEntry::new("s", "1.2.3.4")]).unwrap();
    with_lists(|state| {
        let mut screen = Screen::list(&saves);
        let Screen::List { selected, .. } = &mut screen else {
            unreachable!()
        };
        *selected = Some(0);
        let mut done = |open: u8, typed: (&str, &str)| {
            let Outcome::Open(mut edit) = screen.click(Some(open), 0.0, 0.0, SIZE, &saves) else {
                panic!("the page opens")
            };
            let Screen::Edit { name, address, .. } = &mut *edit else {
                panic!("the edit page is open")
            };
            (*name, *address) = (typed.0.into(), typed.1.into());
            edit.click(Some(50), 0.0, 0.0, SIZE, &saves);
        };
        // Add Server, then Edit.
        done(42, ("new", "9.9.9.9"));
        assert!(state.lock().unwrap().edited.is_empty());
        done(43, (" renamed ", "5.6.7.8"));
        let edit = ["s", "1.2.3.4", "renamed", "5.6.7.8"].map(str::to_owned);
        assert_eq!(state.lock().unwrap().edited, [edit]);
    });
}

/// Play Selected World is button 10, the prompt's second answer 41, Re-Create 15.
#[test]
fn a_mod_asks_for_a_backup_of_an_older_world() {
    let dir = tempfile::tempdir().unwrap();
    let mut title = title(dir.path());
    let save = |name: &str, data_version: i32| {
        let version = Tag::compound([
            ("Name", Tag::String("26.2".into())),
            ("Id", Tag::Int(data_version)),
        ]);
        let data = Tag::compound([
            ("LevelName", Tag::String(name.into())),
            ("LastPlayed", Tag::Long(9000)),
            ("DataVersion", Tag::Int(data_version)),
            ("Version", version),
        ]);
        let file = dir.path().join("saves").join(name).join("level.dat");
        crate::save::write_dat(&file, Tag::compound([("Data", data)])).unwrap();
    };
    let now = horizon_core::version::DATA_VERSION;
    let press = |title: &mut Title, id: u8| {
        let size = (427.0, 240.0);
        let buttons = title.buttons(size.0, size.1);
        let b = buttons.iter().find(|b| b.id == id && b.enabled).unwrap();
        title.click(b.x + 1.0, b.y + 1.0, size).0
    };
    let play = |title: &mut Title, name: &str| {
        title.enter_singleplayer();
        let Mode::Select { worlds, selected } = &mut title.mode else {
            unreachable!()
        };
        *selected = worlds.iter().position(|w| w.folder == name);
        assert!(selected.is_some());
        press(title, 10)
    };
    save("a", now - 1);
    save("b", now);
    assert!(
        matches!(play(&mut title, "a"), Action::Play { .. }),
        "vanilla does not ask"
    );
    with_lists(|state| {
        assert!(matches!(play(&mut title, "b"), Action::Play { folder } if folder == "b"));
        assert!(matches!(play(&mut title, "a"), Action::None));
        assert_eq!(title.mode.id(), "world_backup_confirm");
        assert!(matches!(press(&mut title, 41), Action::Play { folder } if folder == "a"));
        let opened = [r#"b "26.2" false"#, r#"a "26.2" true"#];
        assert_eq!(state.lock().unwrap().opened, opened);
    });
}
