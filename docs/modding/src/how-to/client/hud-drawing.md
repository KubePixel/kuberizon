# Drawing on the HUD and in screens

A HUD layer, a screen or a tooltip hook draws through the `DrawContext` it is handed, in GUI pixels. Each call
is one of vanilla's `GuiGraphics` calls: `fill`, `text`, `sprite`, `item_stack` and the others. `gui_paint`
takes a buffer of `GuiDraw` ops for the same calls, with `Push` / `Pop` for the pose. Native and wasm mods use
the same methods and the same ops.
A sprite drawn with the crosshair's inverting blend (`RenderPipelines.CROSSHAIR`, the colour under it
inverted) is `GuiDraw::Sprite { blend: Blend::Crosshair, .. }` in a `gui_paint` buffer (`mod_api::Blend`).
A `GuiDraw::Sprite` id is a GUI sprite id, as `blitSprite` takes it: `container/slot` for vanilla, `mymod:indicator/horizontal`
for `assets/mymod/textures/gui/sprites/indicator/horizontal.png`.
A texture too big for the GUI atlas (a 2400x514 logo frame) is `DrawContext::texture(id, src, dst, tint)`:
`GuiGraphics.blit(GUI_TEXTURED, id, ...)` with `id` `mymod:textures/gui/frame.png`, bound as its own GPU
texture, loaded on first use and freed when no frame draws it.

## Active control prompts

Resolve a glyph in the draw hook rather than caching it. `ClientHost::input_glyph` reads the
current vanilla mapping for the device the player used last; changing Jump in Controls affects the
next draw. On a controller it uses that player's binding, artwork family and Nintendo letter
setting. An unknown or unbound mapping returns `None`; a stick tilt is not a button binding.

```rust,ignore
use mod_api::{ClientHost, ControllerButton, GuiRenderPostEvent, prelude::*};

fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
    let mut x = 20.0;
    for glyph in [
        host.input_glyph("key.jump"),
        host.mod_input_glyph("mymod", "zoom"),
        host.key_input_glyph("key.mouse.left"),
        host.controller_input_glyph(ControllerButton::South),
    ].into_iter().flatten() {
        event.batch.input_glyph(&glyph, [x, 20.0], 0xFFFF_FFFF);
        x += glyph.size()[0] + 4.0;
    }
}
```

`mod_input_glyph` uses the registered mapping's actual assigned key or mouse button, including
modifiers. It has no controller binding. Explicit physical queries don't follow the last input
method: a physical key names itself, and `South` denotes the bottom face button even when Nintendo
letter mode binds Jump to the right face button instead. A controller must be available for the
controller query. `glyph.label()` gives the displayed label for text alternatives.

`DrawContext::input_glyph` takes the top-left of the glyph's layout box in GUI pixels and an ARGB
colour multiplier. Opaque white preserves the artwork or key label's original colours. The game
draws through its own atlas and the current clip; the mod never needs a sprite name or UV.

## Inventory and hotbar animation

Use `screen_render_background` to draw between the container panel and its slots, or
`screen_render_foreground` to draw over the slots but under the carried stack and tooltips.
`screen_render_pre` can cancel stock screen drawing; `screen_render_post` runs after
tooltips even if Pre cancelled. These are the actual container render stages.

`recipe_book_render` draws on the same batch after the **open stock** recipe book's panel,
current page and alternatives, before Foreground and deferred tooltips. `event.rect` is
the panel in GUI pixels (`[x, y, width, height]`); `event.covers_menu` marks the narrow
mode in which the book owns input over the container slots. A closed book, a cancelled
screen, or a book supplied by a native mod screen does not fire this hook.

For an item redraw, save the callback's translation with `draw.push_translation()`,
apply a GUI-pixel offset with `draw.translate([dx, dy])`, and restore it with
`draw.pop_translation()`. `draw.translation()` reads the cumulative offset. It starts
at zero for each hook call, and a clip follows the translation **when opened**, then
stays fixed on screen. Translate the drawing without offsetting its input coordinates again.
Every listener of a hook call shares the translation and the clips, so pop and close what
you open: the game discards what is left open only when the hook call returns.

