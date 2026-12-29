# Screens, the inventory key and the sign editor

A client mod can close the screen a player has open, open the player's inventory, and read which sign
the sign editor is on. The two writes take the same paths as the keys the player uses, so the server
sees only the packets of a normal client.

```rust
// Escape: close whatever is open.
if host.close_screen() {
    // a screen was open and is now closed
}

// The inventory key, key.inventory.
if host.open_inventory() {
    // the inventory screen is up (or the ridden vehicle's screen was asked for)
}

// Which sign the editor is on, if any.
if let Some(sign) = host.sign_editor() {
    let _ = (sign.pos, sign.front);
}
```

`ClientHost::close_screen()` follows the screen's own Escape close. A container screen closes as the
player's container close: the client sends `ServerboundContainerClosePacket` with the menu's id and then
closes its copy of the menu. It never drops a container menu locally alone, which would leave the
server's menu open. A pause menu closes to the game, another screen runs its own close, and the sign
editor sends `ServerboundSignUpdatePacket` with the lines being edited, as Escape does. The death
screen does not close this way. The screen hooks' closing notices fire as they do for Escape. It returns
`false` when no screen is open.

`ClientHost::open_pause_screen()` opens the pause menu as Escape does over the game, closing the open screen first.
`ClientHost::forget_slot_click()` makes the next click on a container's slot a first one, never the second of a double
click.
`Hooks::leave_bed_button` with `visible = false` takes the Leave Bed button off a sleeper's chat.

`ClientHost::open_inventory()` does what `key.inventory` does: it opens the player's inventory screen
locally and sends nothing, because the player's menu is always open on the server. Riding a vehicle
with its own inventory (a tamed mount or a chest boat), it sends the open-inventory player command
(`ServerboundPlayerCommandPacket`) at the player's next tick instead, as the key's press is. It returns
`false` with a screen already open, for a spectator, in a portal transition, or with no world.

`ClientHost::open_player_inventory()` opens the player's own inventory whatever they ride, for a mod
that gives a rider both screens.

`ClientHost::sign_editor()` returns `Some(SignEditView { pos, front })` while the sign editor is open:
the sign's block position and whether its front side is being edited. It returns `None` with no sign
editor open, or outside a world. A close of the sign editor always sends the sign update, however it
closes; there is no close that skips it, because the vanilla client never omits that packet.

## Holding back the death screen and respawning

