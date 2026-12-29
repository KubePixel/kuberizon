//! Host method declarations; access defaults and game forwarders are generated.
#![allow(unused_variables)]
use crate::*;
/// The client host's methods of the `effects` area, implemented by the game and reached through [`crate::ClientHost`].
#[horizon_mod_api_macros::host_area]
pub trait EffectsClientHost {
    /// Muffles the game's sounds for a while, as ears ringing after a close
    /// blast hear them: `amount` (0 to 1) of every sound's volume is taken
    /// away and `lowpass` (0 to 1) dulls it, from untouched to a 300 Hz
    /// low-pass. Both start in full and fade back in a straight line over
    /// `ticks` client ticks, held while the game is paused. The sound events in
    /// `exempt` (`mymod:ear.ringing`) play clearly through it, those already
    /// playing too, so the mod's own ringing stays sharp. Everything else is
    /// muffled, music and the interface's clicks included. A new call replaces
    /// the muffle in place; `ticks` 0 ends it at once. Nothing changes while no
    /// mod calls it. False, with nothing changed, on a server, for an amount or
    /// strength outside 0 to 1, or for an exempt event that isn't
    /// `namespace:path` or more than 64 of them. API @API:muffle_sounds@.
    #[access(ClientSetup)]
    fn muffle_sounds(&mut self, amount: f32, lowpass: f32, ticks: u32, exempt: &[&str]) -> bool;
    /// Side: client.
    /// Puts one reverb on the sound output (OpenAL's one EAX reverb slot that every source sends
    /// to), or takes it away with `None`: a cave that rings, a hall. Every sound feeds it, music and
    /// the interface's clicks included, through the one filter `send_gain` and `send_gain_hf` are;
    /// only a mod's own voices (`push_voice`) stay dry. It stays until another call changes it, and one
    /// mod's takes the place of another's: call again with new values as often as each tick, they
    /// glide over about 20 ms and don't click, and `None` when the player leaves the place or the
    /// world. What has gone in rings on when the send closes; `None` fades it all away. A reverb
    /// is worked out only while one is set. `muffle_sounds` dulls it with the rest. False, with
    /// nothing changed, on a server and for a value outside `SoundReverb`'s ranges.
    #[access(ClientSetup)]
    fn set_reverb(&mut self, reverb: Option<SoundReverb>) -> bool;
    /// Side: client.
    /// A small local vanilla particle; caller should rate-limit emission.
    #[access(WorldOnly)]
    fn flame_particle(&mut self, at: [f64; 3], soul: bool);
    /// Side: client.
    /// Opens or closes the lid of the chest at `pos` as this player sees it
    /// (`ChestLidController.shouldBeOpen`: a chest, trapped, ender or copper chest, which swings over the
    /// next ticks), or shows the barrel there open. Nothing is sent and no sound plays; the other
    /// half of a double chest has its own lid. It stays so until the server's next word on the block (a
    /// player opening or closing it, a block update). False on a server, for a block not loaded or
    /// without a lid.
    #[access(WorldOnly)]
    #[default_on_unavailable]
    fn set_lid_open(&mut self, pos: [i32; 3], open: bool) -> bool;
    /// Side: client.
    /// Plays `sound` for this player only (`SoundPlay`'s event: `minecraft:ui.button.click`,
    /// or a mod's own from its `assets/<id>/sounds.json`): nothing is sent to the server, and
    /// other players don't hear it. It takes `&self`, so a screen, key or mouse hook can play
    /// one: the sound is queued and starts at the next audio update (once a client tick),
    /// `after` ticks counted from then (0 to 1200, a minute; `SoundEngine.playDelayed`). `SoundPlay::ui` plays it at the listener as an interface sound
    /// (`SimpleSoundInstance.forUI`); `SoundPlay::at` at a position in the client's level,
    /// fading with distance (`volume` past 1 carries farther, 16 blocks times the volume), as
    /// thunder heard after the flash or a blast heard when its shock wave arrives. Its
    /// `SoundRef` follows and controls this play: `state`, `stop` and `fade`. None, with nothing
    /// played, on a server or for a value out of range; an event the resources don't have plays
    /// nothing, as vanilla's, and its handle reads `Stopped` once the update has tried it.
    #[access(ClientSetup)]
    fn play_local_sound(&self, sound: &SoundPlay, after: u32) -> Option<SoundRef>;
    /// Side: client.
    /// Plays the mod's own samples for this player only, as `play_local_sound` plays a sound
    /// event: an emote's song, a recording or a synthesised tune a mod decoded or made itself.
    /// `samples` are signed 16-bit PCM, interleaved, `channels` (1 or 2) to a frame, at `rate`
    /// frames a second (8000 to 192000); playback begins `start` frames in, to join a song
    /// already under way. `sound` says how it plays, as for `play_local_sound`: its source's
    /// volume slider, its volume, pitch, position, attenuation and looping (a loop restarts
    /// from the first frame). Its event isn't loaded; it names the play for `play_sound` hooks
    /// and `muffle_sounds`' exemptions, and shows that event's subtitle if the resources have
    /// one. The samples are copied, so the slice can be dropped after the call. The `SoundRef`
    /// follows and controls the play as `play_local_sound`'s does, and `set_position` moves it
    /// (a song following its player). None, with nothing played, on a server, for a value out of
    /// range, an empty clip, a `start` past its end or more than 28 800 000 samples (ten
    /// minutes of mono at 48 kHz).
    #[access(ClientSetup)]
    fn play_local_pcm(
        &self,
        sound: &SoundPlay,
        samples: &[i16],
        rate: u32,
        channels: u16,
        start: u32,
        after: u32,
    ) -> Option<SoundRef>;
    /// Side: client.
    /// Plays audio the mod makes or decodes as it goes, for this player only (Fabric's
    /// `FabricSoundInstance.getAudioStream`): as `play_local_pcm`, but the samples come from
    /// `stream` chunk by chunk, so it can be endless or made on the fly. `rate` (8000 to 192000
    /// frames a second) and `channels` (1 or 2) are the stream's format; `sound` says how it
    /// plays, as for `play_local_pcm` (one channel is positioned and fades with distance, two play
    /// direct). The game keeps `stream` and calls it at each audio update while the sound plays;
    /// the sound ends once the stream returns no samples and what it gave has played, or when its
    /// `SoundRef` is stopped, and the game then lets the stream go. A stream that falls behind is
    /// heard as silence until it catches up. None, with nothing played, on a server, for a value
    /// out of range or a looping `sound` (a stream that loops repeats its own audio).
    #[access(ClientSetup)]
    fn play_local_stream(
        &self,
        sound: &SoundPlay,
        stream: Arc<dyn PcmStream>,
        rate: u32,
        channels: u16,
        after: u32,
    ) -> Option<SoundRef>;
    /// Side: client.
    /// Pauses every sound of `source` (`paused` true) or carries them on (false), as the pause
    /// menu pauses the world's sounds (`SoundEngine.pauseAllExcept`) but for one source and until
    /// it is carried on: the game's own pause and resume, and a level change, leave a paused
    /// source paused. The pause is the client's, shared by every mod and not counted per mod:
    /// any mod carrying the source on ends it, another mod's pause included. A streamed or
    /// looping sound of it that starts meanwhile (a music disc is streamed), and any sound of
    /// `Music`, starts paused and keeps its channel, so paused `Music` keeps its track and the
    /// music manager starts no other; a track that starts paused shows no Now Playing toast.
    /// Carried on, each plays from where it was, one that started paused from its start. Any
    /// other sound of it doesn't start at all: a block breaking, a raindrop, a note block or a
    /// mod's own one-shot `play_local_sound` (whose `SoundRef` reads `Stopped`), so a long pause
    /// can't use up the sound channels. Only sounds played on that very source: `Master` pauses
    /// the sounds played on master, not every sound. It takes `&self`, so any client hook can
    /// ask: it applies at the next audio update (once a client tick), before the
    /// `play_local_sound` plays asked with it. False on a server.
    #[access(ClientSetup)]
    fn sound_source_pause(&self, source: SoundSource, paused: bool) -> bool;
    /// Side: client.
    /// Stops every sound of `source` playing, a paused one too, as a stop-sound packet naming
    /// only the source does (`SoundEngine.stop(null, source)`, `/stopsound @s <source>`); a sound
    /// still waiting out a delay isn't playing yet and is left. Stopping `Music` skips the track:
    /// the music manager waits its delay and starts the next one, as after `/stopsound`. It takes
    /// `&self` and applies at the next audio update, before the `play_local_sound` plays asked
    /// with it, which start after the stop. False on a server.
    #[access(ClientSetup)]
    fn sound_source_stop(&self, source: SoundSource) -> bool;
    /// Side: client.
    /// The particles alive in the client's level (`ParticleEngine.countParticles`): 0 once
    /// a clear is asked, and on a server.
    #[access(ClientSetup)]
    fn particle_count(&self) -> u32;
    /// Side: client.
    /// `ParticleEngine.clearParticles`: every particle and emitter goes before the next
    /// frame is drawn or the next particle tick runs, whichever comes first. It takes
    /// `&self`, so a screen or render hook can ask, as with `native_play_local_sound`.
    /// False on a server.
    #[access(ClientSetup)]
    fn clear_particles(&self) -> bool;
    /// Side: client.
    /// ClientLevel.addParticle: submits one local particle through the ordinary provider, camera-distance, setting and population limits. False without a loaded client world or for non-finite input. True means submitted, not necessarily visible.
    #[access(WorldOnly)]
    fn add_particle(&mut self, options: &ParticleOptions, at: [f64; 3], velocity: [f64; 3])
    -> bool;
    /// Side: client.
    /// `ClientLevel.addParticle(options, overrideLimiter, alwaysShow, x, y, z, ...)`: `add_particle`
    /// with vanilla's two flags. `override_limiter` draws the particle past the 32-block camera
    /// distance and a Minimal Particles setting; `always_show` (`addAlwaysVisibleParticle`, an
    /// explosion's "important" particle) still shows one in ten under Minimal and is dropped a third
    /// as often under Decreased. Both false is `add_particle`. Same refusals as `add_particle`.
    #[access(WorldOnly)]
    fn add_particle_with(
        &mut self,
        options: &ParticleOptions,
        at: [f64; 3],
        velocity: [f64; 3],
        override_limiter: bool,
        always_show: bool,
    ) -> bool;
    /// Side: client.
    /// How far from the camera the game still makes a particle, the 32 blocks of
    /// `LevelRenderer.addParticleInternal`, for the game's own and the mods'; None takes the 32
    /// back. It lasts until the game closes, and the last mod to set it wins. A server tells
    /// players within 32 blocks alone about most of its particles, so those stay as near. False,
    /// with nothing changed, on a server and for a negative or not finite distance.
    #[access(ClientSetup)]
    fn set_particle_distance(&mut self, blocks: Option<f64>) -> bool;
    /// Side: client.
    /// `ClientLevel.createFireworks`: draws a firework's explosions in this client's world as a
    /// bursting rocket draws them (`FireworkParticles.Starter`): each explosion's shape, colours,
    /// fade colours, trail and twinkle, one every other tick. The blast, and the crackle after a
    /// twinkling explosion, play only when `request.audible`, as for a rocket that isn't silent.
    /// Only the picture and the sound: no entity, no damage, nothing sent to the server, and other
    /// players see nothing (a mod's server half tells each client half to draw it). True means
    /// queued; false on a server, without a client player or world, for non-finite input or for
    /// more than 256 explosions. API @API:client_fireworks@.
    #[access(WorldOnly)]
    fn create_fireworks(&mut self, request: &FireworksRequest) -> bool;
    /// Every sound event the client's resources have (`SoundManager.getAvailableSounds`).
    #[access(ClientSetup)]
    fn sound_events(&self) -> Vec<Identifier>;
    /// Side: client.
    /// The output devices sound can play on (`SoundEngine.getAvailableSoundDevices`).
    #[access(ClientSetup)]
    fn audio_devices(&self) -> Vec<String>;
    /// Side: client.
    /// The output device the options ask for (`Options.soundDevice`).
    #[access(ClientSetup)]
    fn audio_device(&self) -> String;
    /// Side: client.
    /// Sets the lights this mod shows that are no block's, in place of the ones it set last: a torch
    /// in a hand, a dropped lantern, a beam. Blocks, entities, particles and the hand near one are
    /// drawn with its level, less with the distance, where that is brighter than the block light
    /// there; it goes through walls, and the brightest wins. Call it each client tick with
    /// every light, and with none to put them out; leaving the world puts them out too. Nothing is
    /// meshed again for a light that moves, and nothing is done while no mod has set one. Only the
    /// picture: spawning, `LevelRef::brightness` and the server don't see it. The 64 nearest the
    /// camera are drawn. A shader pack that lights the world itself shows only what it reads
    /// (`horizonDynamicLight0` to `15`). False, with nothing changed, on a server, without a client
    /// player, and for a value out of `DynamicLight`'s ranges.
    #[access(WorldOnly)]
    #[default_on_unavailable]
    fn set_dynamic_lights(&mut self, lights: Vec<DynamicLight>) -> bool;
    /// Side: client.
    /// Whether the block at `pos` of the level this client shows draws a beam now: a beacon on a
    /// pyramid with an open sky (`BeaconBlockEntity.getBeamSections`), an end gateway that has just
    /// appeared or let something through (`TheEndGatewayBlockEntity.isSpawning`, `isCoolingDown`).
    /// False for any other block, one not loaded, and on a server.
    #[access(WorldOnly)]
    #[default_on_unavailable]
    fn block_shows_beam(&self, pos: [i32; 3]) -> bool;
}
/// The handles' client reads of the `effects` area, implemented by the game and reached through [`Backend`].
// hidden: a handle's backend, reached through `Backend`; mods call the handle, never this trait
#[doc(hidden)]
#[horizon_mod_api_macros::host_area]
pub trait EffectsClientBackend {
    /// Side: client.
    /// Where a sound `play_local_sound` started is: waiting to start, playing, or over.
    #[access(ClientSetup)]
    fn sound_state(&self, sound: SoundRef) -> Option<SoundState>;
    /// Side: client.
    /// Stops the sound for good: a waiting one never starts and a looping one never repeats.
    #[access(ClientSetup)]
    fn sound_stop(&self, sound: SoundRef) -> bool;
    /// Side: client.
    /// Fades the sound's volume to a target over some unpaused ticks; a fade to 0 stops it at the
    /// end. While the game is paused the fade waits, and an interface or music sound keeps playing.
    #[access(ClientSetup)]
    fn sound_fade(&self, sound: SoundRef, volume: f32, ticks: u32) -> bool;
    /// Side: client.
    /// Moves the sound to `position` in the client's level from the next audio update, as a
    /// sound following its entity moves: a song played at its player follows them. A relative
    /// sound's position is an offset from the listener. False for a position that isn't finite,
    /// for a sound that is already over, and on a server.
    #[access(ClientSetup)]
    fn sound_set_position(&self, sound: SoundRef, position: [f64; 3]) -> bool;
    /// Side: client.
    /// Plays the sound at `pitch` (above 0, as `SoundPlay`'s; the engine keeps it within 0.5 to 2)
    /// from the next audio update, as a tickable sound changes its pitch while it plays. False
    /// for a pitch that isn't a number above 0, for a sound that is already over, and on a server.
    #[access(ClientSetup)]
    fn sound_set_pitch(&self, sound: SoundRef, pitch: f32) -> bool;
    /// Side: client.
    /// Muffles this one sound, as a wall between it and the player does (`AL_FILTER_LOWPASS` as its
    /// source's direct filter): all of it times `gain`, and its treble (5000 Hz) times `gain_hf`
    /// too, each 0 to 1; 1 and 1 leave it clear again. A new value glides in over about 20 ms, so one
    /// each tick doesn't click; asked with the play, the sound starts with it. What the sound
    /// feeds into a mod's reverb (`ClientHost::set_reverb`) isn't filtered by it. False for a value
    /// outside 0 to 1, for a sound that is already over, and on a server.
    #[access(ClientSetup)]
    fn sound_set_low_pass(&self, sound: SoundRef, gain: f32, gain_hf: f32) -> bool;
    /// Side: client.
    /// Plays the sound at `volume` from the next audio update, at once, as a tickable sound changes
    /// its volume while it plays; a fade in progress ends there. 0 silences it without ending it
    /// (a `fade` to 0 ends it): it plays on unheard until another volume. Above 1 it is louder
    /// than `SoundPlay::volume` can make it (vanilla cuts that at 1 and only lets it reach further): what
    /// the source's slider and the distance take away is made up for, up to the file's own level
    /// (`AL_MAX_GAIN`). It changes while the game is paused too. False for a
    /// volume that isn't a number at or above 0, for a sound that is already over, and on a server.
    #[access(ClientSetup)]
    fn sound_set_volume(&self, sound: SoundRef, volume: f32) -> bool;
    /// Side: client.
    /// Goes to `at` of the sound's length at the next audio update, 0 its start and 1 its end
    /// (`AL_SAMPLE_OFFSET`). Asked right after the play, the sound begins there, so a long ambience
    /// doesn't open with the same second each time; what a looping one repeats is the whole sound,
    /// from its start. The part is one of its frames, not of its file's bytes. False for a value
    /// outside 0 to 1, for a mod's stream (`play_local_stream`), which has no length, for a sound
    /// that is already over, and on a server.
    #[access(ClientSetup)]
    fn sound_seek(&self, sound: SoundRef, at: f32) -> bool;
    /// Side: client.
    /// Pauses this one sound at the next audio update, or lets it carry on from where it was
    /// (`alSourcePause`, `alSourcePlay`); a paused one is still `SoundState::Playing`, keeps its
    /// channel and its fade waits. Asked with the play, it starts paused. Its source's own pause
    /// (`sound_source_pause`) and the game's hold it too, whatever is asked here. False for a sound that is
    /// already over, and on a server.
    #[access(ClientSetup)]
    fn sound_set_paused(&self, sound: SoundRef, paused: bool) -> bool;
    /// Side: client.
    /// Seconds into its samples the sound is (`AL_SEC_OFFSET`), whatever its pitch; a looping one
    /// counts from 0 again each time round. None before it has started or loaded, once it is over,
    /// for a mod's stream (`play_local_stream`) and on a server.
    #[access(ClientSetup)]
    fn sound_position_secs(&self, sound: SoundRef) -> Option<f32>;
}
