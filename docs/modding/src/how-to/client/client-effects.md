# Client effects and tooltips

Use client services to edit tooltips, draw extra camera views and change local sound output. See the [API reference](../../reference/api.md) for the generated signatures.

## Reading the tooltip preference

Read `ClientHost::gui_options().advanced_item_tooltips` for the current
`advancedItemTooltips` preference (F3+H). The snapshot reflects the current client
setting on native and wasm; request a new snapshot after a toggle. This is separate
from the advanced flag supplied to an individual tooltip request.
`ClientGuiOptions::dark_mojang_studios_background` is the Accessibility "Monochrome Logo" option
(`darkMojangStudiosBackground`): a mod's own loading screen draws black, not brand red, when it is on.

## Adding tooltip lines

Use `ItemPart::tooltip` for an attached item's own lines at the vanilla
`Item.appendHoverText` position, after the name and before component lines.
Use `Hooks::item_tooltip` for NeoForge's global `ItemTooltipEvent` moment: it
receives every item's finished tooltip, including the parts' earlier lines,
component lines and advanced information. No attached part is needed for a
global listener, so this is also how a mod edits vanilla or other mods' tooltips.
The global event supplies the stack, display settings, player IDs, and the
request's `advanced` and `creative` flags on native and wasm alike.
Vanilla enchantment descriptions, including those on enchanted books, retain
their root `TextContent::Translatable { key, .. }`. Match that key (for example,
`enchantment.minecraft.sharpness`), not the displayed name, level, or color.

To restrict a tooltip edit to the enchanting table, read the live topmost
screen from the hook's `&dyn ClientHost`:

```rust,ignore
let enchanting_table_is_open = host.current_screen().is_some_and(|screen| {
    screen.id == "inventory" && screen.menu.as_deref() == Some("minecraft:enchantment")
});
```

A chest and the player's inventory also report `inventory`, but with a
different or absent menu type. If a dialog or prompt covers the enchanting
table, the query reports the covering screen instead. Normal play returns
`None`. The query works on native and Wasm without subscribing to screen hooks.

## Drawing a second world camera

Native internals mods can request extra world cameras through `world_views` and
consume their textures in `world_view_drawn`. These are raw renderer callbacks, not
portable API callbacks: wasm mods cannot use them. Construct a `WorldView` with a
stable ID, camera, yaw, pitch, field of view and pixel size, and push it to the
`WorldViews` the hook hands you. The hook is asked once a frame. Up to eight
views with distinct IDs are taken, with sides limited to 4096 pixels and the
device limit, and 4 x 4096 x 4096 pixels in all. `push` refuses any other view
with a `WorldViewRefusal` naming it and the reason, and logs each refusal once.
Each view culls the world with its own frustum, and the player's view keeps its
own culling. Entities and block entities are built for what the camera or any
view sees; entity occlusion culling (the `entityCulling` setting) proves an entity
hidden from the player's camera only, so it is off for a frame with views, and an
entity behind a hill from the player still reaches a view that sees it. These
callbacks have no Wire form.

For a view seen in another view, such as a portal seen through a portal, push the
outer view first and add `with_parent(outer_id)` to the inner one. Views nest up to
depth 5; depth 6 is refused. The inner view is drawn first, so in the outer view's
`world_view_drawn` its picture is this frame's: draw it into the outer view's
target there. `WorldViewDrawn` carries each view's `parent` and `nesting_depth`.

For a view through a portal, add `with_clip_plane([x, y, z, d])`: nothing behind
that world-space plane is drawn, and the camera must be behind it. In such a view
an entity wins the depth test against terrain up to 1/1024 of its distance in
front of it (about 1 block at 1024 blocks). For a mirror,
give the camera reflected through it and add `with_mirror()`: the picture is
flipped left to right, with face culling flipped to match, so the same faces are
culled as in an unmirrored view. A clip plane with a zero normal, a value that is
not finite, or the camera in front of it refuses the view.