`gui_draw_item_with` draws both the icon and its decorations. Use
`gui_draw_item_decorations_with` to redraw **only** the bar, cooldown and count over an
already drawn icon, with `Some(text)` to override the count or `None` for the usual count.
The decoration-only helper does not re-enter `item_decorations`.

`draw.game_time_delta_ticks()` gives the gameplay timer's advance for the frame, not
`ScreenView.partial_tick` or the GUI easing delta. While the stock hotbar's items draw,
and in `gui_layer_post` for `minecraft:hotbar`, `draw.hotbar_origin()` gives the panel's
absolute GUI top-left. It is absent in other layers, on container slots, and when the
stock hotbar is hidden, cancelled, or replaced by the spectator hotbar.

On the engine side, `Game::draw_slot_item` and the HUD's `Game::draw_item` use the same
item-decoration path, with absolute GUI coordinates. `Game::draw_recipe_book` routes an
open stock book through its own painter, while native screens keep their own book draw
path. None of these draw stages changes the menu or sends a click.

`hotbar_item_draw` is the hotbar's `container_item_draw`: asked for all nine slots (empty ones too) and the off hand,
it scales and moves the item, takes over the pickup squeeze (`pop`), hides it, and paints under it with `draw`.
`decorations_scale` scales the count and the damage bar on top of `scale` (`1.0 / scale` keeps their size).
`host.local_inventory_slot(slot)` reads what a slot of this window's player holds.

`host.action_bar_ticks()` gives the ticks the action bar's line has left and whether it cycles through the colours, for
an animation of its own.