A mod that plays its own death sequence first keeps the death screen shut by answering
`ScreenOpening::Cancel` in `screen_opening` when `event.new.id == "dead"`. The player stays dead with no
screen open and the pointer still grabbed: it neither moves nor rides, and the game asks for the death
screen again every client tick (vanilla's `Gui.tick`), so it opens, with its cause line, the first tick the
mod stops cancelling. `ClientHost::request_respawn()` does what the screen's Respawn button does
(`LocalPlayer.respawn`: the `PERFORM_RESPAWN` client command), held screen or not; it returns `false`, with
nothing sent, while the local player is alive.

## Your own pack screen

Resource Packs and Create World's Data Packs ask `screen_opening` when the player opens them, with `event.new.id`
`resource_packs` or `data_packs`. Answer `ScreenOpening::ModScreen` and your own screen shows in its place, over the
title too. For either one, `host.pack_screen_packs()` lists the packs, `host.pack_screen_selection()` is what is
selected (lowest first), `host.set_pack_screen_selection(&ids)` changes it and `host.pack_screen_bytes(id, "pack.png")`
reads a pack's file. When your screen closes the pack screen closes with it, so the selection is applied as its Done
does. `host.apply_pack_screen_selection()` applies Resource Packs' selection with your screen still up, for an Apply
button. `host.open_options_page("packs")` from your screen shows the game's own instead.

## A button on a vanilla screen

`screen_init_post` (NeoForge's `ScreenEvent.Init.Post.addListener`) adds buttons to the game's screens: push
`ScreenButton::new([x, y, w, h], label)` to `event.buttons` (on Options, check `host.options_page()` for the
page). They draw as the game's buttons while that screen and page stay open; a press opens your own screen over
it (`ClientHost::mod_screen` names you), over the title too, and Escape comes back to the screen it was on.
A new Options page (Controls > Key Binds) asks `screen_init_post` again, as vanilla builds `KeyBindsScreen` anew.

For a button that acts on the screen it is on, push `ScreenButton::with_action(rect, label, action)`:
`screen_button_pressed` tells your mod, and only it, which `action` was pressed, and the screen stays. To put a column
of them left of a container's window, ask for its width in `screen_room` (`event.left`); the window moves right by half.

## The anvil's name and the player's books

`host.anvil_name()` reads the open anvil screen's name box and `host.set_anvil_name("Excalibur")` types over it, with
the box's own limit and the rename packet; `anvil_name_changed` tells of every change of it.
A text field of your own beside it takes the keyboard with `host.set_anvil_name_focused(false)` and gives it back with
`true`; a click on the name box or a new item in the first slot also gives it back, so ask `host.anvil_name_focused()`
each frame before you draw your own caret.
`host.editing_book_slot()` is the inventory slot of the book and quill being edited, and
`host.send_book_edit(slot, &pages, title)` saves or signs a book in the hotbar or off hand as Done and Sign and Close
do.

## The creative tabs' stacks and an item's tooltip

`host.creative_search_items()` lists the creative search tab in its order, with the creative screen shut too, and
`ItemResource::of(&stack).tooltip(host, false, false)` gives the lines a stack's tooltip shows. `creative_search_refreshed`
takes extra stacks for the search results; `event.tab` is the tab searched, a mod's own search tab too. Tabs are built
once: after your settings change what a tab holds, call `host.rebuild_creative_tabs()`.

A server has them too: `ServerHost::creative_tabs(operator)` gives each item tab's id, title, icon and stacks, for a
chest menu that hands them out. It leaves out what `build_creative_mode_tab_contents` adds, which only clients ask for.

## A config screen in the Mods list

A config screen for Options > Mods (NeoForge's `IConfigScreenFactory`) is `config_screen`: only your mod is asked,
with `open == false` while the list is built (set `provides` and your Config button is on) and with
`open == true` when it is pressed (set your state; your own screen then opens over the list, and Escape comes
back to it).

## Redrawing the game's text fields

`text_field_draw` tells a mod of each text field the open screen drew (`EditBox.renderWidget`), once a frame per
field, with the field's state (`event.field`), its shown character edges (`event.layout`) and an `id` that stays
the same while the screen draws the same fields. Draw the field with `event.draw` (`gui_paint` with
`GuiDraw::Push` scales or moves one string) and return `Flow::Cancel` to take the stock drawing out. What it
draws lands over the whole screen, its tooltips too. The chat input, the command block's command box and the
anvil's name box are told as well; `field.spans` carries the formatter's colours (a typed command's argument
colours), so a cancelled box can redraw them.

## Grabbing the pointer on a mod's own screen

A mod's own screen (`mod_screen_open`) frees the pointer, as every screen does. A screen that turns a
view with the mouse (a world map that tilts, a model viewer) grabs it back for as long as it wants
mouse look, and reads the motion itself:

```rust
// client_tick_pre or an input hook (a `&mut dyn ClientHost`): hold the pointer while dragging.
host.mod_screen_grab_pointer(ID, dragging);

// Any hook, the screen's render included: the motion since the screen opened, summed.
if let Some([x, y]) = host.mod_screen_mouse_motion(ID) {
    let [dx, dy] = [x - self.last[0], y - self.last[1]];
    self.last = [x, y];
    self.turn(dx, dy);
}
```

`ClientHost::mod_screen_grab_pointer(mod_id, grab)` grabs or frees the window's pointer the way the world
grabs it: hidden, held in the window, its motion no longer moving the cursor. The player doesn't turn: the
motion goes to `ClientHost::mod_screen_mouse_motion(mod_id)`, in the raw device units the world's mouse look
turns by (right and down positive), summed from the screen's opening; it stays still while the pointer is free,
when a mod reads `cursor()` instead. The call returns `true` when the pointer is grabbed afterwards. It returns
`false` for a release, for a mod whose screen is not open, and for a window that cannot grab now (it is not
focused): the grab is then asked for again when the window gets the focus back. Any change of screen ends the
grab; Escape or `mod_screen_close` back to the world grabs the pointer for the world as before, and a screen
that replaces the mod's gets a free pointer.

## Book and sign overlay hooks

The active editor has a stable `event.screen.id` in the screen render and input hooks:

| ID | `host.editor_overlay()` snapshot |
|---|---|
| `book_view` | `BookView`: zero-based `page`, displayed `page_count` (at least one), current page `text` as a component or `None`, optional `lectern` position, and `can_take` for its Take Book button. |
| `book_edit` | `BookEdit`: zero-based `page`, `page_count`, current page `text`, and `selection`. |
| `book_sign` | `BookSign`: proposed `title`, displayed `author`, and `selection` in the title box. |
| `sign_edit` | `Sign`: block `pos`, `front` side flag, `hanging: false`, the four displayed `lines`, zero-based focused `line`, and its `selection`. |
| `hanging_sign_edit` | The same `Sign` fields, with `hanging: true` (including wall-mounted hanging signs). |

Each `selection` is `[caret, anchor]` in Unicode scalar characters. These are owned, read-only
snapshots, available to native and Wasm mods. Request one only when you need the text; the hook
itself only carries the usual `ScreenView` (no menu, title or slots for these editors).
`screen.rect` gives `[x, y, width, height]` in GUI pixels around the stock editor and footer buttons,
not its full-screen shade. A covered editor does not receive hooks while a modal prompt or loading
screen owns the UI. The opening, initialization and closing notices still use their original IDs
(including `lectern` and `sign_editor`).

`screen_render_pre` runs before the editor's stock drawing. Cancel it to skip the editor (including
its shade, widgets and tooltips) without skipping the world, HUD, toasts or unrelated IME drawing.
Background runs after the stock background, Foreground after the editor's contents, and Post after
its tooltips. Only Post still runs when Pre cancels. Use the event's `draw` context to paint a
replacement there.

Mouse press, release, drag, wheel, named keys, typed characters and IME preedit reach the active
editor's cancellable pre hooks. Controller actions routed to the editor also reach the corresponding
pre hook; controls that only navigate the on-screen keyboard do not target the editor. Cancelling a
key does not cancel the separate typed-character event. In `screen_char_typed_pre` the editor's
`field` is `None`; use the snapshot to read it instead. Render cancellation alone does not change
input. Unconsumed input takes the stock editing, page navigation, close or save path and retains all
existing text checks and server validation.

## Reading and interacting with a container

`MenuRef::data(host, slot)` reads a menu's data slots on the client as the server last sent them (a furnace: burn time left,
burn time, cooking time, cooking total), and `MenuRef::ported_class` the Java class a ported mod's menu declared.
`screen_slot_changed(menu, slot, old, new)` tells of each content packet or predicted click that changes a slot
(`ContainerListener.slotChanged`), so two changes in one tick are both heard.

`host.screen_menu()` returns the live menu only when its container screen is open, including the
normal player inventory and the creative screen (the inventory menu again: all of it on the inventory
tab, only the hotbar on an item tab, where the items on show are no menu slots: they give no hover, and
a click on a slot the tab does not show is refused). In `container_mouse_input_pre`, `event.menu` is that
same handle. Button presses and releases, held-button movement and wheel scroll arrive after the
existing read-only screen Pre hook and before the screen acts. This hook has a mutable `ClientHost`.
Returning `Flow::Cancel` replaces the screen's handling of that input, including its usual Post
hook. If you take over a press and its drag, handle the matching release too; don't swallow the
release of a drag the screen itself started. `menu.quick_crafting(host)` is the button of the drag the
screen is running (`isQuickCrafting`, `quickCraftingButton`), and `menu.skip_release(host)` ends it and
makes the screen ignore its next release (`skipNextRelease`), as for a press a mod handled itself.

Use menu-order indices throughout. `menu.slot_count(host)` is the count, `menu.slot(host, index)`
and `menu.carried(host)` read live stacks (`Some(None)` is empty, outer `None` means unavailable),
and `menu.hovered_slot(host)` gives the screen's actual click target, even when empty. It follows
the game's hit margin, layout offsets and hidden slots; a narrow recipe book covering the menu
returns no hover. `menu.slot_kinds(host)` identifies known result slots, such as inventory
crafting slot 0. `menu.slot_holds(host, index, &candidate)` instead gives the maximum count the
slot can hold for that stack, including its components and the slot's own restrictions.
`Some(0)` means it won't accept that stack (e.g. stone into head armour, or into a result slot);
it does not identify the slot's role. This is not remaining space or a server promise.

```rust
use mod_api::{
    ClientHost, ContainerMouseInput, ContainerMouseInputPreEvent, Flow, Hooks, MenuClick,
    ScreenRenderPostEvent,
};

#[derive(Default)]
struct ContainerHelper;

#[mod_api::horizon_mod]
impl Hooks for ContainerHelper {
    fn container_mouse_input_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ContainerMouseInputPreEvent,
    ) -> Flow {
        // Example gesture: Alt + wheel up shift-clicks the hovered slot.
        if event.modifiers & 4 == 0
            || !matches!(event.input, ContainerMouseInput::Scroll([_, y]) if y > 0.0)
        {
            return Flow::Continue;
        }
        let menu = event.menu;
        let Some(slot) = menu.hovered_slot(host) else {
            return Flow::Continue;
        };
        if menu.click(host, &[MenuClick::QuickMove { slot }]) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        let Some(menu) = host.screen_menu() else { return };
        let Some(index) = menu.hovered_slot(host) else { return };
        let Some(boxes) = menu.slot_boxes(host) else { return };
        if let Some(&Some(rect)) = boxes.get(index) {
            event.draw.fill(rect, 0x66ff_a000);
        }
    }
}
```

For a move plan, submit `Pickup` with `MouseButton::Left` or `Right`, `QuickMove` for
Shift-click, or `PickupAll` to collect matching stacks onto a stack already carried (the
ordinary double-click action). `Drag` submits a complete quick-craft gesture. These are the
ordinary predicted menu operations and server packets, not synthetic mouse input. A successful
submission is not acknowledgement. Reread `slot` and `carried` immediately to see prediction and
again on the next input or tick to see server corrections, rather than assuming the plan's state
is still current. Reacquire the handle and discard a pending plan if the screen closes, its handle
changes, or a read becomes unavailable. A stale handle cannot act on a replacement menu, even
when the server reuses the same window id.

`screen_render_post` already composites above the game's screen. Use the slot boxes in GUI
pixels to draw markers for locked slots as well as the highlight above. A hidden slot has no
box; while a narrow recipe book covers the menu there are no boxes to draw.

To animate the game's own items instead (a pickup that pops), `container_item_draw` asks before each slot
item and the carried stack draw, with the item's top-left corner (`at`, a slot box's corner) and whether it is the
carried stack. Write `scale` to grow or shrink the item, its count and its damage bar about the item's centre,
`rotation` (radians, clockwise) to turn them about it, and `offset` to move them.

