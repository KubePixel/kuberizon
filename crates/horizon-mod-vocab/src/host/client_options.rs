//! Host method declarations; access defaults and game forwarders are generated.
#![allow(unused_variables)]
use crate::*;
/// The client host's methods of the `client_options` area, implemented by the game and reached through [`crate::ClientHost`].
#[horizon_mod_api_macros::host_area]
pub trait ClientOptionsClientHost {
    /// Side: client.
    /// A snapshot of the current input preferences.
    #[access(ClientSetup)]
    fn input_options(&self) -> ClientInputOptions;
    /// Side: client.
    /// A snapshot of the current graphics preferences.
    #[access(ClientSetup)]
    fn graphics_options(&self) -> ClientGraphicsOptions;
    /// Side: client.
    /// The player's Clouds option: a mod that draws the clouds itself
    /// (`EnvironmentEffect::Clouds`) draws none when it is off.
    #[access(ClientSetup)]
    fn cloud_status(&self) -> CloudStatus;
    /// Side: client.
    /// The player's Hide Lightning Flashes option, for people whom flashes harm: a mod that lights
    /// the sky or the clouds with a bolt doesn't while it is on.
    #[access(ClientSetup)]
    fn hide_lightning_flashes(&self) -> bool;
    /// Side: client.
    /// A snapshot of the current GUI and accessibility preferences. Its
    /// `gui_scale` is only the option, where 0 means automatic; read
    /// [`Self::gui_scale`] for the scale the window applies.
    #[access(ClientSetup)]
    fn gui_options(&self) -> ClientGuiOptions;
    /// Side: client.
    /// The GUI scale in effect (`Window.getGuiScale`), at least 1; none on a
    /// server or when no window exists. Vanilla's `Window.calculateScale`
    /// resolves it from the GUI Scale option and the window size: the option is
    /// a maximum (0 = automatic, not a guarantee), and with the Unicode font
    /// forced an odd result is raised by one. This read returns the scale the
    /// window applies, never a separate recomputation. The framebuffer size
    /// stays `native_physical_window_size()`; divide it by this scale, rounding
    /// up, for the GUI-scaled width and height
    /// (`Window.getGuiScaledWidth/Height`).
    #[access(ClientSetup)]
    fn gui_scale(&self) -> Option<u32>;
    /// Side: client.
    /// A snapshot of the current chat preferences.
    #[access(ClientSetup)]
    fn chat_options(&self) -> ClientChatOptions;
    /// Side: client.
    /// A snapshot of the current audio preferences.
    #[access(ClientSetup)]
    fn audio_options(&self) -> ClientAudioOptions;
    /// Side: client.
    /// The live glyph for a vanilla gameplay mapping id such as `key.jump` or `key.attack`.
    /// Uses the last input method and that device's current binding. Returns `None` for unknown or
    /// unbound actions, including actions without a button binding in controller mode.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn input_glyph(&self, action: &str) -> Option<InputGlyph>;
    /// Side: client.
    /// The live keyboard/mouse glyph for `mod_id`'s registered mapping `id`, modifiers included.
    /// Returns `None` for unknown or unbound mappings and in controller mode (registered key
    /// mappings have no controller binding).
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn mod_input_glyph(&self, mod_id: &str, id: &str) -> Option<InputGlyph>;
    /// Side: client.
    /// The glyph for an explicit vanilla physical key or mouse name (`key.keyboard.r`,
    /// `key.mouse.left`, etc.), independent of which device was used last. Unknown names are `None`.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn key_input_glyph(&self, key: &str) -> Option<InputGlyph>;
    /// Side: client.
    /// The glyph for a physical button on this player's controller, using the selected artwork
    /// family. Does not map Nintendo letters to gameplay roles. Returns `None` if no controller
    /// is available or controllers are disabled.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn controller_input_glyph(&self, button: ControllerButton) -> Option<InputGlyph>;
    /// Side: client.
    /// Whether fullbright is on as the player sees it: Horizon's extra that draws the
    /// world at full light, unless the server this window plays on holds it off
    /// (`settings.fullbright_held`: another's server, #3823/#14335). In single player, as a
    /// LAN host and in Replay Studio it is the extra's own switch.
    #[access(ClientSetup)]
    fn fullbright(&self) -> bool;
    /// Side: client.
    /// Turns fullbright on or off, saved with the rest of the settings as the Video
    /// settings' switch does; the next frame draws it. `false`, changing nothing, where
    /// [`Self::fullbright`] is held off by the server.
    #[access(ClientSetup)]
    fn set_fullbright(&mut self, on: bool) -> bool;
    /// Side: client.
    /// Whether block entities of `kind` that stand still are drawn with the chunk (Video
    /// Settings, Block Entities) and not each frame.
    #[access(ClientSetup)]
    fn block_entity_cache(&self, kind: BlockEntityCache) -> bool;
    /// Side: client.
    /// Turns that on or off for `kind`, saved with the rest of the settings as the Video
    /// settings' switch does; the next frame draws it.
    #[access(ClientSetup)]
    fn set_block_entity_cache(&mut self, kind: BlockEntityCache, on: bool);
    /// Side: client.
    /// Sets the Render Distance option to `chunks` (`Options.renderDistance().set`), applied at
    /// once as the Video Settings slider applies it: the world redraws and the server is told
    /// the new view distance. Not saved to `options.txt` (vanilla saves when the options screen
    /// closes); Smooth Join lowers it while a world loads and puts the player's value back.
    /// False, changing nothing, outside 2..=128 chunks (the slider's range) or on a server.
    #[access(ClientSetup)]
    fn set_render_distance(&mut self, chunks: i32) -> bool;
    /// Side: client.
    /// Opens a web page in the player's browser, for a button on a mod's own screen
    /// (`Util.getPlatform().openUri`). It asks first, as a link in chat does: vanilla's
    /// `ConfirmLinkScreen` comes up over the current screen (in place of a mod's own, whose render
    /// hooks wait until the answer brings it back), unless the player turned Prompt on Links off. False, doing nothing, for anything but an `http` or `https` address, with Web
    /// Links off, or on a server.
    #[access(ClientSetup)]
    fn open_link(&mut self, url: &str) -> bool;
    /// Side: client.
    /// Opens one of the calling mod's own config files in the player's editor for it, for an
    /// "Edit manually" button (`Util.getPlatform().openFile`). `file` is a path
    /// [`crate::ConfigFiles`] reads. False, opening nothing, when it does not exist, is not the
    /// mod's, or is no text config: the desktop runs a file by its extension, so only `json`,
    /// `json5`, `jsonc`, `toml`, `cfg`, `conf`, `ini`, `properties`, `yml`, `yaml` and `txt` open.
    /// An offscreen client checks the file and leaves the desktop alone.
    #[access(ClientSetup)]
    fn open_config_file(&mut self, file: &ConfigPath) -> bool;
    /// Side: client.
    /// Shows one of the calling mod's own config folders in the player's file manager, for a
    /// button that asks them to drop files in it (`Util.getPlatform().openPath`). `folder` is a
    /// path [`crate::ConfigFiles`] lists. False, opening nothing, when it does not exist, is not
    /// the mod's or is no folder: write a file into it first. An offscreen client checks the
    /// folder and leaves the desktop alone.
    #[access(ClientSetup)]
    fn open_config_folder(&mut self, folder: &ConfigPath) -> bool;
    /// Side: client.
    /// The Glint Speed accessibility option (`Options.glintSpeed`), 0 to 1, 0.5 unless changed:
    /// the enchantment glint moves by `millis * glint_speed * 8`.
    #[access(ClientSetup)]
    fn glint_speed(&self) -> f32;
    /// Side: client.
    /// The volume option of one sound source, 0 to 1 (`Options.getSoundSourceVolume`): its own
    /// slider's value, not multiplied by the master volume. `SoundSource::Master` is the master
    /// slider's. 0 on a server.
    #[access(ClientSetup)]
    fn source_volume(&self, source: SoundSource) -> f32;
    /// Side: client.
    /// `Options.getBackgroundColor(float)`: the ARGB colour vanilla puts behind text outside the
    /// chat, black at `opacity` unless the player chose text backgrounds everywhere
    /// (`backgroundForChatOnly` off), then at the opacity they chose. `drawStringWithBackdrop` asks
    /// with 0, and draws no backdrop for alpha 0.
    #[access(ClientSetup)]
    fn text_background_color(&self, opacity: f32) -> u32;
}
