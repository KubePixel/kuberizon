//! `choose_file`: a mod asks the player for a file through the desktop's own dialog. The path stays
//! here: a mod gives and gets bytes.
use super::Game;
use horizon_threads::file_dialog::{self, FileDialog};
use mod_api::FileChoice;
use std::{io, path::PathBuf, thread::JoinHandle};

/// The most a mod saves or is given.
const LARGEST: u64 = 16 << 20;

type Picked = io::Result<Option<(String, Option<Vec<u8>>)>>;
/// The dialog that is open, and how one is shown (the tests' own stands in for the desktop's).
// no wire: the window's own bookkeeping.
pub(super) struct OpenDialog {
    waiting: Option<(String, u32, JoinHandle<Picked>)>,
    show: fn(&FileDialog) -> io::Result<Option<PathBuf>>,
}
impl Default for OpenDialog {
    fn default() -> Self {
        Self {
            waiting: None,
            show: file_dialog::choose_file,
        }
    }
}

/// What an offscreen client answers, as no person sits at it. To save: the name offered, else
/// `offscreen` with the first ending. To open: the name offered if it is there, else the folder's
/// first file with one of the endings, else canceled.
fn unattended(ask: &FileDialog) -> io::Result<Option<PathBuf>> {
    let offered = ask.folder.join(&ask.name);
    if ask.save && ask.name.is_empty() {
        let ending = ask.endings.first().map_or("", String::as_str);
        let name = std::path::Path::new("offscreen").with_extension(ending);
        return Ok(Some(ask.folder.join(name)));
    }
    if ask.save || offered.is_file() {
        return Ok(Some(offered));
    }
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&ask.folder)? {
        let path = entry?.path();
        let ending = path.extension().unwrap_or_default();
        let fits = ask.endings.is_empty() || ask.endings.iter().any(|e| ending == e.as_str());
        if fits && path.is_file() {
            files.push(path);
        }
    }
    Ok(files.into_iter().min())
}

/// One plain file name, on every system.
fn is_plain(name: &str) -> bool {
    !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && !name.contains(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c))
}