A view draws the player's level unless it names another with
`with_level(Some(level))`, a `LevelRef` from `host.level(dimension)`; `None` is the
player's level, and so is a handle naming it. Viewed levels are not drawn yet: a view
of any other level (one the server keeps open for viewing, a handle from an earlier
epoch, a level closed or never open) is refused as `WorldViewRefusalReason::Level`
and logged once. The handle is resolved once a frame, so a stale one is refused from
the next frame on.

Use `world_view_drawn` to copy a still to your own buffer or draw into the supplied
target with its encoder. Copy a picture you need to preserve: targets are reused
while requested and retired when absent. Views draw before `world_drawn`, where
you can composite their pictures into the player's frame. Extra cameras increase
rendering work and do not include particles, weather, hands or shader-pack passes.
Extra views also omit the sun, moon, stars, clouds and block outline. Translucent
terrain uses the player camera's sorting. See the generated `world_views` hook notes
for the rendering contract.

Views draw the player's own level for now. The other levels a server opens for the
client (viewed levels) are meshed only while a view names one, after the player's own
level's work and on one worker at a time, and their meshes stay 5 seconds after no view
names the level. Once views of a viewed level are drawn, such a view draws the sections
meshed so far and nothing where a section is not meshed yet.

## Matching the frame's sky and light

A pass in `world_drawn` that draws its own picture (a map, a hologram, a view's
composite) can sit in the frame's light with `WorldDrawn::look` (`WorldLook`): the
fog's colour and distances as the terrain mixes them, unit world directions to the
sun, the moon and the body lighting the frame, `sunAngle`, the sky, ambient and block
light colours, the sunrise glow, star brightness, under water and water's fog colour,
and night vision. With a shader pack on, the directions follow the pack's
`sunPathRotation` and `shader_pack` is set: the pack's own sky, fog, lighting and
tonemap are its shader code and are already in `color`, so copy from `color` to match
them exactly, and use `look` for what the pack's uniforms were built from.

## Muffling sounds

`ClientHost::muffle_sounds(amount, lowpass, ticks, exempt)` temporarily muffles the sound output, for example to accompany ringing ears after a nearby blast:

- `amount`, from 0 to 1, is the fraction of every sound's volume taken away.
- `lowpass`, from 0 to 1, dulls the output, from untouched to a 300 Hz low-pass.
- Both effects start at full strength and fade linearly over `ticks` client ticks. The fade waits while the game is paused.
- The sound events in `exempt` remain clear, including ones already playing. Use this for the mod's ringing sound. Other sounds already playing, music and interface clicks are muffled too.

A new call replaces the current muffle; `ticks` of 0 ends it immediately. The effect belongs to the sound output, so every splitscreen player hears it. The call refuses an amount or strength outside 0 to 1, more than 64 exempt events, or an exempt event that is not a namespaced sound ID, without changing the output. Server code cannot call this client-only service.

Play the accompanying sound through `ClientHost::play_local_sound` with a `SoundPlay`.

## A muffled sound and a room that rings

`SoundRef::set_low_pass(host, gain, gain_hf)` muffles one sound a mod plays, as a wall in front of it does: `gain` is
what is left of all of it and `gain_hf` what is left of its treble (5000 Hz) on top, each from 0 to 1. `1.0, 1.0` clears
it. Asked right after the play, the sound starts muffled.

`ClientHost::set_reverb(Some(reverb))` puts one reverb on the whole sound output, and `None` takes it away. `SoundReverb`
has the terms and ranges of OpenAL's EAX reverb, and its default is that effect's:

```rust
let mut cave = mod_api::SoundReverb::default();
cave.decay_time = 6.0;
cave.late_reverb_gain = 0.6;
cave.send_gain = 0.4; // how much of every sound goes in
host.set_reverb(Some(cave));
```

Both can be called every tick with new values: they glide over about 20 ms and don't click. The reverb takes in every
sound, music and clicks included, as it was before its own low-pass and its fade with distance (`room_rolloff` at 1 fades
it too). There is one reverb for the whole client: the last mod to call sets it. Take it away when the player leaves the
world. With neither in use the mixer does no more work than before.

