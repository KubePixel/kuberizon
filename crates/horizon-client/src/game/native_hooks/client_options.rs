use super::*;
use mod_api::CloudStatus;

/// The setting that keeps block entities of `kind` with the chunk.
fn cache_switch(
    g: &mut horizon_client::graphics::Graphics,
    kind: mod_api::BlockEntityCache,
) -> &mut bool {
    use mod_api::BlockEntityCache as K;
    match kind {
        K::ShulkerBoxes => &mut g.cache_shulker_boxes,
        K::Signs => &mut g.cache_signs,
        K::DecoratedPots => &mut g.cache_decorated_pots,
        K::Bells => &mut g.cache_bells,
        K::Chests => &mut g.cache_chests,
        K::Banners => &mut g.cache_banners,
        K::CopperGolemStatues => &mut g.cache_copper_golem_statues,
    }
}

/// Helpers for native mods, kept as stable as the hook points.
// Native mods use these; nothing in Horizon does.
#[allow(dead_code)]
impl Game<'_> {
    /// A snapshot of the current graphics preferences.
    pub(in crate::game) fn graphics_options(&self) -> ClientGraphicsOptions {
        let s = &self.settings;
        ClientGraphicsOptions {
            fov: s.fov,
            render_distance: s.render_distance,
            simulation_distance: s.simulation_distance,
            brightness: s.gamma,
            max_fps: s.max_fps,
            vsync: s.vsync,
            fullscreen: s.fullscreen,
            view_bobbing: s.view_bobbing,
            smooth_lighting: s.smooth_lighting,
            particles: s.particles,
            entity_distance: s.entity_distance,
            biome_blend: s.biome_blend,
        }
    }
    /// `Options.hideLightningFlash`.
    pub(in crate::game) fn hide_lightning_flashes(&self) -> bool {
        self.settings.file.bool("hideLightningFlashes")
    }
    /// `Options.getCloudStatus`.
    pub(in crate::game) fn cloud_status(&self) -> CloudStatus {
        match self.settings.clouds.as_str() {
            "false" => CloudStatus::Off,
            "fast" => CloudStatus::Fast,
            _ => CloudStatus::Fancy,
        }
    }
    /// `Options.glintSpeed`.
    pub(in crate::game) fn glint_speed(&self) -> f32 {
        self.settings.file.double("glintSpeed") as f32
    }
    /// `Options.getBackgroundColor(float)`.
    pub(in crate::game) fn text_background_color(&self, opacity: f32) -> u32 {
        self.settings.text_background(opacity)
    }
    /// Whether what draws now is a screen's entity (`ClientHost::drawing_on_screen`).
    pub(in crate::game) fn drawing_on_screen(&self) -> bool {
        horizon_client::mobs::cem_anim::is_in_gui()
    }
    /// A snapshot of the current GUI and accessibility preferences.
    pub(in crate::game) fn gui_options(&self) -> ClientGuiOptions {
        gui_options_snapshot(&self.settings)
    }
    /// The GUI scale in effect (`Window.getGuiScale`): the scale the window
    /// applies from the GUI Scale option and its size, at least 1; none on a
    /// server or when no window exists. `gui_options().gui_scale` is only the
    /// option, where 0 means automatic.
    pub(in crate::game) fn gui_scale(&self) -> Option<u32> {
        // The size the renderer applies, as the drawing code reads it: it keeps its previous
        // configuration when the window reports a size it cannot draw at.
        let framebuffer = self
            .window
            .as_ref()
            .and(self.renderer.as_ref())
            .map(|r| [r.config.width, r.config.height]);
        resolved_gui_scale(
            framebuffer,
            self.settings.gui_scale,
            self.settings.force_unicode,
        )
    }
    /// A snapshot of the current chat preferences.
    pub(in crate::game) fn chat_options(&self) -> ClientChatOptions {
        let s = &self.settings;
        ClientChatOptions {
            visibility: s.chat_visibility,
            colors: s.chat_colors,
            links: s.chat_links,
            opacity: s.chat_opacity,
            scale: s.chat_scale,
            width: s.chat_width,
            height_focused: s.chat_height_focused,
            height_unfocused: s.chat_height_unfocused,
            line_spacing: s.chat_line_spacing,
            delay: s.chat_delay,
        }
    }
    /// A snapshot of the current audio preferences.
    pub(in crate::game) fn audio_options(&self) -> ClientAudioOptions {
        ClientAudioOptions {
            master_volume: self.settings.master_volume,
        }
    }
    /// One source's volume option (`Options.getSoundSourceVolume`), the master's apart.
    pub(in crate::game) fn source_volume(&self, source: mod_api::SoundSource) -> f32 {
        if !self.native_window() {
            0.0
        } else if source == mod_api::SoundSource::Master {
            self.settings.master_volume
        } else {
            self.settings.volumes[source.index()]
        }
    }
    /// Whether fullbright is on as the player sees it: the extra's own switch
    /// (`extras.fullbright`), unless this window's server holds it off (`fullbright_held`, a
    /// connection to another's server; #3823, #14335).
    pub(in crate::game) fn fullbright(&self) -> bool {
        self.settings.extras.fullbright && !self.settings.fullbright_held
    }
    /// Turns fullbright on or off and saves it, as the Video settings' switch does; `false`,
    /// changing nothing, where the server holds it off.
    pub(in crate::game) fn set_fullbright(&mut self, on: bool) -> bool {
        if self.settings.fullbright_held {
            return false;
        }
        self.settings.extras.fullbright = on;
        self.settings.save(&Self::options_path());
        true
    }
    /// `ClientHost::block_entity_cache`.
    pub(in crate::game) fn block_entity_cache(&self, kind: mod_api::BlockEntityCache) -> bool {
        *cache_switch(&mut self.settings.horizon.clone(), kind)
    }
    /// `ClientHost::set_block_entity_cache`: the switch set and saved.
    pub(in crate::game) fn set_block_entity_cache(
        &mut self,
        kind: mod_api::BlockEntityCache,
        on: bool,
    ) {
        let switch = cache_switch(&mut self.settings.horizon, kind);
        if *switch != on {
            *switch = on;
            self.settings.save(&Self::options_path());
        }
    }
    /// `ClientHost::set_render_distance`: the option set and applied, not saved.
    pub(in crate::game) fn set_render_distance(&mut self, chunks: i32) -> bool {
        let max = horizon_client::options_file::MAX_RENDER_DISTANCE;
        if self.is_logical_server() || !(2..=max).contains(&chunks) {
            return false;
        }
        if self.settings.render_distance != chunks {
            self.settings.render_distance = chunks;
            self.apply_settings();
        }
        true
    }
    /// `ClientHost::open_link`: the link a chat line's click opens, with its confirmation.
    pub(in crate::game) fn open_link(&mut self, url: &str) -> bool {
        if self.is_logical_server()
            || !self.settings.chat_links
            || !horizon_client::component::untrusted_http_url(url)
        {
            return false;
        }
        self.click_url(url.to_owned());
        true
    }
    /// `ClientHost::open_config_file`: the calling mod's config file in the desktop's editor.
    pub(in crate::game) fn open_config_file(&mut self, file: &mod_api::ConfigPath) -> bool {
        if self.is_logical_server() {
            return false;
        }
        Self::openable_config_file(file).is_some_and(|path| self.open_on_desktop(&path))
    }
    /// `ClientHost::open_config_folder`: the calling mod's config folder in the file manager.
    pub(in crate::game) fn open_config_folder(&mut self, folder: &mod_api::ConfigPath) -> bool {
        if self.is_logical_server() {
            return false;
        }
        Self::openable_config_folder(folder).is_some_and(|path| self.open_on_desktop(&path))
    }
    fn open_on_desktop(&self, path: &std::path::Path) -> bool {
        if self.options.offscreen {
            log::info!("Horizon: {} would open on the desktop", path.display());
            return true;
        }
        horizon_client::desktop::open_path(path)
            .inspect_err(|e| log::warn!("Horizon: could not open {}: {e}", path.display()))
            .is_ok()
    }
}