`host.item_pixels(stack, size)` reads an item's slot picture back as `size` by `size` RGBA pixels, for a mod that takes
its colours. It is drawn on the CPU: ask once for each item.

## Another texture for a stock screen

`screen_texture(texture, replacement)` is asked each time a stock screen draws a texture of its own: a container's panel,
the creative tabs', a book's page, the recipe book's. Name another one, a file of yours or a dynamic texture, and it draws
in its place, laid out as the stock one at any size:

```rust
fn screen_texture(&self, host: &dyn ClientHost, event: &mut ScreenTextureEvent<'_>) {
    if event.texture == "gui/container/generic_54" && self.is_ender_chest(host) {
        *event.replacement = Some("mymod:gui/ender_chest".into());
    }
}
```

The sprites on a panel (`gui/sprites/...`) are not asked.

## Moving the open screen

`screen_offset(screen, offset)` is asked once a frame while a screen draws. The offset (GUI pixels) moves the whole
screen: panel, slots, items, widgets, tooltips and what mods draw on it. Its full-window background stays, and the mouse
goes along, so clicks hit what is drawn. Here the inventory slides in from 24 pixels above:

```rust
fn screen_offset(&self, _: &dyn ClientHost, event: &mut ScreenOffsetEvent<'_>) {
    if event.screen == "inventory" {
        event.offset[1] -= 24.0 * (1.0 - self.progress());
    }
}
```