## Hearing a block event on the client

`Hooks::client_block_triggered` hears each block event the server sends once the client has run it
(`ClientLevel.blockEvent`): `pos`, the block id, `b0` and `b1`. A chest's lid is `b0` 1 with the opener
count in `b1` (`ChestBlockEntity.triggerEvent`), so a mod sees it open (0 to 1) and close (to 0) with a
`ClientHost` to add particles or play sounds. A barrel shows its lid as the `open` property: attach
`BlockPart::on_block_state_change` to `minecraft:barrel` and read the client's notice (`LevelSide::Client`).

## Hearing a level event on the client

`Hooks::client_level_event` hears each level event before the client plays it (`ClientLevel.levelEvent`,
`LevelEventHandler.levelEvent`): `kind`, `pos` and `data`. A mace's smash is 2013 with the particle count in
`data`; return `Flow::Cancel` and the client plays neither its particles nor its sound, so a mod can draw its
own shockwave instead. Global events (a wither spawning) are not told.

## Playing your own samples

`ClientHost::play_local_pcm(&sound, samples, rate, channels, start, after)` plays audio the mod decoded or made
itself, such as an emote's song, a recorded clip or a synthesised tune, for this player only:

- `samples` is signed 16-bit PCM, interleaved, with `channels` (1 or 2) samples to a frame at `rate` frames a
  second (8000 to 192000). The host copies them during the call.
- Playback begins `start` frames in, so a player who joins a song already under way hears it from the right
  place.
- `sound` is a `SoundPlay`, as for `play_local_sound`: its source's volume slider, volume, pitch, position,
  attenuation and looping apply, and the sound pauses with the game. Its event is not loaded. It names the
  play for `play_sound` hooks and `muffle_sounds` exemptions, and its subtitle shows if the resources have one.

The returned `SoundRef` works as `play_local_sound`'s does (`state`, `stop`, `fade`). `SoundRef::set_position`
moves a playing sound from the next audio update, so a song played at its player can follow them. `SoundRef::set_pitch`
changes its pitch the same way (a scroll tick that speeds up with the scrolling), and `SoundRef::set_volume` its volume:
0 silences it without ending it, which a `fade` to 0 does, and above 1 it carries further than `SoundPlay` lets it. Keep the
handle while the song plays and move it from a tick hook (`dancer_position` stands for however the mod finds
the player):

```rust
static SONG: std::sync::Mutex<Option<mod_api::SoundRef>> = std::sync::Mutex::new(None);

// When the emote starts: 48 kHz mono, joined 2.5 seconds in.
let play = mod_api::SoundPlay::at("mymod:emote.song", mod_api::SoundSource::Players, dancer_position(&*host));
*SONG.lock().unwrap() = host.play_local_pcm(&play, &pcm, 48_000, 1, 120_000, 0);

// Each client tick, while it plays:
fn client_tick_post(&self, host: &mut dyn mod_api::ClientHost, _: &mut mod_api::ClientTickPostEvent) {
    let mut song = SONG.lock().unwrap();
    if let Some(sound) = *song {
        // false once the song is over: let the handle go.
        if !sound.set_position(&*host, dancer_position(&*host)) {
            *song = None;
        }
    }
}
```

The call returns `None` and plays nothing for an empty clip, a `start` past its end, a rate or channel count
out of range, or more than 28 800 000 samples (ten minutes of mono at 48 kHz). Server code cannot call it.

`SoundRef::seek(host, at)` goes to a part of any sound a mod plays, from 0 (its start) to 1. Asked right after the play,
the sound begins there, and a looping one repeats whole. An ambience that loops for minutes can then open somewhere else each time:

```rust
let wind = host.play_local_sound(&mod_api::SoundPlay::ui("mymod:ambient.wind").looping(0), 0)?;
wind.seek(&*host, random_fraction);
```