/// Reads `path`, or writes `save` to it: its name and what was read.
fn exchange(
    path: &std::path::Path,
    save: Option<Vec<u8>>,
) -> io::Result<(String, Option<Vec<u8>>)> {
    use std::io::Read as _;
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if let Some(data) = save {
        std::fs::write(path, data)?;
        return Ok((name, None));
    }
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(LARGEST + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > LARGEST {
        return Err(io::Error::other("the file is over 16 MiB"));
    }
    Ok((name, Some(data)))
}

impl Game<'_> {
    /// `ClientHost::choose_file`.
    pub(in crate::game) fn choose_file(&mut self, choice: &FileChoice) -> bool {
        let Some(owner) = mod_api::content::crash::current_native_mod() else {
            return false;
        };
        let folders = choice
            .folder
            .split('/')
            .filter(|_| !choice.folder.is_empty());
        let plain = folders.clone().all(|f| !f.is_empty() && is_plain(f))
            && is_plain(&choice.name)
            && choice
                .endings
                .iter()
                .all(|e| !e.is_empty() && is_plain(e) && !e.contains(';'));
        let saved = choice.save.as_ref().map_or(0, Vec::len) as u64;
        if !self.native_window() || self.file_dialog.waiting.is_some() || !plain || saved > LARGEST
        {
            return false;
        }
        let mut folder = Self::game_dir();
        folder.extend(folders);
        if let Err(error) = std::fs::create_dir_all(&folder) {
            log::warn!(
                "Horizon: no folder {} for a file dialog: {error}",
                folder.display()
            );
            return false;
        }
        #[cfg(target_os = "windows")]
        let window = self
            .window
            .as_ref()
            .and_then(|w| crate::game::hwnd(w))
            .unwrap_or(0);
        #[cfg(not(target_os = "windows"))]
        let window = 0;
        let ask = FileDialog {
            title: choice.title.replace('\0', ""),
            folder,
            name: choice.name.clone(),
            endings: choice.endings.clone(),
            save: choice.save.is_some(),
            owner: window,
        };
        let show = if self.options.offscreen && !self.split_window {
            unattended
        } else {
            self.file_dialog.show
        };
        let save = choice.save.clone();
        let thread = std::thread::Builder::new()
            .name("File dialog".into())
            .spawn(move || match show(&ask)? {
                Some(path) => exchange(&path, save).map(Some),
                None => Ok(None),
            });
        match thread {
            Ok(thread) => self.file_dialog.waiting = Some((owner.into(), choice.request, thread)),
            Err(error) => log::warn!("Horizon: no thread for a file dialog: {error}"),
        }
        self.file_dialog.waiting.is_some()
    }

    /// Between frames: hands the player's answer to the mod that asked.
    pub(in crate::game) fn poll_file_dialog(&mut self) {
        let done = |(_, _, thread): &mut (_, _, JoinHandle<Picked>)| thread.is_finished();
        let Some((owner, request, thread)) = self.file_dialog.waiting.take_if(done) else {
            return;
        };
        let answer = thread
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("the file dialog panicked")));
        match answer {
            Ok(Some((name, data))) => {
                self.native_file_chosen(&owner, request, Some(&name), data.as_deref(), false);
            }
            Ok(None) => self.native_file_chosen(&owner, request, None, None, false),
            Err(error) => {
                log::warn!("Horizon: the file {owner} asked for: {error}");
                self.native_file_chosen(&owner, request, None, None, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::native_entity_refs::tests::with_client_game;
    use mod_api::{ClientHost, FileChosenEvent, Hooks, ModEntry};
    use std::sync::{Arc, Mutex};

    type Answer = (u32, Option<String>, Option<Vec<u8>>, bool);
    type Answers = Arc<Mutex<Vec<Answer>>>;
    struct Books(Answers);
    #[mod_api::__subscriptions]
    impl Hooks for Books {
        fn file_chosen(&self, _: &mut dyn ClientHost, event: &mut FileChosenEvent<'_>) {
            self.0.lock().unwrap().push((
                event.request,
                event.name.map(str::to_owned),
                event.data.map(<[u8]>::to_vec),
                event.failed,
            ));
        }
    }
    /// The player picks the name offered, or cancels when none is.
    fn player(ask: &FileDialog) -> io::Result<Option<PathBuf>> {
        assert!(ask.folder.ends_with("test-books/mine") && ask.folder.is_dir());
        assert_eq!((ask.title.as_str(), ask.endings.len()), ("Pick", 1));
        Ok((!ask.name.is_empty()).then(|| ask.folder.join(&ask.name)))
    }

    #[test]
    #[ignore = "daily"]
    fn a_mod_saves_and_opens_a_file_the_player_picks() {
        let (mine, others) = (Answers::default(), Answers::default());
        let mods = vec![
            ModEntry::new("mine", Box::new(Books(mine.clone()))),
            ModEntry::new("other", Box::new(Books(others.clone()))),
        ];
        let choice = |request, name: &str, save: Option<&[u8]>| FileChoice {
            request,
            title: "Pick".into(),
            folder: "test-books/mine".into(),
            name: name.into(),
            endings: vec!["json".into()],
            save: save.map(<[u8]>::to_vec),
        };
        mod_platform::testing::with_mods(mods.into(), || {
            with_client_game(|game| {
                assert!(!game.choose_file(&choice(0, "a.json", None)), "no mod asks");
                game.file_dialog.show = player;
                let _mine =
                    mod_api::content::crash::enter_native_mod(mod_api::content::crash::ModCall {
                        id: "mine",
                        hook: "client_tick_post",
                        part: None,
                    });
                for name in ["../a.json", "a/b.json", "C:a.json", ".."] {
                    assert!(!game.choose_file(&choice(0, name, None)), "{name}");
                }
                for folder in ["..", "/etc", "a//b", "C:"] {
                    let mut choice = choice(0, "a.json", None);
                    choice.folder = folder.into();
                    assert!(!game.choose_file(&choice), "{folder}");
                }
                let mut ask = |choice: &FileChoice| {
                    assert!(game.choose_file(choice));
                    assert!(!game.choose_file(choice), "one at a time");
                    while game.file_dialog.waiting.is_some() {
                        game.poll_file_dialog();
                        std::thread::yield_now();
                    }
                    mine.lock().unwrap().pop().unwrap()
                };
                let name = |name: &str| Some(name.to_owned());
                let saved = ask(&choice(1, "a.json", Some(b"book")));
                assert_eq!(saved, (1, name("a.json"), None, false));
                let read = ask(&choice(2, "a.json", None));
                assert_eq!(read, (2, name("a.json"), Some(b"book".to_vec()), false));
                assert_eq!(ask(&choice(3, "", None)), (3, None, None, false));
                assert_eq!(ask(&choice(4, "gone.json", None)), (4, None, None, true));
                // Offscreen nobody is asked: the name offered, or the first file that fits.
                game.options.offscreen = true;
                let mut ask = |request, name: &str, save: Option<&[u8]>| {
                    assert!(game.choose_file(&choice(request, name, save)));
                    while game.file_dialog.waiting.is_some() {
                        game.poll_file_dialog();
                        std::thread::yield_now();
                    }
                    let (_, name, data, failed) = mine.lock().unwrap().pop().unwrap();
                    assert!(!failed);
                    (name, data)
                };
                assert_eq!(ask(5, "b.json", Some(b"two")), (name("b.json"), None));
                assert_eq!(ask(6, "notes.txt", Some(b"no")), (name("notes.txt"), None));
                let unnamed = ask(7, "", Some(b"unnamed"));
                assert_eq!(unnamed, (name("offscreen.json"), None));
                let two = (name("b.json"), Some(b"two".to_vec()));
                assert_eq!(ask(8, "b.json", None), two);
                assert_eq!(ask(9, "", None), (name("a.json"), Some(b"book".to_vec())));
                let folder = Game::game_dir().join("test-books/mine");
                std::fs::remove_file(folder.join("a.json")).unwrap();
                assert_eq!(ask(10, "a.json", None), two);
                std::fs::remove_file(folder.join("b.json")).unwrap();
                std::fs::remove_file(folder.join("offscreen.json")).unwrap();
                assert_eq!(ask(11, "", None), (None, None), "canceled");
                assert!(others.lock().unwrap().is_empty());
            });
        });
        let _ = std::fs::remove_dir_all(Game::game_dir().join("test-books"));
    }
}