`host.contextual_bar()` tells which bar vanilla draws in `minecraft:contextual_info_bar` now (experience, locator, a
mount's jump bar or none), for a mod that redraws one of them.

## Replace the ping bars in the player list

Use the client hooks `tab_list_latency_width` and `tab_list_latency_draw` together. The first runs
before the visible list is laid out. Set `event.width` to the width your drawing needs in GUI pixels;
the default is 13, the maximum is 128, and a narrow screen can leave less space.

The second runs at each visible row's ping-icon slot. It provides `player_uuid`, the profile's
`player_name`, and `latency_ms` (negative means unknown). The game clips your drawing to `bounds`,
given as `[left, top, right, bottom]` with exclusive right and bottom edges. The rectangle may
be narrower than requested to keep the name and objective score clear. Return `Flow::Cancel` to
omit that row's ping bars, or `Flow::Continue` to leave them in place.

```rust,ignore
fn tab_list_latency_width(&self, _: &dyn ClientHost, event: &mut TabListLatencyWidthEvent) {
    event.width = 54;
}

fn tab_list_latency_draw(
    &self,
    _: &dyn ClientHost,
    event: &mut TabListLatencyDrawEvent<'_>,
) -> Flow {
    let [left, top, right, _] = event.bounds;
    if right <= left || event.latency_ms < 0 {
        return Flow::Continue;
    }
    let label = format!("{} ms", event.latency_ms);
    event.draw.text(&label, [left as f32 + 1.0, top as f32], 0xFFFF_FFFF, false);
    Flow::Cancel
}
```

## Animating the game's own buttons

`button_draw` is asked for each text button of the game's screens as it is drawn. `button` is the same number every
frame, so keep a spring per button under it; `pose` is a 2x3 matrix about the button's centre, and `highlighted`,
`sprite` and `hidden` restyle, replace or drop the vanilla look. `button_pressed` names the button a click, Enter or a
controller pressed, with the same number. Both fire without a host, from the drawing itself.

```rust,ignore
fn button_draw(&self, event: &mut ButtonDrawEvent<'_>) {
    let s = self.spring(event.button, event.hovered);
    *event.pose = [s, 0.0, 0.0, 0.0, s, 0.0];
}
```

## Laying out the title and pause menus

`widget_layout` is asked where each button of the title and the pause screen goes. `widget` is its name, the same in every
language (`singleplayer`, `back-to-game`; the hook's page lists them). Move and resize it through `rect`, rename it with
`label`, take it out with `visible`, grey it out with `active`: the mouse, the keyboard and the controller follow. It is
asked again on every resize, and several times a frame on the title, so answer from `size` alone and leave motion to `button_draw`.

```rust,ignore
fn widget_layout(&self, event: &mut WidgetLayoutEvent<'_>) {
    match (event.screen, event.widget) {
        // A column at the left edge.
        ("title", "singleplayer") => *event.rect = [12.0, event.size[1] / 2.0, 120.0, 20.0],
        ("title", "minecraft-realms") => event.visible = false,
        _ => {}
    }
}
```

## Gradient fills

`DrawContext::fill_gradient(rect, top, bottom)` is vanilla's `GuiGraphics.fillGradient`, the call screen
backgrounds and tooltips are drawn with. `rect` is `[x, y, w, h]` in GUI pixels, as `fill` takes it. `top` and
`bottom` are straight-alpha ARGB colours (`0xAARRGGBB`): `top` at `y`, blending to `bottom` at `y + h`.
With positive extents these are the visual top and bottom edges. Alpha blends with the colours, so a gradient can
fade out. The current HUD shader discards interpolated alpha below 0.004, not just exact zero; near-transparent
fragments can therefore differ from vanilla's exact-zero discard.

```rust,ignore
fn gui_render_post(&self, _: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
    // A panel shaded from dark purple at the top to black at the bottom.
    event.batch.fill_gradient([20.0, 20.0, 120.0, 60.0], 0xF010_0010, 0xF000_0000);
    // A shade that fades out downwards.
    event.batch.fill_gradient([20.0, 80.0, 120.0, 10.0], 0x8000_0000, 0x0000_0000);
}
```

In a `gui_paint` buffer the same call is the op `GuiDraw::FillGradient { x0, y0, x1, y1, top, bottom }`, with
vanilla's corner arguments: `top` stays on the `y0` edge and `bottom` on the `y1` edge.

- **Pose and clip.** A gradient follows the current pose (a `gui_paint` buffer's `Push`) and the hook call's
  clip (`push_clip`), as `fill` does. A clip that cuts the rectangle keeps the colour ramp: the cut edge has the
  colour that was there.
- **Empty or inverted.** Zero width or height draws nothing, as does inversion on exactly one axis.
  Inverting both axes (`w < 0` and `h < 0`, or `x1 < x0` and `y1 < y0`) draws sorted bounds with the
  colours flipped: the first colour stays on its input y edge, now the lower edge. This preserves vanilla's
  visible winding and colour placement. A `fill_gradient` rectangle with a NaN or infinite coordinate draws nothing.
  Zero-area calls are culled here; vanilla can retain their layering bounds without drawing pixels.
- **Cost.** One quad on the GUI batch, as `fill`; nothing is drawn or kept when a mod doesn't call it.
- **Wire layout.** `GuiDraw` gained the `FillGradient` variant: rebuild wasm mods against the new SDK.

## Branded loading overlay (native client)

Implement `ModHooks::loading_overlay_style` to change the branded startup,
resource-pack reload, or settings preview. `LoadingOverlayStyleEvent` carries the
phase, normalized progress, and the mutable style for that frame. The hook is
not called for the unbranded bootstrap or world-joining screens.

```rust,ignore
fn loading_overlay_style(&self, event: &mut LoadingOverlayStyleEvent<'_>) {
    event.style.background = 0xFF10_1420;
    event.style.bar_background = Some(0xFF1A_2234);
    event.style.bar_fill = 0xFF85_D7FF;
    event.style.bar_border = 0xFFB4_D8F5;
    event.style.logo = LoadingOverlayLogo::ChannelDeltas {
        darken: 0xFF00_0010,
        lighten: 0xFF50_759B,
    };
}
```

Colors are straight-alpha ARGB. The two logo sprites keep their original
positions and UVs. `ChannelDeltas` subtracts RGB first, then adds RGB; each pass
is scaled by the texel and the supplied alpha. `Tint` uses ordinary alpha
blending, `Hidden` omits the logo, and `Original` leaves it unchanged.

From an in-game settings callback, call `host.preview_loading_overlay(ms)` to
show the same overlay with synthetic progress. It returns `false` when a preview
cannot start, for example when a real reload is underway. Its lifetime is
bounded; Escape or the controller's Back action dismisses it and returns to the
underlying settings screen. A preview does not reload resources or save settings.

`loading_overlay_render` draws pictures of your own over the logo and the bar, each frame, and can keep the
overlay up until they have played. It works from the first branded frame at startup, before the title screen and
before there is a host:

```rust,ignore
fn loading_overlay_render(&self, event: &mut LoadingOverlayRenderEvent<'_>) {
    let start = *self.start.get_or_init(Instant::now);
    let t = start.elapsed().as_secs_f32();
    if event.phase != LoadingOverlayPhase::Startup || t >= 5.0 {
        return;
    }
    event.hold = true; // not the last frame
    event.alpha = 5.0 - t.max(4.0); // the last second fades out over the title screen
    let [w, h] = event.size;
    let frame = (t * 12.0) as u32 % 4;
    event.quads.push(LoadingOverlayQuad::new(
        "example:textures/gui/logo.png",
        [0.0, frame as f32 * 16.0, 64.0, 16.0], // in the texture's pixels
        [w / 2.0 - 128.0, h / 2.0 - 32.0, 256.0, 64.0],
    ));
}
```

A quad with `behind` set is drawn right over the background instead, under the logo and the bar: a splash picture.

Hide the stock logo with `loading_overlay_style`. Set `hold` in every frame that must not be the last; while a mod
holds the overlay at startup the title screen under it gets no input. `progress` moves the bar elsewhere, and samples pushed to
`sounds` play from that frame on.

## Replacing only the hearts

`health_hearts` stands for `Hud.extractHearts` alone: armour, food and air still draw as vanilla's,
in one `player_health` layer. The event carries the arguments vanilla passes to the heart row this frame
(`x_left`, `y_line_base`, `row_height`, `offset_index` of the heart regeneration lifts, `max_health`,
`current_health` and the blinking `old_health` in half hearts, `absorption`, `blink`) and the frame's
`HealthInputs` (heart type, hardcore). Set `draws` to your hearts; they draw between the armour and food
rows, and vanilla's hearts and their low-health jiggle (its random draws) are skipped. `health_hud`
still replaces every row and wins over it.

## Hiding the camera overlays and F3

`gui_layer_pre` also asks `minecraft:camera_overlays` before every other layer, NeoForge's
`VanillaGuiLayers.CAMERA_OVERLAYS` (`Hud.extractCameraOverlays`: the vignette, the spyglass scope,
the carved pumpkin and other worn overlays, powder snow's outline, the portal and nausea swirls),
and `minecraft:debug_overlay` after the screen and the toasts while F3 shows something. Return
`Flow::Cancel` to hide them for the frame, keeping the rest of the HUD. While F1 or a canceled
`render_gui_pre` hides the HUD, the camera overlays' layer is not asked. Mod layers cannot be placed relative to these two.

## Moving the chat

`customize_chat_overlay` moves the in-game chat (`CustomizeGuiOverlayEvent.Chat`): `x` and `y` in whole GUI pixels,
and `y_offset` for a fraction of one, as a slide animation translates the pose by a float. `scroll` tells how many
lines the chat is scrolled up (`chatScrollbarPos`), so an animation can stop while the player reads back.

`chat_line_draw` fades single lines: `alpha` is vanilla's opacity of line `line` of message `message`, `age` ticks old;
set it from 0 to 1. The background goes with it unless `background_alpha` gets an opacity of its own. Both numbers are those of `chat_line_added`, whose `hide_tag` leaves a line without the coloured
bar at its left. `chat_input_offset` draws the chat screen's input box and the band behind it `y_offset` GUI pixels
further down.

To move a layer, set `offset` in `gui_layer_offset`: the hearts higher for a bar of your own
under them, say. To hide the chat, cancel `gui_layer_pre` for `minecraft:chat`; to draw the sleep fade with another opacity, cancel
`minecraft:sleep_overlay` and fill the screen yourself. `overlay_message` changes or stops the text above the hotbar
(the action bar, "Press Shift to dismount", the sleep count).

## Cloud speed

`cloud_time` gives the ticks the clouds drifted by, each frame; write another `time` to speed them up or stop them. `cloud_shape`
gives their cells another size, other shades and an alpha that changes from bottom to top.

## Item frames

`item_frame_draw` tints (`tint`, `0xRRGGBB`; `tint_wood = false` for the leather alone) or cancels the model of a frame, and `render_item_in_frame` its item:
`invisible` tells a frame without a model, `offset` and `scale` move and size the item in the frame's own axes. To keep
a colour with the frame itself, read the placing `stack` in `hanging_place` (server), whose `entity` is the id the frame
gets, and put it back on the item in `item_frame_drop`.

## Who rides what

`client_riding_changed` tells a client that `rider` got on or off a vehicle, with its `position` from just before, for a
mount drawn as a slide (`entity_draw`'s `offset`).

## Where vanilla's layers drew

A widget that keeps clear of vanilla's HUD reads where a layer drew with
`ClientHost::hud_layer_bounds(layer)`: the smallest `[x, y, w, h]` rectangle in GUI pixels, as
`fill` takes one, holding everything that layer drew in the last frame, its pose and clip
applied. `layer` is an id `gui_layer_pre` lists, or a layer a mod registered
(`register_gui_layers`).

```rust,ignore
fn gui_layer_draw(&self, host: &dyn ClientHost, event: &mut GuiLayerDrawEvent<'_>) {
    if event.layer != "armorhud:pieces" {
        return;
    }
    let [w, h] = event.draw.size();
    // Above the subtitles while they show, else in their corner.
    let bottom = match host.hud_layer_bounds("minecraft:subtitle_overlay") {
        Some([_, y, _, _]) => y - 2.0,
        None => h - 30.0,
    };
    event.draw.fill([w - 82.0, bottom - 20.0, 80.0, 20.0], 0x7800_0000);
}
```

- **What counts.** Only the layer's own drawing: what mods draw in its `gui_layer_pre` and
  `gui_layer_post` is left out. The box is measured from what the layer drew, so the subtitles'
  box is their background (vanilla's `SubtitleOverlay` box), the boss bars' covers every bar and
  name, the hotbar's its slots and selection, with the off-hand slot and the attack indicator
  while they show, the effects' every icon, and the chat's every line shown. A sprite's transparent edges and text
  shadows are inside it.
- **None.** A layer that drew nothing that frame reads `None`: a mod hid it (`Flow::Cancel` in
  `gui_layer_pre`), F1 or a canceled `render_gui_pre` hid the HUD, or it had nothing to show (no
  boss bar, subtitle, effect or recent chat line). So does an id no layer has.
- **One frame behind.** Every read in a frame, before or after the HUD draws, gets the boxes of
  the last frame that drew the HUD (a loading frame keeps them): a box follows its layer one
  frame late.
- **Cost.** The HUD keeps one box per layer, measured as it draws; the call is a lookup. Native
  and wasm mods make the same call.

## A filled map of your own

`ClientHost::map_colors(id)` gives the 128 by 128 colour bytes of a map this client has, and
`ClientHost::map_decorations(id)` what it marks: the players' arrows, banners, frames and structures as `MapMarker`s,
each with its type, `map/decorations/...` sprite, place in half map pixels, turn (0 to 15) and styled name. A map in an
item frame shows those with `shown_on_frame`; one held in hand shows them all.

## Blends and highlighted text

`GuiDraw::Sprite` and `GuiDraw::Blit` take a `blend`: `Textured` lays the picture over by its alpha, `Vignette` darkens,
`Nausea` adds its light and `Crosshair` inverts what is under it. `DrawContext::text_highlight(rect, invert)` is the
selection of a text box: with `invert` the text already drawn there shows in its opposite colours on blue.