`SoundRef::set_paused(host, true)` pauses one sound, and `false` carries it on from there. `SoundRef::position_secs(host)`
is how many seconds into its samples it is, to follow a melody's notes or lyrics.

## Streaming samples as they are made

For audio that is endless or made on the fly (a synthesiser, a decoder of the mod's own format), implement
`mod_api::PcmStream` and pass it to `ClientHost::play_local_stream(&sound, stream, rate, channels, after)`.
The game calls `read(frames)` at each audio update and keeps about half a second ahead. `read` answers up to
`frames` frames of interleaved 16-bit PCM, fewer if that is all it has. An empty answer ends the stream, and
the sound stops once the samples it already gave have played. `sound` works as it does for `play_local_pcm`,
but a looping `SoundPlay` is refused: a stream that should repeat replays its own audio. The game drops the
stream once the sound is over or stopped. Wasm mods can stream too: the game holds the stream by id.

```rust
struct Tone(std::sync::atomic::AtomicU32);
impl mod_api::PcmStream for Tone {
    fn read(&self, frames: u32) -> Vec<i16> {
        let start = self.0.fetch_add(frames, std::sync::atomic::Ordering::Relaxed);
        (start..start + frames)
            .map(|i| ((i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 8_000.0) as i16)
            .collect()
    }
}
let tone = host.play_local_stream(&mod_api::SoundPlay::ui("mymod:tone"), std::sync::Arc::new(Tone(0.into())), 48_000, 1, 0);
```

## Changing the sky, the fog and the clouds

`sky_attributes` gives a client mod what the frame's sky, fog and clouds are drawn with, after the biomes, the
time, the weather and the packs had their say. Write the ones to change:

```rust,ignore
fn sky_attributes(&self, _: &dyn ClientHost, event: &mut SkyAttributesEvent<'_>) {
    *event.sky_color = [0.28, 0.63, 1.0];
    event.fog_end *= 0.5;
    event.sunrise_color[3] = 0.0; // no sunrise or sunset
    event.cloud_height += 128.0;
}
```

It is asked once a frame, so blend towards a new look over some ticks instead of jumping to it. Lightning's flash,
water, lava, blindness and darkness still act on top. The size and shape of the clouds can't be changed here: draw
your own with `render_environment_effect`, and none while `ClientHost::cloud_status` is `Off`.

## Placing the sun and the moon, and drawing under them

`sky_body` is asked each frame for the sun and for the moon, with the rotation and size the game would draw it with:

```rust,ignore
fn sky_body(&self, _: &dyn ClientHost, event: &mut SkyBodyEvent<'_>) {
    match event.body {
        SkyBody::Moon => event.size *= 2.0,
        SkyBody::Sun => event.shown = false, // this mod draws its own
        SkyBody::Sunrise => {} // takes only `shown`; the fog keeps its colour
    }
}
```

`render_sky_backdrop` draws on the sky before the sun, the moon and the stars, which then cover it. It takes what
`render_level_stage` takes; a cube of pipeline quads around `event.view.camera` whose shader reads the direction in
`input.position` covers the whole sky.

## Drawing your own lightning

`render_lightning_bolt` is asked each frame for each bolt about to be drawn, with its entity `id`, `pos`, `seed` and
`age`. Answer `Flow::Cancel` and draw another from the same values, for example in `render_level_stage`; the flash and the
thunder stay. `sky_flash` is asked each frame a flash lights the sky; answer `Flow::Cancel` to leave that frame dark, for a
storm without flashes. While `ClientHost::hide_lightning_flashes` is on, light neither the sky nor the clouds with it.

## Fading night vision

`night_vision_scale` is asked for the light and the fog of each frame while the player has Night Vision, with the ticks the
effect has left (`duration`, -1 for one that never ends). `scale` holds the game's value, which blinks in the last 200 ticks;
set `duration / 100` in the last 100 to fade it out instead.

## Colouring the rain

`weather_column` is asked for each column of rain or snow about to be drawn, with the block `pos` of its lower end:

```rust,ignore
fn weather_column(&self, host: &dyn ClientHost, event: &mut WeatherColumnEvent<'_>) {
    if !event.snow {
        *event.color = water_colour(host, event.pos); // multiplies the texture
        *event.texture = Some("mymod:environment/pale_rain".to_owned());
    }
}
```

The texture is `assets/mymod/textures/environment/pale_rain.png`; without one the pack's stays. It runs for up to 961
columns a frame, so keep a colour once worked out. The splashes on the ground are `rain_particle`'s.

## Showing another time or weather

`sky_environment` lets a client mod show the local player another time of day or weather, for example noon
while building, a clear sky for a recording, or night on a server where it is day. It is asked whenever the
frame reads the sky, with the frame's `partial` tick and the values the frame would draw:

| `SkyEnvironmentEvent` field | Meaning |
| --- | --- |
| `partial` | Ticks past the last tick, from 0 to 1 |
| `day_time` | The level's time of day (or PvP & HUD's view time); write it to show another |
| `rain` | The rain level from 0 to 1; write it to show more or less rain |
| `thunder` | The thunder level from 0 to 1; write it to show more or less thunder |