To scale or fade it instead, write `screen_transform(screen, rect, pose, alpha, background_alpha)`: a 2x3 matrix about the
centre of `rect` (the panel) and two opacities, the screen's and its background's. The mouse does not go along.

```rust
fn screen_transform(&self, _: &dyn ClientHost, event: &mut ScreenTransformEvent<'_>) {
    let t = self.progress();
    *event.pose = [t, 0.0, 0.0, 0.0, t, 0.0];
    (event.alpha, event.background_alpha) = (t, t);
}
```

`widget_draw(kind, widget, label, rect, selected, pose, alpha)` does the same for one piece at a time: buttons, sliders,
text boxes, titles, tabs, lists and their rows, the recipe book's recipes, and the title's logo and splash. `widget` is
the same number every frame, so rows can come in one after another. It fires without a host, from the drawing itself.

```rust
fn widget_draw(&self, event: &mut WidgetDrawEvent<'_>) {
    if event.kind == WidgetKind::Row {
        let t = self.row_progress(event.widget);
        event.pose[5] = 15.0 * (1.0 - t);
        event.alpha = t;
    }
}
```

## The mouse pointer's picture and shape

`host.set_cursor_image(shape, Some(&image))` shows `image` (RGBA, its size and its hotspot) whenever the pointer has that
`PointerShape`, until `None` takes it away. `pointer_shape(shape)` is asked each frame which shape it has: write another,
`PointerShape::Custom(n)` for one of your own. For an animation, give the shape its next picture.

