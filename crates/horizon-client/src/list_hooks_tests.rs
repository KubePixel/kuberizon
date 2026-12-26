//! The title's list hooks on real lists of worlds and servers.
use crate::title::{Mode, Title};
use horizon_core::nbt::Tag;
use mod_api::{Hooks, ModEntry, WorldListOrderEvent};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Favorites {
    worlds: Vec<&'static str>,
    asked: Vec<Vec<String>>,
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