Only the picture follows: the sun, moon and stars, the sky's and fog's colour, the sky's light, clouds, and
falling rain or snow. The level's own clock and weather, gameplay (crops, mobs, beds) and the server keep
theirs, and nothing is sent. Rain and thunder count only in a dimension with weather. A level that is not finite
keeps the level's value, and the others are clamped to 0..=1. The hook may run more than once a frame, so
give the same answer each time. Only a client of a world (single player's included) asks it, never the game
that ticks the world. NeoForge has no counterpart; Java mods change `ClientLevel` with a mixin.

To move the client's clock itself, `host.set_client_day_time(ticks)` sets the time of day of this client's copy of the
level: a clock in the hand and everything that reads the time follow, not the sky alone. It runs on from there until
the server's next time packet replaces it, so set it each frame to hold it, as a night that rolls by smoothly does.

## Light that is no block's

`ClientHost::set_dynamic_lights(lights)` shows lights where there is no lit block: a torch in a hand, a dropped lantern, a
beam. Call it each client tick with all of this mod's lights; the new list takes the place of the last one, and an empty
one puts them out.

```rust
let mut torch = DynamicLight::new(DynamicLightShape::Point(eyes), 14.0);
torch.falloff = 2.0; // levels lost per block; 1.0 is how a block's light fades
torch.entity = Some(player_id); // drawn at least this bright itself, and so is the hand
host.set_dynamic_lights(vec![torch]);
```

`DynamicLightShape` is a `Point`, a `Segment` between two places or a `Column` up to the top of the level. Blocks,
entities, particles and the hand take the brightest of these and the block light, in parts of a level and through walls.
It is only drawn: mobs spawn and `LevelRef::brightness` answers as without it. Moving a light costs no meshing. The 64
nearest the camera are drawn.

## Chest lids

`host.set_lid_open(pos, open)` opens or closes the lid of a chest as this player sees it (it swings over the next
ticks), or shows a barrel open. Nothing is sent and no sound plays.

## Entity hitboxes

`entity_hitbox` is asked for every F3 + B box, with its `entity`: write `color` (`0xAARRGGBB`) to recolour or fade it,
set `box_only` to leave out the eye line, the view arrow and a dragon's parts, or set `hidden`.

## Switching an F3 entry

`host.toggle_debug_entry("mymod:cost")` turns a debug screen entry on or off as F3 + B does for the hitboxes, saves the
choice, and answers whether the entry is on now.

## Pausing and stopping sounds by source

`ClientHost::sound_source_pause(source, paused)` pauses every sound of one `SoundSource` (`true`) or resumes them (`false`), for example to pause the game's music while a mod's own player runs:

- The pause lasts until the source is resumed. The game's own pause and unpause, and a level change, leave a paused source paused.
- The pause belongs to the client, not to the mod that asked for it. Every mod shares it and nothing counts the pauses: if two mods pause the music, the first one to resume it resumes it for both.
- A sound of a paused source that starts meanwhile starts paused if it is streamed (music discs are) or looping, and so does any sound of `SoundSource::Music`, streamed or not. Paused music therefore keeps its track, and the music manager starts no other. A track that starts paused shows no Now Playing toast. On resume each sound plays on from where it was, and one that started while paused plays from its start.
- Any other sound of a paused source doesn't start at all, as vanilla skips a sound whose volume is zero (music aside): a block breaking, a raindrop, a note block, or a mod's own one-shot from `play_local_sound`, whose `SoundRef` then reads `Stopped`. A paused sound keeps its channel until the resume, and channels are limited: held raindrops on a paused `SoundSource::Weather` would take them all within a minute, and then no sound of any source could start.
- Only sounds played on that source are affected: `SoundSource::Master` pauses the sounds played on master, not every sound.
- `SoundRef::state` reads a paused sound as `Playing`.

`ClientHost::sound_source_stop(source)` stops every sound of the source, paused ones included, as `/stopsound @s <source>` does. A delayed sound that hasn't started yet is left alone. Stopping `SoundSource::Music` skips the current track: the music manager waits its usual delay, 5 seconds with Music Frequency set to Constant, and starts the next one.

Both calls take `&self`, so any client hook can make them. They apply at the next audio update (once a client tick), before the `play_local_sound` plays asked for in the same tick: a sound played right after a stop of its source keeps playing, and one played on a paused source starts paused or not at all, as above. They act on this client's sounds; in splitscreen that is the calling player's, and the music is the first player's. Both return `false` on a server.

## Replacing the fishing line

`Hooks::fishing_line` is asked once a frame for each fishing line the client draws, this player's and other
players': `hook_end` (a quarter block above the hook) and `hand_end` (the rod in the owner's hand) are the two ends
vanilla's `FishingHookRenderer` draws its sagging black line between, in level coordinates. Return `Flow::Cancel` to
leave the line out and draw your own between the same ends with `submit_custom_geometry`; set `hide_bobber` to
leave the bobber out too.