## Replacing the title splash

Native and Wasm mods can call `host.title_splash()` from the title's screen render hooks
(`event.screen.id == "title"`). It returns the exact text the client already picked, including
special-date and player-name splashes. It does not pick a new line each frame. If you cancel
`screen_render_pre` to replace the stock title drawing, you can still read the same text in
`screen_render_post`.
The loading frontend does not run screen render hooks until it hands the title to the game.

The result is `None` while another screen is active, when the player enables Hide Splash Texts, or
when no splash was selected.

## GUI-only in-world frames

A full-screen map can return `Flow::Cancel` from `render_frame` while `host.mod_screen()` is its
own screen. Paint the map in `screen_render_post` and use the regular screen input hooks. The
game presents the GUI over black in its usual SDR or HDR output, without preparing or drawing the
world. Full-frame screenshots and video export include the GUI; world icons and scene captures
wait for a world draw. Normal world rendering resumes on the next frame that does not request
GUI-only presentation, with fresh temporal history.

## Decorating Multiplayer rows

Implement the client hook `server_list_row_decorations` to draw on the saved servers in the title's
Multiplayer list. The event gives you the saved `name` and `address`, the full scrolled `rect`, and its
`visible_rect`. Both rectangles use `[x, y, width, height]` in GUI pixels. Position your decoration
relative to `rect`: the game clips the drawing to `visible_rect`, including at the scroll edges.
Hidden and offscreen entries, LAN games, the LAN scanner, and pages such as Add or Edit Server do not
fire the hook.
Native and WebAssembly client mods use the same hook and `DrawContext` methods.

`mouse` gives the pointer in GUI pixels only when it's over the visible part of the row. Append
`Text` lines to `tooltip` then; the screen places them after drawing its contents, outside the row
clip, and keeps its own ping or player tooltip lines first. You can test the pointer against your
sprite's rectangle if you want the tooltip only on the sprite. Keep saved addresses private; do not
log them or send them off the client.

```rust,ignore
fn server_list_row_decorations(
    &self,
    _: &dyn ClientHost,
    event: &mut ServerListRowDecorationsEvent<'_>,
) {
    let [x, y, w, _] = event.rect;
    let [sx, sy, sw, sh] = [x + w - 16.0, y + 23.0, 12.0, 8.0];
    let painted = event.draw.sprite(
        "example:gui/sprites/region_flag",
        [0.0, 0.0, 12.0, 8.0],
        [sx, sy, sw, sh],
        None,
    );
    if painted
        && let Some([mx, my]) = event.mouse
        && (sx..sx + sw).contains(&mx)
        && (sy..sy + sh).contains(&my)
    {
        event.tooltip.push(Text::literal("Server region"));
    }
}
```

`server_list_order` sorts the saved servers: it gives their `names` and `addresses` and an `order` of
indexes into them each time the list opens or is refreshed. The list and `servers.dat` are one, as in
vanilla, so another order is saved. `server_list_swap` asks before the player moves a server one row, by
the icon's arrows, Shift and an arrow key, a controller or a drag; `Flow::Cancel` leaves it where it is.
Together they keep some servers on top.

