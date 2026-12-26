//! Client mods' own sounds (`play_local_sound`, and their own samples: `play_local_pcm`) and
//! their `SoundRef` handles: what each is doing, stopping, fading and moving it, and the sounds
//! and devices the client has.
use super::Game;
use horizon_client::sound_engine::InstanceId;
use horizon_core::identifier::Identifier;
use mod_api::__private::game::*;
use mod_api::{SoundPlay, SoundRef, SoundSource, SoundState};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

/// The most samples one `play_local_pcm` call plays: ten minutes of mono at 48 kHz (an emote's
/// song at most), five of stereo.
pub(in crate::game) const MAX_PCM_SAMPLES: usize = 48_000 * 60 * 10;

/// What a mod asked of one of its sounds, applied at the next audio update.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Change {
    Stop,
    Fade { volume: f32, ticks: u32 },
    Position([f64; 3]),
    Volume(f32),
    Pitch(f32),
    LowPass([f32; 2]),
    Seek(f32),
    Pause(bool),
}
impl Change {
    /// It ends the sound when applied: a stop, or a fade to 0 at once.
    fn stops(self) -> bool {
        match self {
            Change::Stop => true,
            Change::Fade { volume, ticks } => ticks == 0 && volume <= 0.0,
            Change::Position(_)
            | Change::Volume(_)
            | Change::Pitch(_)
            | Change::LowPass(_)
            | Change::Seek(_)
            | Change::Pause(_) => false,
        }
    }
}

/// What a mod asked of every sound of one source, applied at the next audio update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SourceChange {
    /// `sound_source_pause`: pause (true) or carry on (false).
    Pause(bool),
    /// `sound_source_stop`.
    Stop,
}

/// Client mods' sounds: those asked for since the last audio update, the changes asked of
/// them, and each started one's engine instance by its handle.
pub(super) struct ModSounds {
    /// The last handle given; handles are never reused.
    last: Cell<u64>,
    /// Sounds asked for (`play_local_sound`), with their handle and the ticks each
    /// waits, until the next audio update plays them (`apply_mod_sounds`).
    pub(super) queued: RefCell<Vec<(u64, SoundPlay, u32)>>,
    /// The samples of the queued plays that are a mod's own (`play_local_pcm`), by handle:
    /// interleaved, -1 to 1, their rate, channels and first frame.
    pcm: RefCell<HashMap<u64, (Arc<Vec<f32>>, u32, u16, u64)>>,
    /// The streams of the queued plays that are a mod's streamed audio (`play_local_stream`),
    /// by handle, with their rate and channels.
    streams: RefCell<HashMap<u64, (Arc<dyn mod_api::PcmStream>, u32, u16)>>,
    /// Stops, fades and moves asked for since the last audio update, in order.
    changes: RefCell<Vec<(u64, Change)>>,
    /// Each started sound's engine instance, until the engine lets it go.
    started: HashMap<u64, InstanceId>,
    /// Pauses and stops of whole sources (`SoundSource` indices) asked for since the last
    /// audio update, in order. A level change keeps them: a pause outlasts it.
    sources: RefCell<Vec<(usize, SourceChange)>>,
}
impl Default for ModSounds {
    fn default() -> Self {
        Self {
            last: Cell::new(0),
            queued: RefCell::default(),
            pcm: RefCell::default(),
            streams: RefCell::default(),
            changes: RefCell::default(),
            started: HashMap::new(),
            sources: RefCell::default(),
        }
    }
}
impl ModSounds {
    /// Queues `sound` to start at the next audio update, `after` ticks from then.
    pub(super) fn queue(&self, sound: &SoundPlay, after: u32) -> SoundRef {
        let id = self.last.get() + 1;
        self.last.set(id);
        self.queued.borrow_mut().push((id, sound.clone(), after));
        sound_ref(id)
    }
    /// Queues a mod's own samples to play as `sound` says at the next audio update, as `queue`.
    pub(in crate::game) fn queue_pcm(
        &self,
        sound: &SoundPlay,
        samples: Vec<f32>,
        rate: u32,
        channels: u16,
        start: u64,
        after: u32,
    ) -> SoundRef {
        let handle = self.queue(sound, after);
        let id = handle.fields().id;
        self.pcm
            .borrow_mut()
            .insert(id, (Arc::new(samples), rate, channels, start));
        handle
    }
    /// Queues a mod's streamed audio to play as `sound` says at the next audio update, as `queue`.
    pub(in crate::game) fn queue_stream(
        &self,
        sound: &SoundPlay,
        stream: Arc<dyn mod_api::PcmStream>,
        rate: u32,
        channels: u16,
        after: u32,
    ) -> SoundRef {
        let handle = self.queue(sound, after);
        let id = handle.fields().id;
        self.streams
            .borrow_mut()
            .insert(id, (stream, rate, channels));
        handle
    }
    /// Forgets every mod sound: the queued plays, the changes asked of them and the started
    /// ones' instances, as a level change stops every sound. Their handles read `Stopped`;
    /// handles are still never reused.
    pub(super) fn clear(&mut self) {
        self.queued.get_mut().clear();
        self.pcm.get_mut().clear();
        self.streams.get_mut().clear();
        self.changes.get_mut().clear();
        self.started.clear();
    }
}