## Post chains

`host.set_screen_post_effect(Some(&id))` draws the world through `assets/<ns>/post_effect/<path>.json`, as
`GameRenderer.postEffect` does. `host.set_screen_post_effect_uniforms("MyUniforms", &bytes)` replaces a uniform
block's JSON values from the next frame with your std140 bytes (at most 128), as a Java mod writes the pass's
`customUniforms` every frame for its sliders; an empty slice gives the JSON's values back. A pass may sample the
target it writes (`minecraft:main` in and out), as vanilla's frame graph allows: the game runs it through a swap
target and a blit back.

`host.set_frame_post_effect(Some(&id))` runs a chain at the end of the frame instead, over the HUD, the screens and
the title too, with `set_frame_post_effect_uniforms` for its blocks. It needs no world and stays from one to the next.

## Render distance from a client mod

`host.set_render_distance(chunks)` sets the Render Distance option (2..=128) and applies it at once, without
saving `options.txt`; read it back with `graphics_options().render_distance` (Smooth Join lowers it while joining
and restores it).

`host.glint_speed()` reads the Glint Speed accessibility option (0 to 1), for a glint or shimmer of your own that
follows it.

## Links and config files from a mod's screen

`host.open_link(url)` opens a web page for a button on a mod's own screen, asking first as a chat link does
(`ConfirmLinkScreen`, unless Prompt on Links is off); only `http` and `https` addresses open. The question takes the
place of the mod's screen, whose render hooks wait for the answer.
`host.open_config_file(&path)` opens one of the mod's own text configs in the player's editor, for an "Edit manually"
button. Both answer whether they did.

## Weather on the client

`host.level_is_thundering(level)`, `level_is_raining(level)` and `level_is_raining_at(level, pos)` answer on the
client for the level it shows (`ClientLevel.isThundering`, `Level.isRainingAt`), from its own chunks.