```rust,ignore
fn server_list_order(&self, event: &mut ServerListOrderEvent<'_>) {
    let addresses = event.addresses;
    event.order.sort_by_key(|&i| !self.is_favorite(&addresses[i as usize]));
}

fn server_list_swap(&self, event: &mut ServerListSwapEvent<'_>) -> Flow {
    if self.is_favorite(event.from_address) == self.is_favorite(event.to_address) {
        Flow::Continue
    } else {
        Flow::Cancel
    }
}
```

## Decorating the rows of Select World

`world_list_row_decorations` does the same for the singleplayer list: `level_id` is the world's folder,
which no two worlds share, and `rect`, `visible_rect`, `mouse`, `draw` and `tooltip` work as above. The
drawing is cut to the row. For a decoration beside the row, or one the player can click, keep the frame's
rectangles by `level_id`: draw in `screen_render_post`, and look the pointer up in
`screen_mouse_button_pressed_pre` of the screen `world_select`, where a cancel keeps the row from being
selected.

`world_list_order` gives the folders of the list's worlds, the last played first, each time the list is
filled: when it opens, on the way back from another page, and as the search changes. Sort them as the list
should show them. `host.refresh_title_lists()` fills the open list again, this one or the
servers', after the player marks a favorite.

```rust,ignore
fn world_list_order(&self, event: &mut WorldListOrderEvent<'_>) {
    // A stable sort: the last played stays first among the favorites, and among the rest.
    event.worlds.sort_by_key(|level_id| !self.is_favorite(level_id));
}
```

`new_world_data_packs` gives the ids of the data packs Create New World starts with, the lowest first, each
time the screen opens. Put there the ones a new world should have; the player can still change them.

## Your own title panorama

`host.set_title_panorama(&faces, 1.0)` fades the six PNG files of your own cube in behind the title in a second:
squares of one size up to 2048 pixels, in the order of `panorama_0.png` to `panorama_5.png`. An empty list
brings the game's back.

## Files dropped on your screen

`mod_screen_file_dropped` hands your mod a file the player drags from the desktop onto its own screen:
`event.name` and `event.data`, up to 16 MiB, without the path. Several files come one by one.

## Asking the player for a file

`host.choose_file(&FileChoice { .. })` opens the desktop's own dialog, to save bytes you hand over or to read a
file, and returns at once. `file_chosen` answers with your request number, the file's name and, for reading, what
is in it. You never see a path. In a test's `--offscreen` client nothing opens: it answers with the name you
offered. Without one it saves as `offscreen` with your first ending, and opens the folder's first file that fits.

## Opening a page of Options

`host.open_options_page("key_binds")` opens Key Binds over your screen, the pause menu, the title or the
world, and Done or Escape there comes back. The names are the ones `host.options_page()` reads; false means
that nothing opened.

## Quit Game

A native client mod with its own Quit Game confirmation can call `host.request_client_quit()`
after the player confirms. The call works from a title input hook's shared `ClientHost`.
It returns `true` when queued, then the client starts its normal shutdown after the hook
dispatch returns. This includes saving and stopping an open integrated server.
It returns `false` if a quit is already queued or underway, or when the host cannot quit
the primary window, for example on a headless client or a splitscreen guest.

## Replacing the saving-world screen

Native and wasm client mods can use `Hooks::closing_save_screen_draw` when the
window prepares a drawable saving-world frame, separately from ordinary
screen, HUD and frame hooks. It does not run on a suspended renderer, startup
or resource-reload frames, leaving a remote server, quitting from the title
without a save, or headless saves.

The event reports `ClosingSaveOperation::LeaveWorld` when closing a local world,
`QuitClient` when saving to exit, and `ExplicitSave` for control-socket `save` and
`save-all` only when they take the client-owned pending-save path and show this
screen. An explicit save already underway stays `ExplicitSave` even if a quit
is queued behind it. Integrated-server saves requested directly by those
commands do not show this screen.

`ClosingSaveStage` reports `Generation`, `Chunks`, `Entities`, `Writes`, or
`Server` (the client is waiting for the integrated server to save and stop).
`event.progress` is the default screen's coarse `[0, 1]` phase marker for
`Chunks`, `Entities`, and `Writes`. It is `None` during `Generation` and
`Server`: there is no measured progress for those waits.