impl Game<'_> {
    /// Plays the sounds client mods asked for since the last update, then applies their stops
    /// and fades, and forgets the instances the engine let go. A play stopped (or faded to 0 at
    /// once) before this update never reaches the engine. Pauses and stops of whole sources
    /// apply first: a sound asked for with them starts after the stop, and on a paused source
    /// it starts paused or not at all (`SoundEngine::pause_source`). What is asked of a sound
    /// with its play is there from its first sample. Called from the audio
    /// update (`tick_sound_engine`), before the engine's own tick.
    pub(super) fn apply_mod_sounds(&mut self) {
        for (source, change) in self.mod_sounds.sources.get_mut().drain(..) {
            match change {
                SourceChange::Pause(paused) => self.audio.pause_source(source, paused),
                SourceChange::Stop => self.audio.stop_sounds(None, Some(source)),
            }
        }
        let sounds = &mut self.mod_sounds;
        let stopped: Vec<u64> = sounds
            .changes
            .get_mut()
            .iter()
            .filter(|(_, change)| change.stops())
            .map(|&(id, _)| id)
            .collect();
        let mut starting = Vec::new();
        for (id, sound, after) in sounds.queued.get_mut().drain(..) {
            let pcm = sounds.pcm.get_mut().remove(&id);
            let stream = sounds.streams.get_mut().remove(&id);
            if stopped.contains(&id) {
                continue;
            }
            let instance = match (stream, pcm) {
                (Some((stream, rate, channels)), _) => {
                    self.audio.add_mod_stream(&sound, stream, rate, channels)
                }
                (None, Some((samples, rate, channels, start))) => {
                    log::debug!(
                        "Horizon: a client mod plays {} samples at {rate} Hz ({}), from frame {start}",
                        samples.len(),
                        sound.identifier
                    );
                    self.audio
                        .add_mod_pcm(&sound, samples, rate, channels, start)
                }
                (None, None) => self.audio.add_mod_sound(&sound),
            };
            self.audio.own_mod_sound(instance, id);
            sounds.started.insert(id, instance);
            starting.push((instance, after));
        }
        for (id, change) in sounds.changes.get_mut().drain(..) {
            let Some(&instance) = sounds.started.get(&id) else {
                continue;
            };
            match change {
                Change::Stop => self.audio.stop_mod_sound(instance),
                Change::Fade { volume, ticks } => {
                    self.audio.fade_mod_sound(instance, volume, ticks)
                }
                Change::Position(at) => self.audio.move_mod_sound(instance, at),
                Change::Volume(volume) => self.audio.set_mod_sound_volume(instance, volume),
                Change::Pitch(pitch) => self.audio.set_mod_sound_pitch(instance, pitch),
                Change::Seek(at) => self.audio.seek_mod_sound(instance, at),
                Change::Pause(paused) => self.audio.pause_mod_sound(instance, paused),
                Change::LowPass(low_pass) => self.audio.set_mod_sound_low_pass(instance, low_pass),
            }
            if change.stops() {
                sounds.started.remove(&id);
            }
        }
        for (instance, after) in starting {
            self.audio.start_mod_sound(instance, after);
        }
        let audio = &self.audio;
        sounds
            .started
            .retain(|_, instance| audio.mod_sound_state(*instance) != SoundState::Stopped);
    }
    /// For a client mod: where its sound is. A stop or a fade to 0 at once asked since the last
    /// audio update already reads `Stopped`. None on a server.
    pub(super) fn sound_state(&self, sound: SoundRef) -> Option<SoundState> {
        if !self.native_window() {
            return None;
        }
        let id = sound.fields().id;
        let sounds = &self.mod_sounds;
        if sounds
            .changes
            .borrow()
            .iter()
            .any(|&(changed, change)| changed == id && change.stops())
        {
            return Some(SoundState::Stopped);
        }
        if sounds
            .queued
            .borrow()
            .iter()
            .any(|(queued, ..)| *queued == id)
        {
            return Some(SoundState::Waiting);
        }
        Some(
            sounds
                .started
                .get(&id)
                .map_or(SoundState::Stopped, |&instance| {
                    self.audio.mod_sound_state(instance)
                }),
        )
    }
    /// For a client mod: stops its sound for good at the next audio update. A waiting sound
    /// never starts and a looping one never repeats. False, changing nothing, for a sound that
    /// is already over, and on a server.
    pub(super) fn sound_stop(&self, sound: SoundRef) -> bool {
        self.change_mod_sound(sound, Change::Stop)
    }
    /// For a client mod: from the next audio update, its sound's volume moves to `volume` (at
    /// or above 0, as `SoundPlay`'s) in equal steps over the next `ticks` unpaused ticks it plays,
    /// or at once for 0. While the game is paused the fade waits, as vanilla's tickable sounds do
    /// (`SoundEngine.tick(paused)`), and an interface or music sound keeps playing at its volume
    /// (`pauseAllExcept(MUSIC, UI)`). A fade to 0 stops it when the fade ends, as
    /// `LoopSoundInstance.fadeOut` does;
    /// a fade up from a `SoundPlay` at volume 0 fades it in. A later fade replaces one in
    /// progress. False, changing nothing, for a volume that isn't a number at or above 0, a sound
    /// that is already over, and on a server.
    pub(super) fn sound_fade(&self, sound: SoundRef, volume: f32, ticks: u32) -> bool {
        if !volume.is_finite() || volume < 0.0 {
            return false;
        }
        self.change_mod_sound(sound, Change::Fade { volume, ticks })
    }
    /// For a client mod: from the next audio update, its sound plays at `position`, as a sound
    /// following its entity moves (a relative sound's is an offset from the listener). False,
    /// changing nothing, for a position that isn't finite, a sound that is already over, and on
    /// a server.
    pub(super) fn sound_set_position(&self, sound: SoundRef, position: [f64; 3]) -> bool {
        if !position
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 30_000_000.0)
        {
            return false;
        }
        self.change_mod_sound(sound, Change::Position(position))
    }
    /// For a client mod: from the next audio update, its sound plays at `volume` (at or above 0),
    /// at once, in the place of a fade in progress. 0 silences it and doesn't end it, and above 1
    /// it is louder than its file. False, changing nothing, for a volume that isn't a number at or
    /// above 0, a sound that is already over, and on a server.
    pub(super) fn sound_set_volume(&self, sound: SoundRef, volume: f32) -> bool {
        volume.is_finite() && volume >= 0.0 && self.change_mod_sound(sound, Change::Volume(volume))
    }
    /// For a client mod: from the next audio update, its sound plays at `pitch` (above 0). False,
    /// changing nothing, for a pitch that isn't a number above 0, a sound that is already over,
    /// and on a server.
    pub(super) fn sound_set_pitch(&self, sound: SoundRef, pitch: f32) -> bool {
        if !(pitch.is_finite() && pitch > 0.0) {
            return false;
        }
        self.change_mod_sound(sound, Change::Pitch(pitch))
    }
    /// For a client mod: from the next audio update, its sound goes through a low-pass, `gain` of
    /// all of it and `gain_hf` of its treble, each 0 to 1. False, changing nothing, for a value
    /// outside that, a sound that is already over, and on a server.
    pub(super) fn sound_set_low_pass(&self, sound: SoundRef, gain: f32, gain_hf: f32) -> bool {
        [gain, gain_hf].iter().all(|g| (0.0..=1.0).contains(g))
            && self.change_mod_sound(sound, Change::LowPass([gain, gain_hf]))
    }
    /// For a client mod: at the next audio update, its sound goes to `at` (0 to 1) of its length,
    /// or begins there if it hasn't started. False, changing nothing, for a value outside that, a
    /// mod's stream, a sound that is already over, and on a server.
    pub(super) fn sound_seek(&self, sound: SoundRef, at: f32) -> bool {
        (0.0..=1.0).contains(&at)
            && !self.is_mod_stream(sound)
            && self.change_mod_sound(sound, Change::Seek(at))
    }
    /// For a client mod: at the next audio update, its sound pauses or carries on from where it
    /// was. False, changing nothing, for a sound that is already over, and on a server.
    pub(super) fn sound_set_paused(&self, sound: SoundRef, paused: bool) -> bool {
        self.change_mod_sound(sound, Change::Pause(paused))
    }
    /// For a client mod: how many seconds into its samples its sound is. None before it has
    /// started, once it is over, for a mod's stream and on a server.
    pub(super) fn sound_position_secs(&self, sound: SoundRef) -> Option<f32> {
        if self.sound_state(sound)? != SoundState::Playing {
            return None;
        }
        let instance = self.mod_sounds.started.get(&sound.fields().id)?;
        self.audio.mod_sound_position(*instance)
    }
    /// Whether a mod's sound plays the mod's own stream (`play_local_stream`).
    fn is_mod_stream(&self, sound: SoundRef) -> bool {
        let id = sound.fields().id;
        self.mod_sounds.streams.borrow().contains_key(&id)
            || self
                .mod_sounds
                .started
                .get(&id)
                .is_some_and(|&instance| self.audio.is_mod_stream(instance))
    }
    fn change_mod_sound(&self, sound: SoundRef, change: Change) -> bool {
        match self.sound_state(sound) {
            Some(SoundState::Waiting | SoundState::Playing) => {
                let id = sound.fields().id;
                self.mod_sounds.changes.borrow_mut().push((id, change));
                true
            }
            _ => false,
        }
    }
    /// For a client mod: from the next audio update, every sound of `source` pauses (`paused`)
    /// or carries on. The pause is the client's, shared by every mod, so any mod's carry-on ends
    /// it; the game's own pause and resume leave a paused source paused, and so does a level
    /// change. A streamed or looping sound of it that starts meanwhile, and any sound of music,
    /// starts paused and keeps its channel, so paused music keeps its track and the music
    /// manager starts no other (`MusicManager.tick` waits while its track `isActive`); any
    /// other doesn't start, a mod's one-shot too, so held sounds can't use up the channels.
    /// Carried on, each plays from where it was, one that started paused from its start. Only
    /// the sounds played on that very source: `Master` is the sounds played on master, not every
    /// sound. False on a server.
    pub(super) fn sound_source_pause(&self, source: SoundSource, paused: bool) -> bool {
        self.change_sound_source(source, SourceChange::Pause(paused))
    }
    /// For a client mod: at the next audio update, every sound of `source` playing stops, a
    /// paused one too, as a stop-sound packet naming only the source stops them
    /// (`SoundEngine.stop(null, source)`). A sound still waiting out a delay isn't playing yet
    /// and is left. Stopping `Music` skips the track: the music manager waits its delay and
    /// starts the next, as after `/stopsound`. False on a server.
    pub(super) fn sound_source_stop(&self, source: SoundSource) -> bool {
        self.change_sound_source(source, SourceChange::Stop)
    }
    fn change_sound_source(&self, source: SoundSource, change: SourceChange) -> bool {
        if !self.native_window() {
            return false;
        }
        let source = source.index();
        self.mod_sounds.sources.borrow_mut().push((source, change));
        true
    }
    /// For a client mod: every sound event the client's resources have
    /// (`SoundManager.getAvailableSounds`), sorted. It builds a new list each call: ask from
    /// setup or a settings screen, not every frame. Empty on a server.
    pub(super) fn sound_events(&self) -> Vec<Identifier> {
        if !self.native_window() {
            return Vec::new();
        }
        self.audio
            .event_names()
            .iter()
            .filter_map(|name| Identifier::parse(name).ok())
            .collect()
    }
    /// For a client mod: the output devices sound can play on, by name
    /// (`SoundEngine.getAvailableSoundDevices`). Listing them probes every device (tens of
    /// milliseconds on some systems): ask from a settings screen, not every frame. Empty on a
    /// server and where sound is off.
    pub(super) fn audio_devices(&self) -> Vec<String> {
        if !self.native_window() {
            return Vec::new();
        }
        horizon_client::audio::output_devices()
    }
    /// For a client mod: the output device the options ask for (`Options.soundDevice`), empty
    /// for the system's default. The sound plays on the default when that one can't be opened.
    /// Changing it keeps every mod sound playing, with its handle. Empty on a server.
    pub(super) fn audio_device(&self) -> String {
        if !self.native_window() {
            return String::new();
        }
        self.audio.device().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use horizon_core::identifier::Identifier;
    use mod_api::__private::game::{Fields, sound_ref};
    use mod_api::{
        ClientHost, Flow, Hooks, ModEntry, RenderGuiPreEvent, SoundPlay, SoundRef, SoundState,
    };
    use mod_platform::testing::with_mods;
    use std::sync::{Arc, Mutex};

    /// From a screen hook's read-only host: starts two sounds, stops one and fades the other,
    /// keeping their handles.
    struct Player(Arc<Mutex<Vec<SoundRef>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Player {
        fn render_gui_pre(&self, host: &dyn ClientHost, _: &mut RenderGuiPreEvent) -> Flow {
            let click = SoundPlay::ui("minecraft:ui.button.click");
            let stopped = host.play_local_sound(&click, 40).unwrap();
            let faded = host.play_local_sound(&click.clone().looping(0), 0).unwrap();
            assert_eq!(stopped.state(host), Some(SoundState::Waiting), "queued");
            assert!(stopped.stop(host));
            assert_eq!(
                stopped.state(host),
                Some(SoundState::Stopped),
                "a stop reads at once"
            );
            assert!(!stopped.stop(host), "already over");
            assert!(!stopped.fade(host, 0.5, 10), "already over");
            assert!(!faded.fade(host, f32::NAN, 10));
            assert!(!faded.fade(host, -1.0, 10));
            assert!(faded.fade(host, 0.0, 20));
            assert_eq!(
                faded.state(host),
                Some(SoundState::Waiting),
                "fading out, not over"
            );
            assert!(
                host.play_local_sound(&SoundPlay::ui("not an id"), 0)
                    .is_none()
            );
            let _ = (
                host.sound_events(),
                host.audio_devices(),
                host.audio_device(),
            );
            self.0.lock().unwrap().extend([stopped, faded]);
            Flow::Continue
        }
    }

    /// `SoundRef`: a handle per play, its state, stop and fade asked from any client hook and
    /// applied at the next audio update; a stopped play never starts. Unknown handles and a
    /// server read as over or none.
    #[test]
    #[ignore = "daily"]
    fn a_client_mod_follows_stops_and_fades_its_own_sounds() {
        let kept = Arc::new(Mutex::new(Vec::new()));
        let mods: mod_api::Mods =
            vec![ModEntry::new("player", Box::new(Player(Arc::clone(&kept))))].into();
        with_mods(mods, || {
            super::super::native_entity_refs::tests::with_client_game(|game| {
                game.native_render_gui_pre(&mut false);
                let [stopped, faded] = kept.lock().unwrap()[..] else {
                    panic!("two handles");
                };
                assert_ne!(stopped, faded, "a handle per play");
                game.tick_sound_engine();
                assert!(game.mod_sounds.queued.borrow().is_empty());
                assert_eq!(game.sound_state(stopped), Some(SoundState::Stopped));
                assert!(
                    !game.mod_sounds.started.contains_key(&stopped.fields().id),
                    "a stop lets the play go"
                );
                // Without an output device (a test machine) the engine starts nothing, so the
                // faded loop is over here; with one it plays until its fade ends.
                assert_ne!(game.sound_state(faded), Some(SoundState::Waiting));
                // Every event the engine has, none dropped (prepared test resources may have
                // no sounds at all).
                let names = game.audio.event_names();
                let events = game.sound_events();
                assert_eq!(events.len(), names.len());
                assert!(
                    names
                        .iter()
                        .all(|name| events.contains(&Identifier::parse(name).unwrap()))
                );
                // A handle no play has, and a server.
                let unknown = sound_ref(999_999);
                assert_eq!(game.sound_state(unknown), Some(SoundState::Stopped));
                assert!(!game.sound_stop(unknown));
                game.options.execution_role =
                    super::super::execution_role::ExecutionRole::DedicatedServer;
                assert_eq!(game.sound_state(faded), None);
                assert!(
                    game.play_local_sound(&SoundPlay::ui("minecraft:ui.button.click"), 0)
                        .is_none()
                );
                assert!(game.sound_events().is_empty());
            });
        });
    }

    /// A play stopped before the audio update never reaches the engine, and a level change
    /// drops the plays still queued: their handles read `Stopped`, nothing plays later, and
    /// handles are still never reused.
    #[test]
    #[ignore = "daily"]
    fn stopped_and_level_cleared_plays_never_reach_the_engine() {
        super::super::native_entity_refs::tests::with_client_game(|game| {
            game.audio.heard.clear();
            let harp = "minecraft:block.note_block.harp";
            let bell = "minecraft:block.note_block.bell";
            let stopped = game.play_local_sound(&SoundPlay::ui(harp), 0).unwrap();
            assert!(game.sound_stop(stopped));
            game.tick_sound_engine();
            assert!(
                !game.audio.heard.contains_key(harp),
                "stopped before the update"
            );
            assert_eq!(game.sound_state(stopped), Some(SoundState::Stopped));

            let queued = game.play_local_sound(&SoundPlay::ui(bell), 20).unwrap();
            assert_eq!(game.sound_state(queued), Some(SoundState::Waiting));
            game.stop_sounds_for_new_level();
            assert_eq!(game.sound_state(queued), Some(SoundState::Stopped));
            assert!(!game.sound_stop(queued), "already over");
            game.tick_sound_engine();
            assert!(
                !game.audio.heard.contains_key(bell),
                "cleared with the level"
            );

            let next = game.play_local_sound(&SoundPlay::ui(harp), 0).unwrap();
            assert!(next != stopped && next != queued, "a new handle");
        });
    }

    /// A client mod's stream (`play_local_stream`) is refused looping, out of range and on a
    /// server; one stopped before the audio update never reaches the engine, and the game lets
    /// the stream go unread.
    #[test]
    #[ignore = "daily"]
    fn a_client_mod_stream_is_checked_and_a_stopped_one_is_let_go_unread() {
        use std::sync::atomic::{AtomicU32, Ordering};
        struct Count(AtomicU32);
        impl mod_api::PcmStream for Count {
            fn read(&self, frames: u32) -> Vec<i16> {
                self.0.fetch_add(1, Ordering::Relaxed);
                vec![0; frames as usize]
            }
        }
        super::super::native_entity_refs::tests::with_client_game(|game| {
            let stream = Arc::new(Count(AtomicU32::new(0)));
            let drone = SoundPlay::ui("mymod:drone");
            let play = |play: &SoundPlay, rate, channels| {
                game.play_local_stream(play, stream.clone(), rate, channels, 0)
            };
            assert!(play(&drone.clone().looping(0), 48_000, 1).is_none());
            assert!(play(&drone, 7_999, 1).is_none());
            assert!(play(&drone, 48_000, 3).is_none());
            let handle = play(&drone, 48_000, 2).unwrap();
            assert!(!game.sound_seek(handle, 0.5), "a stream has no length");
            assert_eq!(game.sound_state(handle), Some(SoundState::Waiting));
            assert!(game.sound_stop(handle));
            game.tick_sound_engine();
            assert_eq!(game.sound_state(handle), Some(SoundState::Stopped));
            assert_eq!(stream.0.load(Ordering::Relaxed), 0, "never read");
            assert_eq!(Arc::strong_count(&stream), 1, "let go");
            game.options.execution_role =
                super::super::execution_role::ExecutionRole::DedicatedServer;
            assert!(
                game.play_local_stream(&drone, stream.clone(), 48_000, 1, 0)
                    .is_none()
            );
        });
    }

    /// What a client mod asks of its sound with the play is there when the engine starts it, and
    /// values out of range, a sound that is over and a server are refused.
    #[test]
    #[ignore = "daily"]
    fn a_client_mods_sound_starts_as_it_was_asked_to() {
        super::super::native_entity_refs::tests::with_client_game(|game| {
            // No output, but an engine that starts what it is given and a mixer that loads it.
            game.audio.engine.loaded = true;
            game.audio.backend_live_for_bench();
            let tone = SoundPlay::ui("mymod:tone").looping(0);
            let sound = game
                .play_local_pcm(&tone, &[1000; 4800], 48_000, 1, 0, 0)
                .unwrap();
            for [gain, gain_hf] in [[-0.1, 1.0], [1.0, 1.1], [f32::NAN, 1.0]] {
                assert!(!game.sound_set_low_pass(sound, gain, gain_hf));
            }
            assert!(game.sound_set_low_pass(sound, 0.5, 0.25));
            assert!(!game.sound_set_volume(sound, -0.1));
            assert!(!game.sound_set_volume(sound, f32::INFINITY));
            assert!(game.sound_set_volume(sound, 2.5));
            assert_eq!(game.sound_position_secs(sound), None, "not started");
            assert!(!game.sound_seek(sound, 1.1));
            assert!(game.sound_seek(sound, 0.75));
            game.tick_sound_engine();
            let id = game.mod_sounds.started[&sound.fields().id];
            let instance = game.audio.engine.instance(id).unwrap();
            assert_eq!(instance.low_pass, Some([0.5, 0.25]));
            assert_eq!(instance.volume, 2.5);
            assert_eq!(game.sound_state(sound), Some(SoundState::Playing));
            // Three quarters of 0.1 s.
            let at = game.sound_position_secs(sound).unwrap();
            assert!((at - 0.075).abs() < 1e-6, "{at}");
            assert!(game.sound_set_paused(sound, true));
            game.tick_sound_engine();
            assert!(game.audio.engine.instance(id).unwrap().paused);

            assert!(game.sound_stop(sound));
            game.tick_sound_engine();
            assert!(!game.sound_set_low_pass(sound, 1.0, 1.0), "over");

            let mut reverb = mod_api::SoundReverb::default();
            assert!(game.set_reverb(Some(reverb)));
            reverb.decay_time = 21.0;
            assert!(!game.set_reverb(Some(reverb)));
            assert!(game.set_reverb(None));
            reverb.decay_time = 1.0;
            game.options.execution_role =
                super::super::execution_role::ExecutionRole::DedicatedServer;
            assert!(!game.set_reverb(Some(reverb)));
        });
    }

    /// A client mod's pause and stop of a whole source apply at the next audio update; the
    /// pause outlasts a level change until the mod carries the source on, and a server refuses
    /// both.
    #[test]
    #[ignore = "daily"]
    fn a_client_mod_pauses_and_stops_a_sound_source() {
        use horizon_client::sound_engine::MUSIC;
        use mod_api::SoundSource;
        super::super::native_entity_refs::tests::with_client_game(|game| {
            assert!(game.sound_source_pause(SoundSource::Music, true));
            assert!(!game.audio.engine.source_paused(MUSIC), "at the update");
            game.tick_sound_engine();
            assert!(game.audio.engine.source_paused(MUSIC));
            game.stop_sounds_for_new_level();
            game.tick_sound_engine();
            assert!(
                game.audio.engine.source_paused(MUSIC),
                "a new level keeps it"
            );
            assert!(game.sound_source_pause(SoundSource::Music, false));
            game.tick_sound_engine();
            assert!(!game.audio.engine.source_paused(MUSIC));

            game.audio.stopped.clear();
            assert!(game.sound_source_stop(SoundSource::Records));
            assert!(game.audio.stopped.is_empty(), "at the update");
            game.tick_sound_engine();
            assert_eq!(game.audio.stopped.get("record *"), Some(&1));

            game.options.execution_role =
                super::super::execution_role::ExecutionRole::DedicatedServer;
            assert!(!game.sound_source_pause(SoundSource::Music, true));
            assert!(!game.sound_source_stop(SoundSource::Music));
        });
    }
}
