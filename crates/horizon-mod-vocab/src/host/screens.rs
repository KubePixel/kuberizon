//! Host method declarations; access defaults and game forwarders are generated.
#![allow(unused_variables)]
use crate::*;
/// The client host's methods of the `screens` area, implemented by the game and reached through [`crate::ClientHost`].
#[horizon_mod_api_macros::host_area]
pub trait ScreensClientHost {
    /// The world-preset editor currently open over Create World, or none.
    #[access(ClientSetup)]
    fn preset_editor(&self) -> Option<PresetEditor>;
    /// A copy of the open preset editor's working dimension stems.
    #[access(ClientSetup)]
    fn preset_editor_dimensions(&self) -> Option<Compound>;
    /// Replace the open editor's working dimension stems. Requires an overworld,
    /// valid dimension ids and type/generator declarations. Returns false outside
    /// the editor or for malformed data; Done commits, Cancel discards the copy.
    /// Interior screen state permits use from the read-only screen input hooks.
    #[access(ClientSetup)]
    fn set_preset_editor_dimensions(&self, dimensions: Compound) -> bool;
    /// Side: client.
    /// The block of the mod screen that is open (`screen`), as the
    /// server named it when the block opened its menu type; None when no mod
    /// screen is open. 401.
    #[access(ClientSetup)]
    fn screen_pos(&self) -> Option<[i32; 3]>;
    /// Side: client.
    /// The mob whose inventory screen is open (`AbstractMountInventoryScreen.mount`): the horse,
    /// llama, camel or nautilus, ridden or not. None with any other screen, or once the mob is gone.
    #[access(ClientSetup)]
    fn screen_entity(&self) -> Option<EntityRef>;
    /// Side: client.
    /// What the block's mod wrote for the mod screen that is open
    /// (`menu_extra_data` on the server), empty when it wrote nothing;
    /// None when no mod screen is open. Answers in `screen` and `menu_screen` too, which lay
    /// the screen out before it is open. The same for a menu `PlayerRef::open_mod_menu`
    /// opened with its `extra`. A copy, so native and wasm read it alike. @API:menu_extra_data@.
    #[access(ClientSetup)]
    fn screen_extra_data(&self) -> Option<Vec<u8>>;
    /// What started this level load, while `screen` is its selected registered
    /// transition screen. None outside the load or for a different screen.
    #[access(ClientSetup)]
    fn dimension_transition_cause(&self, screen: &str) -> Option<DimensionTransitionCause>;
    /// Side: client.
    /// Where the open screen draws outside its `rect`, and where mods draw
    /// over it: the recipe book's panel, the creative tab rows, the active
    /// effects beside the inventory, then whatever `screen_exclusion_areas`
    /// adds. Each is `[x, y, width, height]` in GUI pixels; an empty or
    /// non-finite one is dropped. A mod that lays out its own panels
    /// (a recipe viewer) keeps them clear of these. Client-side; empty with
    /// no screen up.
    #[access(ClientSetup)]
    fn screen_exclusion(&self) -> Vec<[f32; 4]>;
    /// Side: client.
    /// The id of the item in the slot under the pointer on the open container screen
    /// (`AbstractContainerScreen.getHoveredSlot().getItem()`), None over no slot or an empty one.
    #[access(ClientSetup)]
    fn screen_hovered_item(&self) -> Option<ItemKey>;
    /// Side: client.
    /// Requests vanilla's menu background blur for this frame, with a per-frame guard
    /// so blur is applied at most once per frame. Returns true if blur was newly
    /// requested this frame, or false if it was already applied/requested this frame.
    /// API @API:screen_transparent_background@.
    #[access(ClientSetup)]
    fn apply_screen_blur(&self) -> bool;
    /// Side: client.
    /// The user's configured menu background blur radius (`menuBackgroundBlurriness` in options.txt,
    /// usually 0.0 to 10.0; default 5.0). 0.0 means blur is turned off. API @API:screen_transparent_background@.
    #[access(ClientSetup)]
    fn menu_blur_radius(&self) -> f32;
    /// Side: client.
    /// Shows `image` for the mouse pointer whenever it has the shape `shape`, whichever screen, widget
    /// or mod asks for it, or the system's own cursor again with `None`. It stays until another call
    /// changes it, and one mod's takes the place of another's. For an animation, set the next picture
    /// when it is due: those shown lately cost nothing to show again. A picture with nothing in it
    /// hides the pointer. False, with nothing changed, on a server and for an image whose sizes don't
    /// agree (`CursorImage`). `horizon-ctl status` tells the shape and picture under `cursor`: a
    /// screenshot doesn't have the pointer in it.
    #[access(ClientSetup)]
    fn set_cursor_image(&mut self, shape: PointerShape, image: Option<&CursorImage>) -> bool;
    /// Side: client.
    /// The stack a quick-craft drag is spreading over slots right now, as the open inventory
    /// screen draws it at the cursor (`AbstractContainerScreen.draggingItem` in the drag-split
    /// gesture): the carried item with the count still in hand, after the slots the drag has
    /// covered so far take their share. None when no drag is in progress, or nothing is left in
    /// hand. `menu_carried` is the whole cursor stack and does not change as the drag goes on.
    /// The count follows the screen's last drawn frame.
    #[access(WorldOnly)]
    fn menu_dragging_stack(&self) -> Option<ItemStack>;
    /// Side: client.
    /// Opens a screen of mod `mod_id`'s own over the world: the screen hooks
    /// fire over it as over any other, so the mod draws it in
    /// `screen_render_post` and takes its clicks, scroll, keys and
    /// typing there; the mouse is freed, and Escape closes it. Every mod's own
    /// screen has the `ScreenView.id` `mod`, so a mod's screen hooks
    /// check `native_mod_screen()` is its own before drawing. It doesn't pause
    /// a single-player game (as the inventory doesn't). True when it is open:
    /// false while another screen is (or another mod's), over the title
    /// screen, a book, a sign editor, a dialog or a prompt, while the world
    /// loads, and anywhere but the window's own client (the server thread, a dedicated server). A
    /// gamepad's clicks, wheel and drags reach the mouse hooks as the mouse's do, B and Start ask
    /// the Escape hook first, and the on-screen keyboard types into a focused `widget_text_field`.
    #[access(WorldOnly)]
    fn mod_screen_open(&mut self, mod_id: &str) -> bool;
    /// Side: client.
    /// Makes mod `mod_id`'s own screen, while it is open, pause a single-player game as the pause
    /// menu does (`Screen.isPauseScreen`; `false` is the default, how it opens). It does not pause
    /// a published or split-screen game, as vanilla's pause does not. The setting ends with the
    /// screen. False when that mod's screen is not the open one.
    #[access(WorldOnly)]
    fn mod_screen_set_pauses(&mut self, mod_id: &str, pauses: bool) -> bool;
    /// Side: client.
    /// Closes mod `mod_id`'s own screen, if it is open.
    #[access(WorldOnly)]
    fn mod_screen_close(&mut self, mod_id: &str);
    /// Side: client.
    /// Grabs (`grab`) or frees the pointer over mod `mod_id`'s own screen,
    /// as the world grabs it: hidden and held in the window, its motion read
    /// with `mod_screen_mouse_motion` instead of turning the player (a mod
    /// screen that looks around a map or a model with the mouse). True when the
    /// pointer is grabbed after the call: false when releasing, when `mod_id`'s
    /// screen is not open, or when the window cannot grab it now (it is not
    /// focused); that wish is kept, and the pointer is grabbed when the focus
    /// returns. Any change of screen ends the grab, and Escape or
    /// `mod_screen_close` back to the world grabs it for the world as before.
    #[access(WorldOnly)]
    fn mod_screen_grab_pointer(&mut self, mod_id: &str, grab: bool) -> bool;
    /// Side: client.
    /// The motion the grabbed pointer made over mod `mod_id`'s own screen
    /// since that screen opened, summed: `[x, y]` in the raw device units the
    /// world's mouse look turns by (right and down are positive). It doesn't
    /// change while the pointer is free; a mod reads `cursor` then. A mod
    /// keeps the last value and turns by the difference. None when `mod_id`'s
    /// screen is not open.
    #[access(ClientSetup)]
    fn mod_screen_mouse_motion(&self, mod_id: &str) -> Option<[f64; 2]>;
    /// Side: client.
    /// Closes the open screen as its Escape key does: a container screen
    /// closes as the player's container close (`ServerboundContainerClosePacket`
    /// with the menu's id, then the client menu closed), a pause menu closes
    /// to the game, and another screen runs its own close. The sign editor
    /// sends its sign update (`ServerboundSignUpdatePacket`), as Escape does.
    /// The screen hooks fire as for Escape. The death screen does not close
    /// this way. False when no screen is open (or, outside a world, when it
    /// cannot act).
    #[access(WorldOnly)]
    fn close_screen(&mut self) -> bool;
    /// Side: client.
    /// `Minecraft.setScreen(new PauseScreen(true))`: the pause menu, as Escape opens it over the
    /// game; the open screen closes first, as `close_screen` does. A world nobody else is in
    /// stops. True also when it was open already; false on a server, with no world, or when the
    /// open screen does not close (the death screen).
    #[access(WorldOnly)]
    fn open_pause_screen(&mut self) -> bool;
    /// Side: client.
    /// Forgets the last click on a container screen's slot (`AbstractContainerScreen`'s
    /// `lastClickTime` and `doubleclick`): the next one starts afresh, so it is never the second of
    /// a double click, which would gather the like items.
    #[access(WorldOnly)]
    fn forget_slot_click(&mut self);
    /// Side: client.
    /// `LocalPlayer.respawn`, as the death screen's Respawn button: asks the
    /// server to respawn the local player (`ServerboundClientCommandPacket`
    /// `PERFORM_RESPAWN`) and resets the toggled keys. The death screen, if
    /// open, closes when the server's respawn arrives. Works while a mod's
    /// `screen_opening` holds the death screen back (call it from
    /// `client_tick_post`). False, with nothing sent, when the local player
    /// is alive or there is no world.
    #[access(WorldOnly)]
    fn request_respawn(&mut self) -> bool;
    /// Queues the primary window's normal Quit Game action after the current
    /// hook dispatch. The game follows its usual shutdown path, including
    /// saving and stopping an integrated server when one is open.
    /// Returns true when the request is queued. Returns false for a headless
    /// client, a splitscreen guest, a server, a load phase without client
    /// services, or a quit already queued or in progress.
    ///
    /// Not on wasm: process-wide quit is a native client action.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn request_client_quit(&self) -> bool;
    /// Shows the branded loading overlay over the current screen for `desired_ms` milliseconds
    /// starting with its first frame. Its progress runs from zero to full, then the underlying
    /// screen is shown again, without loading resources or a world. Escape or the controller's
    /// Back/Start button dismisses it early.
    /// Returns false for a zero duration, an existing preview, a real load, scripted run or
    /// shutdown, or without the primary window's client (including headless and server contexts).
    ///
    /// Not on wasm: this previews the native loading-overlay style hook. The unavailable host
    /// default is false.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn preview_loading_overlay(&self, desired_ms: u32) -> bool;
    /// Side: client.
    /// Opens the player's inventory as the inventory key does: locally, with
    /// no packet (the player menu is always open on the server). Riding a
    /// vehicle with its own inventory sends the open-inventory player command
    /// (`ServerboundPlayerCommandPacket`), as the key does. False with a
    /// screen already open, for a spectator, in a portal transition, or with
    /// no world.
    #[access(WorldOnly)]
    fn open_inventory(&mut self) -> bool;
    /// Side: client.
    /// Opens the player's own inventory (the creative screen in creative), on a horse or a chest
    /// boat too, where `open_inventory` and the key open the vehicle's
    /// (`setScreen(new InventoryScreen(player))`). Sends nothing. False when `open_inventory` is.
    #[access(WorldOnly)]
    #[default_on_unavailable]
    fn open_player_inventory(&mut self) -> bool;
    /// Side: client.
    /// The sign the sign editor is on, its block position and side; None when
    /// no sign editor is open or outside a world.
    #[access(ClientSetup)]
    fn sign_editor(&self) -> Option<SignEditView>;
    /// Copies the active book or sign overlay's client-visible contents.
    /// None when no such editor is active or a modal prompt covers it.
    #[access(ClientSetup)]
    fn editor_overlay(&self) -> Option<EditorOverlayView>;
    /// Side: client.
    /// The mod whose own screen is open, if one is (Escape, or another screen
    /// replacing it, closes it).
    #[access(ClientSetup)]
    fn mod_screen(&self) -> Option<&str>;
    /// Side: client.
    /// Name of the active Options page (`"key_binds"`, `"controls"`, `"main"`, etc.)
    /// when `Screen::Options` is open, or `None` when another screen is active. Skin
    /// Customization is `"skin"`; the pages without a name of their own say `"other"`.
    #[access(ClientSetup)]
    fn options_page(&self) -> Option<String>;
    /// Side: client.
    /// Opens the desktop's own dialog to open or save a file, as `TinyFileDialogs`' does, and
    /// returns at once: `file_chosen` answers when the player is done. You give what to write and get
    /// what was read, never a path. False, and nothing opens, while another dialog is open, for a
    /// folder, name or ending that is not a plain one, for more than 16 MiB to save, outside a mod's
    /// hook and anywhere but the window's own client. An `--offscreen` client shows no dialog and answers for
    /// itself. To save: `name`, else `offscreen` with the first ending. To open: `name` if it is there, else the
    /// folder's first file with one of the endings, else canceled.
    #[access(ClientSetup)]
    fn choose_file(&mut self, choice: &FileChoice) -> bool;
    /// Side: client.
    /// Opens a page of Options by the name `options_page` gives it (`"key_binds"`, `"video"`,
    /// `"skin"`, `"main"`...), as `setScreen(new KeyBindsScreen(parent, options))` does, over the
    /// title screen or in a world. Done and Escape on it go back to the screen that was open: a
    /// mod's own, the pause menu, the title or the world. From another Options page it goes back to
    /// that page. `"packs"` is Resource Packs; asked by a mod's screen that opened in place of a pack
    /// screen, it shows that one, whose Done goes back to where the player opened it. No mod is
    /// asked to replace it then. False, and nothing opens, for `"other"` or an unknown name, while a
    /// world loads or a book, sign editor or prompt is up, when a mod refuses it in
    /// `screen_opening`, and anywhere but the window's own client.
    #[access(ClientSetup)]
    fn open_options_page(&mut self, page: &str) -> bool;
    /// Side: client.
    /// Opens the config screen of mod `mod_id`, any mod that has one of its own (`config_screen`),
    /// over the open screen, as `setScreen(factory.create(parent))` does with Mod Menu's or
    /// NeoForge's factory. That mod's `config_screen` hears `open` first; Escape on its screen goes
    /// back to the one that was open, another mod's own included. Over the title screen too. False,
    /// and nothing opens, for a mod without one, one that clears `provides`, where a mod's screen
    /// cannot open (a world loading, a book, sign editor or prompt up), and anywhere but the
    /// window's own client.
    #[access(ClientSetup)]
    fn open_mod_config_screen(&mut self, mod_id: &str) -> bool;
    /// Side: client.
    /// The open menu's title (the block's name, or the one it was given),
    /// as plain text.
    #[access(ClientSetup)]
    fn screen_title(&self) -> Option<String>;
    /// Side: client.
    /// The last window focus state reported by the window system.
    #[access(ClientSetup)]
    fn window_focused(&self) -> bool;
    /// Side: client.
    /// The visible screen's identifier, as used by its render and input hooks.
    #[access(ClientSetup)]
    fn observed_screen_id(&self) -> Option<ScreenId>;
    /// The topmost open screen, including dialogs and prompts, without needing a rendered view.
    /// `None` during normal play or when no screen represented by the screen hooks is open.
    /// A covering screen does not report an underlying screen's menu.
    ///
    /// Available in read-only client hooks, including `Hooks::item_tooltip`. The enchanting
    /// table reports `id == "inventory"` and `menu.as_deref() == Some("minecraft:enchantment")`
    /// on native and wasm alike.
    #[access(ClientSetup)]
    fn current_screen(&self) -> Option<ScreenIdentity>;
    /// Side: client.
    /// Whether a specific key is currently held down.
    /// `key` is the vanilla physical key name (`key.keyboard.left.shift`, for example).
    /// Unknown names are not down. Modifier combinations use `ClientHost::modifiers`.
    /// A key whose press a mod cancelled (`key_mapping_pre`) is down all the same, as
    /// `InputConstants.isKeyDown` reads the window.
    #[access(ClientSetup)]
    fn is_key_down(&self, key: &str) -> bool;
    /// Side: client.
    /// Takes a screenshot as the screenshot key (F2) does (`Screenshot.grab`): the
    /// next frame is read back at the size F2 saves (the game's resolution times the
    /// screenshot quality), the `screenshot` hook runs on it as for F2, so every mod's
    /// screenshot listener sees it, and it is written to the player's `screenshots`
    /// folder under vanilla's file name, with F2's chat line. `Ok` means queued: the
    /// files are written, or the hook cancels them, after the next frame. Unlike F2's,
    /// its files never replace one: each is written to a temporary file and published
    /// only under a name no file has (a name the hook picked that exists keeps the
    /// existing file and reports failure), a failed write leaves no partial file, and
    /// a name the hook picked may create at most one new folder (a deeper one reports
    /// failure). One screenshot runs at a time, and all mods together may write 4 GiB
    /// of screenshots per game session, each counted at its uncompressed size after the
    /// hook (4 bytes a pixel, 6 more for an HDR copy) and at least 1 MiB: about 500 at
    /// 1920 by 1080, and never more than 4096. A capture that would pass the budget is
    /// not written and reports failure. Refused with nothing
    /// queued, by name, as [`ScreenshotError`] lists: one still in progress, the
    /// session's budget used up, no screenshots folder, or no window here. Native and
    /// wasm alike.
    #[access(ClientSetup)]
    fn request_screenshot(&mut self) -> Result<(), ScreenshotError>;
    /// Side: client.
    /// The already selected splash text on the main title screen. None on other
    /// screens, when Hide Splash Texts is enabled, or if no splash was selected.
    /// Still available in the title's render hooks if Pre cancels stock drawing.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn title_splash(&self) -> Option<String>;
    /// Side: client.
    /// The text in the open anvil screen's name box (`AnvilScreen.name.getValue`). None when no
    /// anvil screen is open.
    #[access(ClientSetup)]
    fn anvil_name(&self) -> Option<String>;
    /// Side: client.
    /// Puts `name` in the open anvil screen's name box, as if the player had typed it over what was
    /// there (`EditBox` of 50, characters chat refuses left out): the menu renames its result and
    /// the client sends its rename packet when the name changed (`AnvilScreen.onNameChanged`), then
    /// `anvil_name_changed` is told. The text it holds already changes, sends and tells nothing.
    /// With nothing in its first slot the box only shows the text (`EditBox.setValue`): nothing is
    /// renamed or sent, and the next item put there writes its own name over it. False without an
    /// open anvil screen.
    #[access(WorldOnly)]
    fn set_anvil_name(&mut self, name: &str) -> bool;
    /// Side: client.
    /// Whether the open anvil screen's name box has the keyboard (`AnvilScreen.name.isFocused`), as
    /// it does when the screen opens. None when no anvil screen is open.
    #[access(WorldOnly)]
    fn anvil_name_focused(&self) -> Option<bool>;
    /// Side: client.
    /// Gives the open anvil screen's name box the keyboard or takes it away
    /// (`EditBox.setFocused`), for a text field a mod draws beside it. Without it the box shows no
    /// caret, typed characters do not reach it, and keys do on this screen what they do on any
    /// other container's (`keyPressed`'s `canConsumeInput`): claim the ones your field takes in
    /// `screen_key_pressed`. A click on the box and an item put in the first slot
    /// (`slotChanged`) give it back. False without an open anvil screen.
    #[access(WorldOnly)]
    fn set_anvil_name_focused(&mut self, focused: bool) -> bool;
    /// Side: client.
    /// The inventory slot of the book and quill the open book screen edits or signs: 0 to 8 the
    /// hotbar, 40 the off hand (`ClientHost::local_inventory_slot` reads the stack, without what is
    /// typed since). None with no such screen open.
    #[access(ClientSetup)]
    fn editing_book_slot(&self) -> Option<u32>;
    /// Side: client.
    /// Saves `pages` in the book and quill of inventory slot `slot`, or with a `title` signs it, as
    /// Done and Sign and Close do (`BookEditScreen.saveChanges`): this client's own copy changes
    /// and `ServerboundEditBookPacket` goes to the server, which checks it as any player's. Works
    /// with or without the book's screen open, and leaves an open one as it is. False, with
    /// nothing sent, for a slot that is neither the hotbar (0 to 8) nor the off hand (40), one
    /// holding no book and quill, and for what that packet or the sign screen can't carry: over
    /// 100 pages, a page over 1024 characters, a title that is blank or over 32.
    #[access(WorldOnly)]
    fn send_book_edit(&mut self, slot: u32, pages: &[String], title: Option<&str>) -> bool;
}