Draw the entire replacement with `event.draw` in GUI pixels and return
`Some(())` to suppress the default drawing. Return `None` without drawing to
leave the decision to the next listener or Horizon. The first replacement
wins. This affects only the frame: mods cannot cancel, complete, or reschedule
the save through this hook. The default widget screen ID remains `saving`.

`world_selected` and `server_selected` tell which row is selected, however the player got there, and hold
`can_delete`: write false to grey out Delete for a world or server you protect. They are asked several times a
frame, so keep them short. `server_edited` gives a server's old and new name and address, to carry over what
you keep under them.

`world_opening` fires as a saved world is opened, with the version that saved it: write `backup` to have the
player asked for a backup first. `world_created` fires for a world made in Create New World, with the one
Re-Create started from.

`world_leaving` fires as the player leaves a world or server, before anything of it is gone. Write `hold` while
you still need the world, for a last picture say: the game draws on and asks again, for 5 seconds at most.

## Scrolling the game's lists

Three client hooks let a mod scroll the lists of the stock screens its own way: the Options pages, Select
World, Multiplayer, the pack lists, the game rules, the debug options, the statistics and server dialogs.
`event.area` numbers the list, the same each frame while it is open.

- `scroll_area_scrolled`: the wheel asks to scroll to `target`. Write None to keep the list where it is
  and spend the step yourself.
- `scroll_area_frame`: once a frame before the rows are placed, with `scroll`, its `max` and the `delta`
  since the last frame in ticks of 50 ms. Write `scroll` to move the list. It arrives inside the list and may
  leave past either end: remember how far, and bring it back over the next frames.
- `scroll_area_scroller`: the `y` and `height` the scroller is about to be drawn at.

```rust,ignore
fn scroll_area_scrolled(&self, event: &mut ScrollAreaScrolledEvent<'_>) {
    if let Some(target) = event.target.take() {
        self.speeds.lock().unwrap().insert(event.area, (target - event.scroll) / 2.0);
    }
}

fn scroll_area_frame(&self, event: &mut ScrollAreaFrameEvent) {
    if let Some(speed) = self.speeds.lock().unwrap().get_mut(&event.area) {
        event.scroll = (event.scroll + *speed * event.delta).clamp(0.0, event.max);
        *speed *= 0.6_f32.powf(event.delta);
    }
}
```

With no listener the lists scroll as vanilla's do and nothing is asked.

## Taking a screenshot

`ClientHost::request_screenshot()` takes a screenshot as the screenshot key (F2) does. The next
frame is read back at the size F2 saves, the `screenshot` hook runs on it as it does for F2 (so every
mod's screenshot listener sees mod-started screenshots too, and may change, rename or cancel them), and
the PNG is written to the player's `screenshots` folder under vanilla's file name with F2's chat line.
`Ok(())` means the screenshot is queued, not yet written.

A mod-started screenshot never replaces a file. Each PNG is written to a temporary file in the same
folder and then published under its final name only if no file has that name: a name the hook picked
that already exists keeps the existing file, the new one is deleted, and the chat line reports the
failure. A failed write leaves no partial file. A name the hook picked may create at most one new
folder: a deeper path reports the failure and writes nothing.

It returns `Err(ScreenshotError)` and queues nothing:

| Error | When |
|---|---|
| `Busy` | a capture is queued or being read back, the `screenshot` hook is running, a screenshot is still being written, or a screenshot sequence runs |
| `BudgetExhausted` | mod-started screenshots have written 4 GiB this game session, shared by all mods |
| `Folder` | the `screenshots` folder could not be created |
| `Unavailable` | no window renders here: a server's thread or a client without a renderer |

One screenshot runs at a time, so a mod cannot queue a burst. The session budget counts each written
capture at its uncompressed size after the hook (4 bytes a pixel, 6 for an HDR copy), an upper bound on
the PNGs, and at least 1 MiB: about 500 screenshots at 1920 by 1080, 120 at 3840 by 2160, and never more
than 4096. A capture that would pass the budget once the hook has run is not written, and the chat line
reports the failure. The budget is reset when the game restarts. F2 itself is never limited.
