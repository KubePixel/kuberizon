//! What a client mod does to the anvil's and the book's screens, and what the server is sent.
use super::{
    Game, Screen,
    client_screen_tests::{logged_in, sent},
};
use crate::game::{
    books::BookScreen,
    native_entity_refs::tests::with_client_game,
    stations::{Kind, Station},
};
use horizon_client::{hud::HudBatch, items::ItemStack};
use horizon_protocol::packets::play::{self, Serverbound as S};
use mod_api::{
    AnvilNameChangedEvent, ClientHost, Hooks, ModEntry, ScreenButton, ScreenButtonPressedEvent,
    ScreenInitPostEvent, Text,
};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Heard(Arc<Mutex<Vec<String>>>);
#[mod_api::__subscriptions]
impl Hooks for Heard {
    fn anvil_name_changed(&self, _: &mut dyn ClientHost, event: &mut AnvilNameChangedEvent<'_>) {
        self.0.lock().unwrap().push(event.name.to_owned());
    }
    fn screen_init_post(&self, _: &dyn ClientHost, event: &mut ScreenInitPostEvent<'_>) {
        let rect = [4.0, 6.0, 20.0, 20.0];
        let button = ScreenButton::with_action(rect, Text::literal("Pick"), 9);
        event.buttons.push(button);
    }
    fn screen_button_pressed(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ScreenButtonPressedEvent<'_>,
    ) {
        assert!(host.set_anvil_name("Picked"));
        let heard = format!("{} {}", event.screen, event.action);
        self.0.lock().unwrap().push(heard);
    }
}
impl Heard {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

fn with_mods(names: &[&'static str], check: impl FnOnce(&mut Game<'_>, &[Heard])) {
    let heard: Vec<_> = names.iter().map(|_| Heard::default()).collect();
    let entry =
        |(name, heard): (&&'static str, &Heard)| ModEntry::new(name, Box::new(heard.clone()));
    let mods: Vec<_> = names.iter().zip(&heard).map(entry).collect();
    mod_platform::testing::with_mods(mods.into(), || {
        with_client_game(|game| check(game, &heard));
    });
}

fn renames(packets: Vec<S>) -> Vec<String> {
    let name = |packet| match packet {
        S::RenameItem(play::RenameItem { name }) => Some(name),
        _ => None,
    };
    packets.into_iter().filter_map(name).collect()
}

/// `AnvilScreen`: `EditBox` of 50, `onNameChanged` sends `ServerboundRenameItemPacket` when the
/// menu took the name, `slotChanged` fills the box from the new item.
#[test]
#[ignore = "daily"]
fn a_mod_names_the_anvils_item_and_hears_the_box_change() {
    with_mods(&["namer"], |game, heard| {
        let mut reader = logged_in(game);
        game.title = None;
        assert_eq!(game.anvil_name(), None);
        assert!(!game.set_anvil_name("Excalibur"), "no anvil open");
        game.screen = Screen::Inventory;
        game.station = Some(Station::new_kind(Kind::Anvil, [0, 64, 0]));
        assert!(
            game.set_anvil_name("Ghost"),
            "EditBox.setValue, nothing to rename"
        );
        assert_eq!(game.anvil_name().as_deref(), Some("Ghost"));
        assert_eq!(heard[0].take(), ["Ghost"]);
        assert_eq!(renames(sent(&mut reader)), [""; 0]);
        let input = &mut game.station.as_mut().unwrap().inputs[0];
        *input = Some(ItemStack::new("minecraft:iron_sword", 1));
        game.station_after_input();
        assert_eq!(heard[0].take(), ["Iron Sword"], "slotChanged");
        sent(&mut reader);

        assert!(game.set_anvil_name("Excalibur"));
        assert_eq!(game.anvil_name().as_deref(), Some("Excalibur"));
        let result = game.station.as_ref().unwrap().result.as_ref().unwrap();
        assert_eq!(result.custom_name().as_deref(), Some("Excalibur"));
        assert!(game.set_anvil_name("Excalibur"), "again: nothing new");
        assert_eq!(heard[0].take(), ["Excalibur"]);
        assert_eq!(renames(sent(&mut reader)), ["Excalibur"]);

        // The box's own limit and filter: 50 characters, no section signs.
        assert!(game.set_anvil_name(&format!("\u{a7}{}", "x".repeat(60))));
        assert_eq!(heard[0].take(), ["x".repeat(50)]);
        assert_eq!(renames(sent(&mut reader)), ["x".repeat(50)]);
        // The item's own name is no name: vanilla sends it empty.
        assert!(game.set_anvil_name("Iron Sword"));
        assert_eq!(renames(sent(&mut reader)), [""]);
        // Typed: the same notice.
        heard[0].take();
        game.station_text(Some("!"), false);
        assert_eq!(heard[0].take(), ["Iron Sword!"]);
        assert_eq!(renames(sent(&mut reader)), ["Iron Sword!"]);
    });
}

/// `EditBox.setFocused` on `AnvilScreen.name`: without the keyboard the box takes no text and shows
/// no caret, until a click on it or `slotChanged`, which calls `setFocused(name)`.
#[test]
#[ignore = "daily"]
fn a_mods_text_field_takes_the_keyboard_from_the_anvils_name_box() {
    with_mods(&[], |game, _| {
        let mut reader = logged_in(game);
        game.title = None;
        assert_eq!(game.anvil_name_focused(), None);
        assert!(!game.set_anvil_name_focused(false), "no anvil open");
        game.screen = Screen::Inventory;
        game.station = Some(Station::new_kind(Kind::Anvil, [0, 64, 0]));
        assert_eq!(game.anvil_name_focused(), Some(true), "setInitialFocus");
        assert!(!game.station_typing(), "read-only without an item");
        let put = |game: &mut Game<'_>, item: &str| {
            game.station.as_mut().unwrap().inputs[0] = Some(ItemStack::new(item, 1));
            game.station_after_input();
        };
        put(game, "minecraft:iron_sword");
        assert!(game.station_typing());
        sent(&mut reader);

        assert!(game.set_anvil_name_focused(false));
        assert_eq!(game.anvil_name_focused(), Some(false));
        assert!(!game.station_typing(), "keys are the screen's again");
        let mut batch = HudBatch::scratch([640, 480]);
        game.draw_anvil_name(&mut batch, 0.0, 0.0);
        let edit = &game.station.as_ref().unwrap().rename;
        assert!(!edit.focused && !edit.cursor_visible(), "drawing leaves it");
        // A mod still writes to it, as `setValue` does.
        assert!(game.set_anvil_name("Excalibur"));
        assert_eq!(renames(sent(&mut reader)), ["Excalibur"]);

        // EditBox.onClick: the box is 103 by 12 at (62, 24) of the menu.
        game.cursor = (61.0, 24.0);
        assert!(!game.anvil_name_click(0.0, 0.0));
        assert_eq!(game.anvil_name_focused(), Some(false));
        game.cursor = (62.0, 24.0);
        assert!(game.anvil_name_click(0.0, 0.0));
        assert_eq!(game.anvil_name_focused(), Some(true));

        assert!(game.set_anvil_name_focused(false));
        put(game, "minecraft:diamond_sword");
        assert_eq!(game.anvil_name_focused(), Some(true), "slotChanged");
    });
}

/// `Button.OnPress` on a container screen: the mod that added the button, and no other, hears its
/// action, and the screen stays.
#[test]
#[ignore = "daily"]
fn a_mods_button_on_the_anvil_screen_tells_it_of_a_press() {
    with_mods(&["first", "second"], |game, heard| {
        let _reader = logged_in(game);
        game.title = None;
        game.screen = Screen::Inventory;
        let mut station = Station::new_kind(Kind::Anvil, [0, 64, 0]);
        station.inputs[0] = Some(ItemStack::new("minecraft:iron_sword", 1));
        game.station = Some(station);
        game.station_after_input();
        let batch = HudBatch::scratch([640, 480]);
        let view = game.screen_view(&batch, Screen::Inventory);
        let id = view.id;
        game.screen_init_posted(&view);
        heard.iter().for_each(|heard| drop(heard.take()));
        game.cursor = (3.0, 6.0);
        assert!(!game.press_mod_button_on(id), "beside it");
        game.cursor = (4.0, 6.0);
        assert!(game.press_mod_button_on(id));
        let pressed = format!("{id} 9");
        // `first` hears its press after the name it set in it; `second` only the name.
        assert_eq!(heard[0].take(), ["Picked", &pressed]);
        assert_eq!(heard[1].take(), ["Picked"]);
        assert_eq!(game.screen, Screen::Inventory);
        assert_eq!(game.anvil_name().as_deref(), Some("Picked"));
    });
}

/// `BookEditScreen.saveChanges`: `ServerboundEditBookPacket(slot, pages, title)` and the client's
/// own copy, for a book the player holds and only what the packet's codecs carry.
#[test]
#[ignore = "daily"]
fn a_mod_sends_a_book_edit_as_the_book_screen_does() {
    with_mods(&["scribe"], |game, _| {
        let mut reader = logged_in(game);
        game.title = None;
        game.screen = Screen::Playing;
        let quill = || Some(ItemStack::new("minecraft:writable_book", 1));
        game.selected = 3;
        game.inventory[3] = quill();
        game.inventory[4] = Some(ItemStack::new("minecraft:stick", 1));
        game.inventory[12] = quill();
        game.offhand = quill();
        assert_eq!(game.editing_book_slot(), None);
        assert!(game.remote_use_book(&quill().unwrap()));
        assert_eq!(game.editing_book_slot(), Some(3));
        sent(&mut reader);

        let edits = |reader: &mut _| {
            let edit = |packet| match packet {
                S::EditBook(play::EditBook { slot, pages, title }) => Some((slot, pages, title)),
                _ => None,
            };
            sent(reader)
                .into_iter()
                .filter_map(edit)
                .collect::<Vec<_>>()
        };
        let pages = ["one".to_owned(), String::new(), "three".to_owned()];
        assert!(game.send_book_edit(3, &pages, None));
        assert_eq!(edits(&mut reader), [(3, pages.to_vec(), None)]);
        let kept = game.inventory[3].as_ref().unwrap();
        assert_eq!(kept.data().unwrap().writable_pages, pages);
        assert!(matches!(game.book, Some(BookScreen::Edit { slot: 3, .. })));

        // What vanilla's screen or packet never carries sends nothing.
        let page = |n: usize| vec!["a".repeat(n)];
        assert!(!game.send_book_edit(4, &pages, None), "a stick");
        assert!(
            !game.send_book_edit(12, &pages, None),
            "not in a hand's reach"
        );
        assert!(!game.send_book_edit(9, &pages, None));
        assert!(!game.send_book_edit(3, &page(1025), None));
        assert!(!game.send_book_edit(3, &vec![String::new(); 101], None));
        assert!(!game.send_book_edit(3, &pages, Some(" ")));
        assert!(!game.send_book_edit(3, &pages, Some(&"t".repeat(33))));
        assert_eq!(edits(&mut reader), []);

        assert!(game.send_book_edit(40, &page(1024), Some("Title")));
        let signed = (40, page(1024), Some("Title".to_owned()));
        assert_eq!(edits(&mut reader), [signed]);
        let written = game.offhand.as_ref().unwrap();
        assert_eq!(&*written.item, "minecraft:written_book");
        assert_eq!(
            written.data().unwrap().written.as_ref().unwrap().title,
            "Title"
        );
    });
}
