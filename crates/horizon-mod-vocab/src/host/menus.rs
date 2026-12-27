//! Host method declarations; access defaults and game forwarders are generated.
#![allow(unused_variables)]
use crate::*;
/// The server host's methods of the `menus` area, implemented by the game and reached through [`ServerHost`].
#[horizon_mod_api_macros::host_area]
pub trait MenusServerHost {
    /// Side: server.
    /// Opens a chest menu of `rows` rows (1 to 6) titled `title` for the
    /// player, showing `items` (by slot, padded with empty ones), in place of
    /// the menu they had open: its window id, a new one each time
    /// (`ServerPlayer.openMenu`). The old menu closes as a close does, its
    /// cursor stack going back to the player's inventory; `replace` says
    /// whether the client is first sent a close for it
    /// (`MenuProvider.shouldTriggerClientSideContainerClosingOnOpen`).
    /// `MenuReplace::InPlace` changes the title and rows without the client
    /// centring the mouse again. Packets for the old window are ignored. The
    /// items of an open menu change through its slots (`menu`), not by
    /// opening it again.
    #[access(WorldOnly)]
    fn open_menu(
        &mut self,
        uuid: u128,
        rows: u8,
        title: Text,
        items: Vec<Option<ItemStack>>,
        replace: MenuReplace,
    ) -> Result<Option<i32>, StackWriteError>;
    /// Side: server.
    /// The menu `open_menu` opened that the player has open as window
    /// `window` (the window id `open_menu`, `menu_clicked` and `menu_closed`
    /// give). Its slots are written as `ItemPlace::MenuSlot` in a
    /// transaction, and the client is sent each changed slot with the next
    /// tick's container sync (`AbstractContainerMenu.broadcastChanges`), as
    /// for any open menu. None for another window, a menu the game opened, or
    /// a player who isn't here.
    #[access(WorldOnly)]
    fn menu(&self, uuid: u128, window: i32) -> Option<MenuRef>;
    /// Side: server.
    /// Closes the player's native menu (a `menu_closed` follows).
    #[access(WorldOnly)]
    fn close_menu(&mut self, uuid: u128);
    /// Side: server.
    /// Sets data slot `id` of the mod menu type menu the player has open as window `window`
    /// (`ContainerData.set`, sent as `ContainerSetData`): the data slots of a menu
    /// `PlayerRef::open_mod_menu` opened, which has no block entity to hold them. A block's
    /// menu keeps its block entity's `data`. The value is 16-bit on the network, as vanilla's.
    /// The client's `screen_data` reads it. False, and nothing sent, for a player not here, a
    /// window that is not their open blockless mod menu, an `id` past the type's `data_slots`,
    /// or a client that is not Horizon's.
    #[access(WorldOnly)]
    fn menu_set_data(&mut self, uuid: u128, window: i32, id: u16, value: i16) -> bool;
    /// Side: server.
    /// Replaces everything the player's open `open_menu` menu `window` shows with `items` (by
    /// slot, padded with empty ones, extra ones dropped, as `open_menu` takes them) and sends
    /// it at once as one `ClientboundContainerSetContentPacket`
    /// (`AbstractContainerMenu.sendAllDataToRemote`), without reopening the menu: the title,
    /// the cursor and the screen stay. Writing slots through `menu` sends each changed slot with
    /// the next tick's sync instead; this is the whole-contents form, for a page turned or a
    /// list rebuilt. Each refusal sends nothing and changes nothing, and is named by
    /// `MenuItemsRefusal`: `Client`, `NoPlayer` (no placed player of that UUID), `NotOpen`
    /// (`window` is not their open `open_menu` menu) and `Stack` (a stack the game's item
    /// conversion refuses).
    #[access(WorldOnly)]
    fn menu_set_items(
        &mut self,
        uuid: u128,
        window: i32,
        items: Vec<Option<ItemStack>>,
    ) -> Result<(), MenuItemsRefusal>;
}
/// The client host's methods of the `menus` area, implemented by the game and reached through [`crate::ClientHost`].
#[horizon_mod_api_macros::host_area]
pub trait MenusClientHost {
    /// Side: client.
    /// The local player in a logged-in client world.
    #[access(ClientSetup)]
    fn local_player(&self) -> Option<PlayerRef>;
    /// Side: client.
    /// The live menu shown by the current container screen (including the normal player
    /// inventory), or `None` without a supported open container screen. Also while the mod's own
    /// screen shows in its place (`screen_opening` answered `ModScreen`): a lectern's has its book
    /// in slot 0 and its page in data slot 0. On the creative
    /// screen it is the inventory menu: all of it while the inventory tab shows, only its
    /// hotbar on an item tab, whose items on show are not menu slots.
    #[access(WorldOnly)]
    fn screen_menu(&self) -> Option<MenuRef>;
    /// Side: client.
    /// The data slots (`ContainerData`) of the open mod screen's menu as the server sent them,
    /// in slot order and 0 for one not sent yet; the block entity's `data` for a block's menu,
    /// `menu_set_data`'s values for a menu with no block. None when no mod screen is open.
    #[access(ClientSetup)]
    fn screen_data(&self) -> Option<Vec<i32>>;
}
/// The handles' reads of the `menus` area, implemented by the game and reached through [`Backend`].
// hidden: a handle's backend, reached through `Backend`; mods call the handle, never this trait
#[doc(hidden)]
#[horizon_mod_api_macros::host_area]
pub trait MenusBackend {
    /// Side: both.
    /// `AbstractContainerMenu.containerId` (0 for the player's inventory menu): the same number on
    /// the server and on the client the menu is shown to, so a client can name it to its server.
    #[access(WorldOnly)]
    fn menu_container_id(&self, menu: MenuRef) -> Option<i32>;
    /// Side: both.
    /// Registry menu type; the inventory menu has no MenuType in vanilla.
    /// The outer None means an unavailable menu. On the client it is the type the server
    /// opened the screen's menu with (`ClientboundOpenScreenPacket`'s, as `MenuScreens.create`
    /// reads it): `minecraft:crafting` while a crafting table's screen shows
    /// (`minecraft.screen instanceof CraftingScreen`).
    #[access(WorldOnly)]
    fn menu_kind(&self, menu: MenuRef) -> Option<Option<String>>;
    /// Side: client.
    /// Data slot `slot` of the open menu (`ContainerData.get`), as the server last sent it, 0
    /// before that. A furnace's, blast furnace's and smoker's are the fuel's ticks left and its
    /// total, the recipe's ticks done and its total (`getLitProgress` is slot 0 over slot 1, 200
    /// for a total of 0); a brewing stand's the ticks left, the fuel and their two totals; a
    /// beacon's, an enchanting table's, an anvil's and the rest are their vanilla menu's, in the
    /// order it adds them; a mod menu type's its `data_slots`. None for a slot the menu has not,
    /// for a menu that is no longer open, and on a server.
    #[access(WorldOnly)]
    fn menu_data(&self, menu: MenuRef, slot: usize) -> Option<i32>;
    /// Side: both.
    /// The Java class a mod's menu type was ported from (`ported_class` in its declaration), by
    /// which another ported mod may know it (`menu.getClass().getName()`). None for a type that
    /// names none, for the game's own menus and for a menu that is no longer open.
    #[access(WorldOnly)]
    fn menu_ported_class(&self, menu: MenuRef) -> Option<String>;
    /// Side: both.
    /// Number of slots in AbstractContainerMenu.slots.
    #[access(WorldOnly)]
    fn menu_slot_count(&self, menu: MenuRef) -> Option<usize>;
    /// Side: both.
    /// Full stack at a menu index. Outer None means unavailable or out of
    /// range; Some(None) means an empty slot. `slot` is the slot's position in the menu's slot
    /// list, vanilla's `Slot.index`, the number container click packets carry; vanilla has no other
    /// player-visible slot number. `menu_slot_backing` gives the index inside the backing container.
    #[access(WorldOnly)]
    fn menu_slot(&self, menu: MenuRef, slot: usize) -> Option<Option<ItemStack>>;
    /// Side: both.
    /// Carried (cursor) stack; outer None means unavailable.
    #[access(WorldOnly)]
    fn menu_carried(&self, menu: MenuRef) -> Option<Option<ItemStack>>;
    /// Side: server.
    /// The storage menu slot `slot` shows (`Slot.container` and `getContainerSlot`): the
    /// player's inventory by `ENTITY_ITEMS` index (`InventoryMenu`'s armour slots 5..9 go head
    /// to feet), a block entity's or an entity's slot, the ender chest's, the crafting grid's
    /// or a mod's chest menu's.
    #[access(WorldOnly)]
    fn menu_slot_backing(&self, menu: MenuRef, slot: usize) -> Option<MenuSlotBacking>;
    /// Side: both.
    /// Total capacity for `stack` in menu slot `slot` (`Slot.mayPlace` and
    /// `Slot.getMaxStackSize`), including the item's own stack cap. This is not
    /// remaining space. `Some(0)` means insertion is refused, not necessarily
    /// that the slot is a result. `None` means unavailable or out of range; on
    /// the client this is a prediction for the open container screen.
    #[access(WorldOnly)]
    fn menu_slot_holds(&self, menu: MenuRef, slot: usize, stack: &ItemStack) -> Option<u32>;
    /// Side: server.
    /// Whether menu slot `slot` gives up what it holds (`Slot.mayPickup`): bound armour stays
    /// on outside creative.
    #[access(WorldOnly)]
    fn menu_slot_gives(&self, menu: MenuRef, slot: usize) -> Option<bool>;
}
/// The handles' client reads of the `menus` area, implemented by the game and reached through [`ClientBackend`].
// hidden: a handle's backend, reached through `ClientBackend`; mods call the handle, never this trait
#[doc(hidden)]
#[horizon_mod_api_macros::host_area]
pub trait MenusClientBackend {
    /// Side: client.
    /// The open inventory screen's slot boxes in menu slot order
    /// (`AbstractContainerScreen.leftPos`/`topPos` plus each `Slot.x`/`Slot.y`, 16x16). A box
    /// is `[x, y, width, height]` in GUI pixels, with `None` for a hidden slot.
    /// Returns `None` for a stale menu, another screen, or an inventory covered
    /// by the recipe book. On the creative screen the slots its tab does not show have no box.
    /// The boxes follow the actual layout, including GUI
    /// scale and the recipe book's horizontal offset.
    #[access(WorldOnly)]
    fn menu_slot_boxes(&self, menu: MenuRef) -> Option<Vec<Option<[f32; 4]>>>;
    /// Side: client.
    /// Slot roles from the client layout and content menu declaration, in menu order.
    /// The length equals `slot_count`. Unknown roles are `Other`; these describe
    /// neither server backing nor rules for accepting items. Returns `None` outside
    /// a world, without an open menu, for stale/foreign menus or missing content types.
    /// Game types with no known slot count return `None`; workstations without
    /// classified layouts give all `Other` when their count is known. Creative returns the underlying inventory menu, not tab wrappers:
    /// read the screen type to distinguish them. Stable until the menu changes.
    /// Built per call with one Vec allocation and a table lookup; cache for the menu.
    #[access(WorldOnly)]
    fn menu_slot_kinds(&self, menu: MenuRef) -> Option<Vec<MenuSlotKind>>;
    /// Side: client.
    /// The menu index under the current GUI pointer, using the screen's own hit test
    /// (`AbstractContainerScreen.getHoveredSlot`). Hidden slots, creative tabs,
    /// a menu covered by the recipe book, and stale or foreign menus return `None`.
    /// Works whether the slot holds a stack or not.
    #[access(WorldOnly)]
    fn menu_hovered_slot(&self, menu: MenuRef) -> Option<usize>;
    /// Side: client.
    /// The local player's open merchant menu's offers, copied in display order
    /// (`MerchantMenu.getOffers`): the latest `ClientboundMerchantOffersPacket` the server
    /// sent for it (`MerchantMenu.setOffers`), what the merchant screen shows. Includes both
    /// payments, the result with its components, and the synchronized stock and price data;
    /// an offer the server sent out of stock has its uses at its maximum. Use
    /// [`MerchantOffer::cost_a_count`] for the adjusted first payment. Reading does not
    /// select or take a trade or send a packet.
    ///
    /// `Ok(None)` means the menu is stale, foreign, closed, or not a merchant menu.
    /// An open merchant menu without offers returns `Ok(Some(Vec::new()))`.
    /// Returns [`LevelReadError::Unavailable`] when the phase or backend cannot supply the
    /// read, or an offer cannot be converted to an API value.
    #[access(WorldOnly)]
    fn menu_merchant_offers(
        &self,
        menu: MenuRef,
    ) -> Result<Option<Vec<MerchantOffer>>, LevelReadError>;
    /// Side: client.
    /// The button of the quick craft drag `menu`'s open container screen is running
    /// (`AbstractContainerScreen.isQuickCrafting` and `quickCraftingButton`): a press with a
    /// carried stack starts one, its release spreads it. A GLFW index (0 left, 1 right,
    /// 2 middle), as `ContainerMouseInput`'s. `None` with no drag, and for a stale menu or one
    /// whose screen is not open.
    #[access(WorldOnly)]
    fn menu_quick_crafting(&self, menu: MenuRef) -> Option<i32>;
}
/// The handles' client writes of the `menus` area, implemented by the game and reached through [`ClientBackendMut`].
// hidden: a handle's backend, reached through `Backend`; mods call the handle, never this trait
#[doc(hidden)]
#[horizon_mod_api_macros::host_area]
pub trait MenusClientBackendMut {
    /// Side: client.
    /// Submit clicks on the local player's live menu through normal prediction
    /// and `ContainerClick`. Slots use the same menu order as `slot`; `None`
    /// is outside (-999). All clicks are validated before any prediction or send.
    /// A drag expands to one complete quick-craft gesture.
    /// Refuses stale menus, invalid slots/hotbar indices, spectators, non-client hosts
    /// and empty batches without changing items. On the creative screen the clicks go as that
    /// screen's own (`CreativeModeInventoryScreen.slotClicked`): on an item tab only the hotbar
    /// can be clicked, and a quick move there deletes the stack (`ItemPickerMenu.quickMoveStack`).
    /// True means submitted, not accepted by the server: its corrections win.
    #[access(WorldOnly)]
    fn menu_click(&mut self, menu: MenuRef, clicks: &[MenuClick]) -> bool;
    /// Side: client.
    /// Close the local player's open container screen as Escape does
    /// (`AbstractContainerScreen.onClose`, `LocalPlayer.closeContainer`): the
    /// server is told (`ContainerClose`) and the screen goes, a mod's own shown in its place
    /// too. Refuses stale menus, non-client hosts and a menu whose screen is not open, such as
    /// the inventory menu while playing. A server closes a menu with `close_container`.
    #[access(WorldOnly)]
    fn menu_close(&mut self, menu: MenuRef) -> bool;
    /// Side: client.
    /// Press button `button` of the local player's open menu as a click on
    /// one of its buttons does (`MultiPlayerGameMode.handleInventoryButtonClick`,
    /// `ContainerButtonClick`): the server's menu decides what it does
    /// (`clickMenuButton`, and `menu_button` for a mod's menu). For a client
    /// mod's own input on a menu's screen where `screen_click` doesn't come,
    /// such as a key or the wheel; no sound, that is the screen's. Refuses
    /// stale menus, non-client hosts and the inventory menu, which no server
    /// opened. True means sent, not that the menu took it.
    #[access(WorldOnly)]
    fn menu_click_button(&mut self, menu: MenuRef, button: i32) -> bool;
    /// Side: client.
    /// Tell `menu`'s open container screen that a mod took the press: the next mouse release
    /// clicks nothing, and a quick craft drag the press started ends without spreading
    /// (`AbstractContainerScreen.skipNextRelease = true`, `isQuickCrafting = false`), as the
    /// screen's own controls do with a press they handle. For a mouse hook such as
    /// `container_mouse_input_pre`; the screen's next press starts afresh. Refuses (false) stale
    /// menus and a menu whose screen is not open.
    #[access(WorldOnly)]
    fn menu_skip_release(&mut self, menu: MenuRef) -> bool;
}
/// The handles' server writes of the `menus` area, implemented by the game and reached through [`Backend`].
// hidden: a handle's backend, reached through `Backend`; mods call the handle, never this trait
#[doc(hidden)]
#[horizon_mod_api_macros::host_area]
pub trait MenusBackendMut {
    /// Side: server.
    /// Close a player's open menu as `ServerPlayer.closeContainer` does, running the normal
    /// lifecycle once: the container's lid, a vehicle's or a trade's stand-in, the crafting,
    /// station and mount menus, the carried stack back to the inventory,
    /// `player_container_close`, then the client's window closed (`ContainerClose`). Refuses
    /// stale menus, clients, a player whose state is swapped in for a turn, and the player's own
    /// inventory menu, which is never closed. A client closes its own screen with `close`.
    #[access(WorldOnly)]
    fn menu_close_container(&mut self, menu: MenuRef) -> bool;
}