/// Convert live client settings into the API-owned GUI snapshot.
fn gui_options_snapshot(s: &horizon_client::settings::Settings) -> ClientGuiOptions {
    ClientGuiOptions {
        gui_scale: s.gui_scale,
        attack_indicator: s.attack_indicator,
        main_hand_left: s.main_hand_left,
        reduced_debug_info: s.reduced_debug_info,
        advanced_item_tooltips: s.file.bool("advancedItemTooltips"),
        high_contrast: s.high_contrast,
        show_subtitles: s.show_subtitles,
        notification_display_time: s.notification_display_time,
        text_background_opacity: s.text_background_opacity,
        menu_blur: s.menu_blur,
        dark_mojang_studios_background: s.file.bool("darkMojangStudiosBackground"),
    }
}

/// `Window.getGuiScale` for a framebuffer (`None` without a window): the
/// window's own `GuiSize` resolution, the same one it draws with.
fn resolved_gui_scale(framebuffer: Option<[u32; 2]>, gui_scale: u32, unicode: bool) -> Option<u32> {
    framebuffer.map(|size| horizon_client::window::GuiSize::new(size, gui_scale, unicode).scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gui_snapshot_tracks_advanced_tooltip_toggle() {
        let mut settings = horizon_client::settings::Settings::default();
        for enabled in [false, true, false] {
            settings.file.set(
                "advancedItemTooltips",
                horizon_client::options_file::V::Bool(enabled),
            );
            assert_eq!(
                gui_options_snapshot(&settings).advanced_item_tooltips,
                enabled
            );
        }
    }

    #[test]
    fn gui_snapshot_reads_the_monochrome_logo_option() {
        let mut settings = horizon_client::settings::Settings::default();
        assert!(!gui_options_snapshot(&settings).dark_mojang_studios_background);
        settings.file.set(
            "darkMojangStudiosBackground",
            horizon_client::options_file::V::Bool(true),
        );
        assert!(gui_options_snapshot(&settings).dark_mojang_studios_background);
    }

    /// The literal `Window.calculateScale` outcomes the issue asks for: the
    /// option is a maximum, and the 320x240 floor wins over it.
    #[test]
    fn gui_scale_resolves_the_option_and_the_window() {
        assert_eq!(resolved_gui_scale(Some([1280, 720]), 0, false), Some(3));
        assert_eq!(resolved_gui_scale(Some([1920, 1080]), 0, false), Some(4));
        assert_eq!(resolved_gui_scale(Some([1920, 1080]), 2, false), Some(2));
        assert_eq!(resolved_gui_scale(Some([1280, 720]), 5, false), Some(3));
        assert_eq!(resolved_gui_scale(Some([320, 240]), 0, false), Some(1));
        // The Unicode font raises an odd resolved scale by one.
        assert_eq!(resolved_gui_scale(Some([1920, 1080]), 3, true), Some(4));
    }

    /// A window the renderer did not resize (an undrawable size keeps its previous
    /// configuration) resolves from the renderer's 1280x720, not the window's own
    /// 1920x1080, which alone would give 4.
    #[test]
    fn gui_scale_follows_the_size_the_renderer_applies() {
        assert_eq!(resolved_gui_scale(Some([1280, 720]), 0, false), Some(3));
        assert_eq!(resolved_gui_scale(Some([1920, 1080]), 0, false), Some(4));
    }

    /// `Options.getSoundSourceVolume`: each source's own slider, whatever the master's.
    #[test]
    #[ignore = "daily"]
    fn a_client_mod_reads_each_sources_volume() {
        use mod_api::SoundSource;
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            game.settings.master_volume = 0.5;
            game.settings.volumes[SoundSource::Ambient.index()] = 0.25;
            game.settings.volumes[SoundSource::Weather.index()] = 0.0;
            assert_eq!(game.source_volume(SoundSource::Master), 0.5);
            assert_eq!(game.source_volume(SoundSource::Ambient), 0.25);
            assert_eq!(game.source_volume(SoundSource::Weather), 0.0);
            assert_eq!(game.source_volume(SoundSource::Voice), 1.0);
            game.options.execution_role =
                crate::game::execution_role::ExecutionRole::DedicatedServer;
            assert_eq!(game.source_volume(SoundSource::Ambient), 0.0);
        });
    }

    /// Smooth Join's schedule: 2 while joining, then the player's value; out of the slider's
    /// range is refused.
    #[test]
    #[ignore = "daily"]
    fn a_client_mod_sets_the_render_distance() {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            assert!(game.set_render_distance(2));
            assert_eq!(game.graphics_options().render_distance, 2);
            assert!(game.set_render_distance(12));
            assert_eq!(game.settings.render_distance, 12);
            for refused in [1, 129, -3] {
                assert!(!game.set_render_distance(refused));
            }
            assert_eq!(game.settings.render_distance, 12);
            game.options.execution_role =
                crate::game::execution_role::ExecutionRole::IntegratedServer;
            assert!(!game.set_render_distance(8));
            assert_eq!(game.settings.render_distance, 12);
            // `Options.glintSpeed`: 0.5 until the player moves its slider.
            assert_eq!(game.glint_speed(), 0.5);
            let slider = horizon_client::options_file::V::Double(0.25);
            game.settings.file.set("glintSpeed", slider);
            assert_eq!(game.glint_speed(), 0.25);
        });
    }

    /// A mod's link asks first, as a chat link does; only a web address opens, and nothing with
    /// Web Links off.
    #[test]
    #[ignore = "daily"]
    fn a_client_mods_link_asks_before_the_browser_opens() {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            assert!(game.settings.chat_links && game.settings.chat_links_prompt);
            for refused in ["file:///C:/x.exe", "javascript:alert(1)", "x"] {
                assert!(!game.open_link(refused), "{refused}");
            }
            assert_eq!(game.link_prompt, None);
            assert!(game.open_link("https://example.com/a"));
            assert_eq!(game.link_prompt.as_deref(), Some("https://example.com/a"));
            game.answer_link_prompt(false);
            game.settings.chat_links = false;
            assert!(!game.open_link("https://example.com/a"));
            assert_eq!(game.link_prompt, None);
        });
    }

    /// `ConfirmLinkScreen` replaces a mod's own screen: its render hooks run again after the answer.
    #[test]
    #[ignore = "daily"]
    fn a_mods_screen_is_not_drawn_under_its_links_question() {
        use std::sync::atomic::{AtomicU32, Ordering};
        struct Page(std::sync::Arc<AtomicU32>);
        #[mod_api::__subscriptions]
        impl mod_api::Hooks for Page {
            fn screen_render_post(
                &self,
                _: &dyn mod_api::ClientHost,
                _: &mut mod_api::ScreenRenderPostEvent<'_>,
            ) {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }
        let drawn = std::sync::Arc::new(AtomicU32::new(0));
        let mods = vec![mod_api::ModEntry::new(
            "page",
            Box::new(Page(drawn.clone())),
        )];
        mod_platform::testing::with_mods(mods.into(), || {
            crate::game::native_entity_refs::tests::with_client_game(|game| {
                let frame = |game: &mut crate::game::Game<'_>| {
                    game.hud([1280, 720]);
                    drawn.swap(0, Ordering::Relaxed)
                };
                game.native_mod_screen = Some("page".into());
                game.screen = crate::game::Screen::Mod;
                assert_eq!(frame(game), 1);
                assert!(game.open_link("https://example.com/a"));
                assert_eq!(frame(game), 0);
                game.answer_link_prompt(false);
                assert_eq!(frame(game), 1);
            });
        });
    }

    /// `ConfirmLinkScreen` is a screen like another: `Screen.extractBackground` blurs the world and
    /// the HUD, its chat included, under it, and it replaces the chat screen the link was in.
    #[test]
    #[ignore = "daily"]
    fn a_links_question_blurs_the_world_and_replaces_the_chat() {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            let at = horizon_core::geometry::Vec3::ZERO;
            game.player = Some(horizon_client::motion::PlayerMotion::new(game.motion, at).unwrap());
            game.settings.menu_blur = 5;
            assert_eq!(game.menu_blur(), None);
            // What is drawn sharp, over the blur, of the open screen.
            let sharp = |game: &mut crate::game::Game<'_>| {
                let batch = game.hud_layers([1280, 720]);
                batch.vertices.len() - batch.blur_at as usize
            };
            let bare = sharp(game);
            game.open_chat_method("");
            assert!(sharp(game) > bare, "the chat screen draws over the HUD");
            assert_eq!(game.menu_blur(), None);
            assert!(game.open_link("https://example.com/a"));
            assert_eq!(game.menu_blur(), Some(5.0));
            assert_eq!(sharp(game), bare);
            game.answer_link_prompt(false);
            assert_eq!(game.menu_blur(), None);
            assert!(sharp(game) > bare, "the chat screen is back");
        });
    }

    /// Each kind has its own switch.
    #[test]
    #[ignore = "daily"]
    fn a_mod_turns_the_cache_of_one_kind_of_block_entity() {
        use mod_api::BlockEntityCache as K;
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            let kinds = [
                K::ShulkerBoxes,
                K::Signs,
                K::DecoratedPots,
                K::Bells,
                K::Chests,
                K::Banners,
                K::CopperGolemStatues,
            ];
            let read = |game: &crate::game::Game<'_>| kinds.map(|k| game.block_entity_cache(k));
            for (i, kind) in kinds.into_iter().enumerate() {
                let mut want = read(game);
                want[i] = !want[i];
                game.set_block_entity_cache(kind, want[i]);
                assert_eq!(read(game), want, "{kind:?}");
            }
        });
    }

    #[test]
    fn gui_scale_needs_a_window() {
        assert_eq!(resolved_gui_scale(None, 0, false), None);
        assert_eq!(resolved_gui_scale(None, 4, true), None);
    }
}
