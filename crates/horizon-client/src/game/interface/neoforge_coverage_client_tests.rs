#![cfg(test)]
//! Behaviour tests for the client-rendering hooks that had none (the package
//! `docs/design/mod-api/test-packages/client-rendering.md`): a test mod listens through the real
//! route, the engine runs its own code path without a renderer, and each test asserts what the
//! engine did with the answer (the chat it sent, the depth it asked the device for, the pose it
//! drew with), not that a listener ran.
use crate::game::Game;
use crate::game::native_entity_refs::tests::{with_client_game, with_game};
use crate::game::execution_role::ExecutionRole;
use horizon_protocol::{
    connection::ConnReader,
    packets::play::{self, Clientbound, Serverbound},
};
use mod_api::{
    ClientHost, ConfigureMainRenderTargetEvent, Flow, Hooks, MainTargetRequest, ModEntry,
    RegistrationContext, ShaderParamsEvent,
};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

const OVERWORLD: &str = "minecraft:overworld";

/// The chat line the client sent to the server, if one arrived within the read timeout.
fn sent_chat(reader: &mut ConnReader) -> Option<String> {
    let (id, bytes) = reader.recv().ok()?;
    match Serverbound::decode(id, &bytes).ok()? {
        Serverbound::Chat(chat) => Some(chat.message),
        _ => None,
    }
}

/// `ClientChatEvent`: a mod's rewrite is the message the server receives, and a cancelled
/// message is never sent. Without a mod the typed text goes out as it is.
#[test]
#[ignore = "daily"]
fn a_mod_rewrites_or_cancels_the_chat_the_server_receives() {
    struct Censor;
    #[mod_api::__subscriptions]
    impl Hooks for Censor {
        fn client_chat(
            &self,
            _: &mut dyn ClientHost,
            event: &mut mod_api::ClientChatEvent<'_>,
        ) -> Flow {
            match event.original_message {
                "rewrite" => {
                    *event.message = "rewritten".to_owned();
                    Flow::Continue
                }
                "cancel" => Flow::Cancel,
                _ => Flow::Continue,
            }
        }
    }
    let mods: mod_api::Mods = vec![ModEntry::new("censor", Box::new(Censor))].into();
    mod_platform::testing::with_mods(mods, || {
        with_game(|game| {
            let (mut reader, _writer) = crate::game::remote::tests::connect_menu_test(game);
            reader
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            while reader.recv().is_ok() {}
            game.settings.chat_visibility = 0;

            game.send_chat_from_screen("hello");
            assert_eq!(sent_chat(&mut reader).as_deref(), Some("hello"));

            game.send_chat_from_screen("rewrite");
            assert_eq!(sent_chat(&mut reader).as_deref(), Some("rewritten"));

            game.send_chat_from_screen("cancel");
            assert!(
                reader.recv().unwrap_err().is_timed_out(),
                "a cancelled chat line sends nothing to the server"
            );
        });
    });
}

/// `ConfigureMainRenderTargetEvent`: a mod's stencil request reaches the main target's depth
/// choice, so the device is asked for the depth-stencil format; with no request the target keeps
/// vanilla's plain depth. The registry is process-wide, so each case runs in its own process.
#[test]
#[ignore = "daily"]
fn a_mod_asks_for_the_stencil_and_the_main_target_asks_the_device_for_it() {
    crate::game::in_own_process(
        "game::neoforge_coverage_client_tests::a_mod_asks_for_the_stencil_and_the_main_target_asks_the_device_for_it",
        || {
            struct Stencil;
            #[mod_api::__subscriptions]
            impl Hooks for Stencil {
                fn configure_main_render_target(
                    &self,
                    _: &RegistrationContext,
                    event: &mut ConfigureMainRenderTargetEvent<'_>,
                ) {
                    event.requests.push(MainTargetRequest::Stencil);
                }
            }
            let mods: mod_api::Mods = vec![ModEntry::new("stencil", Box::new(Stencil))].into();
            mod_platform::testing::with_mods(mods, || {
                crate::game::mods::register_main_target(ExecutionRole::Client);
            });
            assert!(horizon_client_render::main_target::stencil_requested());
            let adapter = wgpu::Features::all();
            assert!(
                horizon_client_render::main_target::wanted_features(adapter)
                    .contains(wgpu::Features::DEPTH32FLOAT_STENCIL8),
                "the device is asked for the stencil format"
            );
            assert_eq!(
                horizon_client_render::main_target::depth_format(
                    horizon_client_render::main_target::stencil_requested(),
                    adapter,
                ),
                horizon_client_render::main_target::STENCIL_DEPTH,
            );
        },
    );
}

#[test]
#[ignore = "daily"]
fn without_a_mod_the_main_target_keeps_vanilla_depth() {
    crate::game::in_own_process(
        "game::neoforge_coverage_client_tests::without_a_mod_the_main_target_keeps_vanilla_depth",
        || {
            mod_platform::testing::with_mods(Vec::<ModEntry>::new().into(), || {
                crate::game::mods::register_main_target(ExecutionRole::Client);
            });
            assert!(!horizon_client_render::main_target::stencil_requested());
            assert_eq!(
                horizon_client_render::main_target::wanted_features(wgpu::Features::all()),
                wgpu::Features::empty(),
            );
        },
    );
}

/// `shader_params`: the engine hands the frame's values to the pack with `partial` as the mod
/// saw it, and a non-finite value reads as 0. Slots nobody wrote stay 0.
#[test]
#[ignore = "daily"]
fn a_mod_fills_the_shader_pack_slots_and_non_finite_values_read_as_zero() {
    struct Params;
    #[mod_api::__subscriptions]
    impl Hooks for Params {
        fn shader_params(&self, _: &dyn ClientHost, event: &mut ShaderParamsEvent<'_>) {
            event.params[0] = [event.partial, 2.0, 3.0, 4.0];
            event.params[7] = [f32::NAN, 5.0, f32::INFINITY, 6.0];
        }
    }
    let mods: mod_api::Mods = vec![ModEntry::new("params", Box::new(Params))].into();
    mod_platform::testing::with_mods(mods, || {
        with_game(|game| {
            let params = game.native_shader_params_now(0.25);
            assert_eq!(params[0], [0.25, 2.0, 3.0, 4.0]);
            assert_eq!(params[7], [0.0, 5.0, 0.0, 6.0]);
            assert_eq!(params[1], [0.0; 4]);
        });
    });
}

/// A play login from the server, as the connected test client receives it.
fn login(game: &mut Game<'_>, player_id: i32) {
    game.handle_packet(Clientbound::Login(play::Login {
        player_id,
        hardcore: false,
        levels: vec![OVERWORLD.into()],
        max_players: 1,
        chunk_radius: 8,
        simulation_distance: 8,
        reduced_debug_info: false,
        show_death_screen: true,
        limited_crafting: false,
        spawn: spawn_info(OVERWORLD, 0),
        online_mode: false,
        enforces_secure_chat: false,
    }))
    .unwrap();
}

fn spawn_info(dimension: &str, game_type: i32) -> play::SpawnInfo {
    play::SpawnInfo {
        dimension_type: 0,
        dimension: dimension.to_owned(),
        seed: 0,
        game_type,
        previous_game_type: None,
        debug: false,
        flat: true,
        last_death: None,
        portal_cooldown: 0,
        sea_level: 63,
    }
}

/// `ClientPlayerNetworkEvent.LoggingIn`: the login the client accepted carries the server's
/// entity id and the local profile, and the level is already entered when mods hear it.
#[test]
#[ignore = "daily"]
fn a_mod_hears_the_client_log_in_with_its_entity_and_profile_once() {
    let heard = Heard::default();
    let mods: mod_api::Mods = vec![ModEntry::new("login", Box::new(Logins(heard.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            crate::game::remote::tests::connect_menu_test(game);
            // The profile comes from the join event the connection thread sends, not from the
            // menu handshake the test skips.
            game.remote.as_mut().unwrap().profile = 42;
            login(game, 7);
            assert_eq!(game.remote.as_ref().unwrap().entity_id, 7);
            assert_eq!(*heard.0.lock().unwrap(), ["login 7 42".to_owned()]);
        });
    });
}

/// Records what each client lifecycle hook was told, in order.
#[derive(Clone, Default)]
struct Heard(Arc<Mutex<Vec<String>>>);

struct Logins(Heard);
#[mod_api::__subscriptions]
impl Hooks for Logins {
    fn client_player_logging_in(
        &self,
        _: &mut dyn ClientHost,
        event: &mut mod_api::ClientPlayerLoggingInEvent,
    ) {
        self.0.0.lock().unwrap().push(format!("login {} {}", event.player_id, event.uuid));
    }
}

/// A client in a level with a local player (entity 7, profile 42), connected through the menu
/// handshake; the profile is set the way the join event sets it.
fn joined_client(game: &mut Game<'_>) {
    crate::game::remote::tests::connect_menu_test(game);
    game.remote.as_mut().unwrap().profile = 42;
    login(game, 7);
    // A teleport places the local player in the level.
    position(game);
}

fn position(game: &mut Game<'_>) {
    game.handle_packet(Clientbound::PlayerPosition(play::PlayerPosition {
        teleport: 1,
        position: [0.5, 65.0, 0.5],
        delta: [0.0; 3],
        yaw: 0.0,
        pitch: 0.0,
        relatives: 0,
    }))
    .unwrap();
}

/// `ClientPlayerNetworkEvent.Clone`: a respawn replaces the local player; the hook hears the old
/// and new entity ids, the profile, whether the player died and whether the dimension changed.
#[test]
#[ignore = "daily"]
fn a_mod_hears_the_respawn_replace_the_local_player_with_its_death_and_dimension() {
    struct Clones(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Clones {
        fn client_player_clone(
            &self,
            _: &mut dyn ClientHost,
            event: &mut mod_api::ClientPlayerCloneEvent,
        ) {
            self.0.0.lock().unwrap().push(format!(
                "clone {} {} {} {} {}",
                event.old_id, event.new_id, event.uuid, event.died, event.dimension_changed
            ));
        }
    }
    let heard = Heard::default();
    let mods: mod_api::Mods = vec![ModEntry::new("clone", Box::new(Clones(heard.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            joined_client(game);
            game.handle_packet(Clientbound::Respawn(play::Respawn {
                spawn: spawn_info(OVERWORLD, 0),
                keep: 0,
            }))
            .unwrap();
            assert_eq!(game.remote.as_ref().unwrap().entity_id, 7);
            assert_eq!(game.remote.as_ref().unwrap().health.0, 20.0);
            position(game);
            game.handle_packet(Clientbound::SetHealth(play::SetHealth {
                health: 0.0,
                food: 20,
                saturation: 5.0,
            }))
            .unwrap();
            game.handle_packet(Clientbound::Respawn(play::Respawn {
                spawn: spawn_info("minecraft:the_end", 0),
                keep: 0,
            }))
            .unwrap();
            assert_eq!(
                *heard.0.lock().unwrap(),
                [
                    "clone 7 7 42 false false".to_owned(),
                    "clone 7 7 42 true true".to_owned(),
                ]
            );
        });
    });
}

/// `ClientPlayerChangeGameTypeEvent`: the local player's listed game mode changes; the hook
/// hears the old and new mode, and the tab list then holds the new one.
#[test]
#[ignore = "daily"]
fn a_mod_hears_the_local_players_game_mode_change_and_the_tab_list_takes_it() {
    struct Modes(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Modes {
        fn client_player_change_game_type(
            &self,
            _: &mut dyn ClientHost,
            event: &mut mod_api::ClientPlayerChangeGameTypeEvent,
        ) {
            self.0.0.lock().unwrap().push(format!(
                "mode {} {} {} {}",
                event.player_id, event.player_uuid, event.current_game_type, event.new_game_type
            ));
        }
    }
    let heard = Heard::default();
    let mods: mod_api::Mods = vec![ModEntry::new("modes", Box::new(Modes(heard.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            joined_client(game);
            game.handle_packet(Clientbound::PlayerInfoUpdate(play::PlayerInfoUpdate {
                actions: 1, // add player
                entries: vec![play::PlayerInfo {
                    uuid: 42,
                    name: Some("Me".into()),
                    listed: Some(true),
                    ..Default::default()
                }],
            }))
            .unwrap();
            game.handle_packet(Clientbound::PlayerInfoUpdate(play::PlayerInfoUpdate {
                actions: 4, // update game mode
                entries: vec![play::PlayerInfo {
                    uuid: 42,
                    game_mode: Some(1),
                    ..Default::default()
                }],
            }))
            .unwrap();
            assert_eq!(*heard.0.lock().unwrap(), ["mode 7 42 0 1".to_owned()]);
            let listed = game.remote.as_ref().unwrap().listed_tab_players();
            assert_eq!(listed.iter().find(|p| p.uuid == 42).map(|p| p.game_mode), Some(1));
        });
    });
}

/// `ClientPlayerNetworkEvent.LoggingOut` and `client_disconnecting`: leaving the server tells
/// the logging-out hook the player, then the connection is discarded and the disconnecting hook
/// hears it, in that order; the remote connection is gone afterwards.
#[test]
#[ignore = "daily"]
fn leaving_the_server_tells_mods_the_player_is_logging_out_then_disconnecting() {
    struct Leaving(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Leaving {
        fn client_player_logging_out(
            &self,
            _: &mut dyn ClientHost,
            event: &mut mod_api::ClientPlayerLoggingOutEvent,
        ) {
            self.0.0.lock().unwrap().push(format!(
                "out {:?} {:?}",
                event.player_id, event.uuid
            ));
        }
        fn client_disconnecting(
            &self,
            _: &dyn ClientHost,
            _: &mut mod_api::ClientDisconnectingEvent,
        ) {
            self.0.0.lock().unwrap().push("disconnecting".to_owned());
        }
    }
    let heard = Heard::default();
    let mods: mod_api::Mods = vec![ModEntry::new("leave", Box::new(Leaving(heard.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            joined_client(game);
            game.leave_server(None).unwrap();
            assert!(game.remote.is_none(), "the connection is discarded");
            assert_eq!(
                *heard.0.lock().unwrap(),
                [
                    "out Some(7) Some(42)".to_owned(),
                    "disconnecting".to_owned(),
                ]
            );
        });
    });
}

/// `client_started`: the hook fires once for a client process, and a second start in the same
/// process does not fire it again.
#[test]
#[ignore = "daily"]
fn client_started_fires_for_the_client_and_not_for_a_splitscreen_guest() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Started(Arc<AtomicUsize>);
    #[mod_api::__subscriptions]
    impl Hooks for Started {
        fn client_started(&self, _: &mut dyn ClientHost, _: &mut mod_api::ClientStartedEvent) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let count = Arc::new(AtomicUsize::new(0));
    let mods: mod_api::Mods = vec![ModEntry::new("started", Box::new(Started(count.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            game.options.split_guest = true;
            game.native_client_started();
            assert_eq!(count.load(Ordering::SeqCst), 0, "a splitscreen guest is not the client");
            game.options.split_guest = false;
            game.native_client_started();
            assert_eq!(count.load(Ordering::SeqCst), 1);
        });
    });
}

/// `ClientPauseChangeEvent.Pre` and `.Post`: opening a pausing screen proposes a pause. A mod
/// that cancels the proposal keeps the game running and hears no Post; without it the pause is
/// taken and Post hears it, and closing the screen resumes with both hooks again.
#[test]
#[ignore = "daily"]
fn a_pause_proposal_is_taken_unless_a_mod_cancels_it() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct Pausing {
        heard: Heard,
        cancel: Arc<AtomicBool>,
    }
    #[mod_api::__subscriptions]
    impl Hooks for Pausing {
        fn client_pause_change_pre(
            &self,
            _: &mut dyn ClientHost,
            event: &mut mod_api::ClientPauseChangePreEvent,
        ) -> Flow {
            self.heard.0.lock().unwrap().push(format!("pre {}", event.paused));
            if self.cancel.load(Ordering::SeqCst) {
                Flow::Cancel
            } else {
                Flow::Continue
            }
        }
        fn client_pause_change_post(
            &self,
            _: &mut dyn ClientHost,
            event: &mut mod_api::ClientPauseChangePostEvent,
        ) {
            self.heard.0.lock().unwrap().push(format!("post {}", event.paused));
        }
    }
    let heard = Heard::default();
    let cancel = Arc::new(AtomicBool::new(false));
    let mods: mod_api::Mods = vec![ModEntry::new(
        "pause",
        Box::new(Pausing {
            heard: heard.clone(),
            cancel: cancel.clone(),
        }),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            use crate::game::Screen;
            game.screen = Screen::Paused;
            game.pause_menu = true;
            game.sync_pause_change();
            assert!(game.pause, "the pause is taken");
            assert_eq!(*heard.0.lock().unwrap(), ["pre true".to_owned(), "post true".to_owned()]);

            game.screen = Screen::Playing;
            game.sync_pause_change();
            assert!(!game.pause, "closing the menu resumes");

            cancel.store(true, Ordering::SeqCst);
            game.screen = Screen::Paused;
            game.sync_pause_change();
            assert!(!game.pause, "a cancelled proposal keeps the game running");
            assert_eq!(
                *heard.0.lock().unwrap(),
                [
                    "pre true".to_owned(),
                    "post true".to_owned(),
                    "pre false".to_owned(),
                    "post false".to_owned(),
                    "pre true".to_owned(),
                ]
            );
        });
    });
}

/// `hurt_camera`: a mod's strength scales the damage tilt of the view bob, and a cancel removes
/// all of `bobHurt` (the matrix is the same as a player who was never hurt). Without a change the
/// tilt is vanilla's.
#[test]
#[ignore = "daily"]
fn a_mod_scales_or_cancels_the_damage_tilt_of_the_view_bob() {
    use std::sync::atomic::{AtomicU8, Ordering};
    struct Tilt(Arc<AtomicU8>);
    #[mod_api::__subscriptions]
    impl Hooks for Tilt {
        fn hurt_camera(&self, _: &dyn ClientHost, event: &mut mod_api::HurtCameraEvent) -> Flow {
            match self.0.load(Ordering::SeqCst) {
                1 => {
                    event.strength *= 2.0;
                    Flow::Continue
                }
                2 => Flow::Cancel,
                _ => Flow::Continue,
            }
        }
    }
    let mode = Arc::new(AtomicU8::new(0));
    let mods: mod_api::Mods = vec![ModEntry::new("tilt", Box::new(Tilt(mode.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            joined_client(game);
            let mut bob = |hurt: u8| {
                let p = game.player.as_mut().unwrap();
                p.health.hurt_animation_time = if hurt > 0 { 8 } else { 0 };
                game.bob_matrix(0.0)
            };
            mode.store(0, Ordering::SeqCst);
            let calm = bob(0);
            let vanilla = bob(1);
            mode.store(1, Ordering::SeqCst);
            let doubled = bob(1);
            mode.store(2, Ordering::SeqCst);
            let cancelled = bob(1);
            assert!(!close(&vanilla, &calm), "a hurt player tilts the view");
            assert!(!close(&doubled, &vanilla), "a stronger tilt moves the view");
            assert!(close(&cancelled, &calm), "a cancel leaves no damage tilt");
        });
    });
}

/// `view_bob`: a mod's strength multiplies the walking bob (`GameRenderer.bobView`): none leaves a
/// still view, a half is the bob of half the steps, a value that is no number is vanilla's, and with
/// View Bobbing off it starts at 0 and a mod can turn the bob on.
#[test]
#[ignore = "daily"]
fn a_mod_scales_the_walking_bob() {
    use std::sync::atomic::{AtomicU32, Ordering};
    struct Bob(Arc<AtomicU32>, Arc<AtomicU32>, Arc<AtomicU32>);
    #[mod_api::__subscriptions]
    impl Hooks for Bob {
        fn view_bob(&self, _: &dyn ClientHost, event: &mut mod_api::ViewBobEvent) {
            // What it starts at: the option.
            self.2.store(event.strength as u32, Ordering::SeqCst);
            event.strength = f32::from_bits(self.0.load(Ordering::SeqCst));
            self.1.fetch_add(1, Ordering::SeqCst);
        }
    }
    let (strength, asked) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
    let first = Arc::new(AtomicU32::new(9));
    let bob = Bob(strength.clone(), asked.clone(), first.clone());
    let mods: mod_api::Mods = vec![ModEntry::new("bob", Box::new(bob))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            joined_client(game);
            game.settings.view_bobbing = true;
            // The bob after a tick at `speed` blocks a tick is 0.4 times it, up to 0.1.
            let mut view = |speed: f64, scale: f32| {
                strength.store(scale.to_bits(), Ordering::SeqCst);
                game.avatar = Default::default();
                game.avatar.add_walked(0.5, 0.0);
                game.avatar.update_bob(true, [speed, 0.0, 0.0]);
                game.avatar.update_bob(true, [speed, 0.0, 0.0]);
                game.bob_matrix(0.0)
            };
            let still = view(0.0, 1.0);
            assert_eq!(asked.load(Ordering::SeqCst), 0, "a still player's view has no bob");
            let vanilla = view(0.1, 1.0);
            assert!(!close(&vanilla, &still));
            assert!(close(&view(0.1, 0.0), &still));
            assert!(close(&view(0.1, 0.5), &view(0.05, 1.0)));
            assert!(close(&view(0.1, f32::NAN), &vanilla));
            assert_eq!(first.load(Ordering::SeqCst), 1);
            // With the option off the view stands still, unless a mod turns the bob on.
            game.settings.view_bobbing = false;
            for (scale, wanted) in [(f32::NAN, still), (0.0, still), (1.0, vanilla)] {
                strength.store(scale.to_bits(), Ordering::SeqCst);
                assert!(close(&game.bob_matrix(0.0), &wanted), "{scale}");
            }
            assert_eq!(first.load(Ordering::SeqCst), 0);
        });
    });
}

/// `LivingEntity.yBodyRot` of the players a client sees, its own first: what third person draws.
#[test]
#[ignore = "daily"]
fn a_client_mod_reads_the_local_players_body_yaw() {
    with_client_game(|game| {
        joined_client(game);
        let own = game.entity(7).unwrap();
        assert_eq!(game.entity_body_yaw(own), None, "no tick yet");
        game.tick_player_model();
        game.player_model.as_mut().unwrap().body_yaw = 33.0;
        assert_eq!(game.entity_body_yaw(own), Some(33.0));
    });
}

/// Whether two view matrices agree to float noise.
fn close(a: &glam::Mat4, b: &glam::Mat4) -> bool {
    a.to_cols_array()
        .iter()
        .zip(b.to_cols_array())
        .all(|(x, y)| (x - y).abs() < 1e-5)
}

/// `camera_distance`: a third-person camera uses the distance a mod asks for, and a request
/// outside 0..=1024 blocks keeps vanilla's distance.
#[test]
#[ignore = "daily"]
fn a_mod_sets_the_third_person_camera_distance_within_range() {
    use std::sync::atomic::{AtomicU8, Ordering};
    struct Distance(Arc<AtomicU8>);
    #[mod_api::__subscriptions]
    impl Hooks for Distance {
        fn camera_distance(
            &self,
            _: &dyn ClientHost,
            event: &mut mod_api::CameraDistanceEvent<'_>,
        ) {
            match self.0.load(Ordering::SeqCst) {
                1 => event.distance = 3.0,
                2 => event.distance = 5000.0,
                3 => event.distance = 2.0,
                _ => {}
            }
        }
    }
    let mode = Arc::new(AtomicU8::new(0));
    let mods: mod_api::Mods = vec![ModEntry::new("distance", Box::new(Distance(mode.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            joined_client(game);
            game.camera_type = mod_api::client::camera::CameraType::ThirdPersonBack;
            let camera = |game: &mut Game<'_>| game.camera_view(0.0).unwrap().0;
            let vanilla_at = camera(game);
            mode.store(1, Ordering::SeqCst);
            let three_at = camera(game);
            mode.store(3, Ordering::SeqCst);
            let two_at = camera(game);
            // The camera slides along its ray with the distance: 2 blocks is 1 block closer than 3.
            assert!(((three_at - two_at).length() - 1.0).abs() < 1e-3, "the distance is linear");
            assert!((vanilla_at - three_at).length() > 0.0, "a 3-block request moves the camera");
            mode.store(2, Ordering::SeqCst);
            let out_of_range_at = camera(game);
            assert!((out_of_range_at - vanilla_at).length() < 1e-6, "5000 blocks is refused");
        });
    });
}

/// `camera_shake`: the pose a mod asks for is its turns and offset in the camera's frame, applied
/// whole (not bounded, not scaled by Distortion Effects); no request gives no shake.
#[test]
#[ignore = "daily"]
fn a_mod_shakes_the_camera_by_its_whole_pose() {
    use std::sync::atomic::{AtomicU8, Ordering};
    struct Shaking(Arc<AtomicU8>);
    #[mod_api::__subscriptions]
    impl Hooks for Shaking {
        fn camera_shake(&self, _: &dyn ClientHost, event: &mut mod_api::CameraShakeEvent<'_>) {
            match self.0.load(Ordering::SeqCst) {
                1 => event.shake.pitch = 1000.0,
                2 => {
                    event.shake.pitch = 3.0;
                    event.shake.offset = [0.25, 0.0, 0.0];
                }
                _ => {}
            }
        }
    }
    let mode = Arc::new(AtomicU8::new(0));
    let mods: mod_api::Mods = vec![ModEntry::new("shake", Box::new(Shaking(mode.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            joined_client(game);
            game.screen = crate::game::Screen::Playing;
            assert!(close(&game.native_shake_matrix(0.0), &glam::Mat4::IDENTITY));
            mode.store(1, Ordering::SeqCst);
            let whole = glam::Mat4::from_rotation_x(1000f32.to_radians());
            assert!(close(&game.native_shake_matrix(0.0), &whole), "pitch is not bounded");
            mode.store(2, Ordering::SeqCst);
            let offset = glam::Mat4::from_translation(glam::Vec3::new(-0.25, 0.0, 0.0))
                * glam::Mat4::from_rotation_x(3f32.to_radians());
            assert!(close(&game.native_shake_matrix(0.0), &offset));
        });
    });
}

/// `hurt_camera` cousin for the first-person arm: `render_arm` canceled leaves vanilla's arm out,
/// and what the mod drew stays.
#[test]
#[ignore = "daily"]
fn a_mod_draws_the_arm_and_cancels_vanillas() {
    use std::sync::atomic::{AtomicU8, Ordering};
    struct Arm(Arc<AtomicU8>);
    #[mod_api::__subscriptions]
    impl Hooks for Arm {
        fn render_arm(&self, _: &dyn ClientHost, event: &mut mod_api::RenderArmEvent<'_>) -> Flow {
            let mode = self.0.load(Ordering::SeqCst);
            if mode > 0 {
                event.draw.quad(
                    "horizon/white",
                    [[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
                    [0.0, 0.0, 16.0, 16.0],
                    0xFFFF_FFFF,
                );
            }
            if mode == 2 { Flow::Cancel } else { Flow::Continue }
        }
        fn first_person_arm_rotation(
            &self,
            _: &dyn ClientHost,
            event: &mut mod_api::FirstPersonArmRotationEvent<'_>,
        ) {
            assert!(!event.left);
            assert_eq!(*event.rotation, [0.0, 0.0, 0.1]);
            match self.0.load(Ordering::SeqCst) {
                3 => event.rotation[0] = -1.0,
                4 => event.rotation[0] = f32::NAN,
                _ => {}
            }
        }
    }
    let mode = Arc::new(AtomicU8::new(0));
    let mods: mod_api::Mods = vec![ModEntry::new("arm", Box::new(Arm(mode.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            joined_client(game);
            let mut out = Vec::new();
            game.first_person_arm(false, glam::Mat4::IDENTITY, 0xF000F0, 0.0, &mut out);
            let vanilla = out.len();
            assert!(vanilla > 0, "vanilla draws the arm");
            out.clear();
            mode.store(1, Ordering::SeqCst);
            game.first_person_arm(false, glam::Mat4::IDENTITY, 0xF000F0, 0.0, &mut out);
            assert!(out.len() > vanilla, "the mod's quad is added to the arm");
            out.clear();
            mode.store(2, Ordering::SeqCst);
            game.first_person_arm(false, glam::Mat4::IDENTITY, 0xF000F0, 0.0, &mut out);
            assert!(!out.is_empty() && out.len() < vanilla, "the mod's quad stays, vanilla's arm is left out");
            let drawn = |mode_now: u8| {
                mode.store(mode_now, Ordering::SeqCst);
                let mut out = Vec::new();
                game.first_person_arm(false, glam::Mat4::IDENTITY, 0xF000F0, 0.0, &mut out);
                out[out.len() - vanilla..].iter().map(|v| v.pos).collect::<Vec<_>>()
            };
            let rest = drawn(0);
            assert_ne!(drawn(3), rest, "the mod turns the arm");
            assert_eq!(drawn(4), rest, "a rotation that is no number keeps vanilla's");
        });
    });
}

/// `render_gui_post`: a mod's box is placed by the HUD's corner stacking and its fill is in the
/// HUD batch the frame draws, after the minimap; without a mod the batch is vanilla's.
#[test]
#[ignore = "daily"]
fn a_mod_draws_a_box_in_the_hud_after_the_minimap() {
    use std::sync::atomic::{AtomicU8, Ordering};
    struct Box2(Arc<AtomicU8>, Arc<Mutex<Vec<[f32; 2]>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Box2 {
        fn render_gui_post(&self, _: &dyn ClientHost, event: &mut mod_api::RenderGuiPostEvent<'_>) {
            if self.0.load(Ordering::SeqCst) == 0 {
                return;
            }
            let (x, y) = event.corners.place(mod_api::Corner::TopLeft, 40.0, 10.0);
            self.1.lock().unwrap().push([x, y]);
            event.draw.fill([x, y, 40.0, 10.0], 0xFF102030);
        }
    }
    let mode = Arc::new(AtomicU8::new(0));
    let placed = Arc::new(Mutex::new(Vec::new()));
    let mods: mod_api::Mods = vec![ModEntry::new(
        "box",
        Box::new(Box2(mode.clone(), placed.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            joined_client(game);
            game.screen = crate::game::Screen::Playing;
            let mut vanilla = horizon_client::hud::HudBatch::scratch([320, 240]);
            game.draw_extras(&mut vanilla);
            let before = vanilla.vertices.len();
            mode.store(1, Ordering::SeqCst);
            let mut batch = horizon_client::hud::HudBatch::scratch([320, 240]);
            game.draw_extras(&mut batch);
            assert_eq!(batch.vertices.len(), before + 6, "one 40x10 fill is two triangles");
            assert_eq!(*placed.lock().unwrap(), [[2.0, 2.0]], "the first top-left box sits at the 2-pixel margin");
        });
    });
}

/// `render_name_tag`: a mod's visibility and text answers are the name tags the frame shows.
#[test]
#[ignore = "daily"]
fn a_mod_renames_or_hides_a_name_tag() {
    use std::sync::atomic::{AtomicU8, Ordering};
    struct Tag(Arc<AtomicU8>);
    #[mod_api::__subscriptions]
    impl Hooks for Tag {
        fn render_name_tag(&self, _: &dyn ClientHost, event: &mut mod_api::RenderNameTagEvent<'_>) {
            match self.0.load(Ordering::SeqCst) {
                1 => *event.text = Some("Renamed".to_owned()),
                2 => event.visible = false,
                _ => {}
            }
        }
        fn name_tag_offset(&self, _: &dyn ClientHost, event: &mut mod_api::NameTagOffsetEvent<'_>) {
            assert_eq!((event.entity, event.kind), (42, "minecraft:armor_stand"));
            match self.0.load(Ordering::SeqCst) {
                1 => *event.offset = [0.5, -1.25, 2.0],
                3 => event.offset[1] = f64::NAN,
                _ => {}
            }
        }
        fn leave_bed_button(&self, _: &dyn ClientHost, event: &mut mod_api::LeaveBedButtonEvent) {
            event.visible = self.0.load(Ordering::SeqCst) != 1;
        }
        fn night_vision_scale(
            &self,
            _: &dyn ClientHost,
            event: &mut mod_api::NightVisionScaleEvent,
        ) {
            match self.0.load(Ordering::SeqCst) {
                1 => event.scale = event.duration as f32 / 100.0,
                3 => event.scale = f32::NAN,
                _ => {}
            }
        }
    }
    let mode = Arc::new(AtomicU8::new(0));
    let mods: mod_api::Mods = vec![ModEntry::new("tag", Box::new(Tag(mode.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_game(|game| {
            let mut stand = horizon_client::entities::ArmorStand::new(
                42,
                horizon_core::geometry::Vec3::new(0.0, 64.0, 4.0),
                0.0,
            );
            stand.custom_name = Some(horizon_client::text::Text::literal("Holo"));
            stand.name_visible = true;
            game.armor_stands.push(stand);
            let camera = glam::DVec3::new(0.5, 65.0, 0.5);
            let place = |game: &Game<'_>| {
                game.moved_name_tag(42, "minecraft:armor_stand", glam::DVec3::ONE)
            };
            assert_eq!(game.shown_name_tags(camera), vec!["Holo".to_owned()]);
            assert_eq!(place(game), glam::DVec3::ONE);
            assert!(game.leave_bed_shown());
            assert_eq!(game.night_vision_scale(-1, 0.0), 1.0);
            assert_eq!(game.night_vision_scale(201, 0.0), 1.0);
            let blink = game.night_vision_scale(50, 0.5);
            assert!((blink - (0.7 + (49.5 * std::f32::consts::PI * 0.2).sin() * 0.3)).abs() < 1e-6);
            mode.store(3, Ordering::SeqCst);
            assert_eq!(place(game), glam::DVec3::ONE);
            assert_eq!(game.night_vision_scale(50, 0.5), blink);
            mode.store(1, Ordering::SeqCst);
            assert_eq!(place(game), glam::DVec3::new(1.5, -0.25, 3.0));
            assert!(!game.leave_bed_shown());
            assert_eq!(game.night_vision_scale(50, 0.5), 0.5);
            assert_eq!(game.night_vision_scale(500, 0.5), 1.0);
            assert_eq!(game.shown_name_tags(camera), vec!["Renamed".to_owned()]);
            mode.store(2, Ordering::SeqCst);
            assert!(game.shown_name_tags(camera).is_empty(), "a hidden tag is not shown");
        });
    });
}

/// `render_item_in_frame`: a mod's cancel hides the item in a visible frame and leaves the frame
/// drawn; without it the frame carries its item.
#[test]
#[ignore = "daily"]
fn a_mod_hides_the_item_in_a_frame_and_leaves_the_frame() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct Hide(Arc<AtomicBool>);
    #[mod_api::__subscriptions]
    impl Hooks for Hide {
        fn render_item_in_frame(
            &self,
            _: &dyn ClientHost,
            _: &mut mod_api::RenderItemInFrameEvent<'_>,
        ) -> Flow {
            if self.0.load(Ordering::SeqCst) {
                Flow::Cancel
            } else {
                Flow::Continue
            }
        }
    }
    let hide = Arc::new(AtomicBool::new(false));
    let mods: mod_api::Mods = vec![ModEntry::new("hide", Box::new(Hide(hide.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            game.item_frames = Default::default();
            game.item_frames.push(horizon_client::entities::ItemFrame {
                id: 3,
                pos: [1, 64, 1],
                facing: 1,
                glow: false,
                item: Some(horizon_client::items::ItemStack::new("minecraft:stone", 1)),
                rotation: 0,
                drop_chance: 1.0,
                fixed: false,
                invisible: false,
                check_interval: 0,
                attachment_lifetime: Default::default(),
                join: Default::default(),
                custom_name: None,
                random: horizon_core::random::EntityRandom::own(
                    horizon_core::random::LegacyRandom::new(0),
                ),
            });
            let camera = glam::DVec3::new(1.5, 64.5, 1.5);
            let mut shown = Vec::new();
            game.frame_geometry(camera, &mut shown);
            hide.store(true, Ordering::SeqCst);
            let mut hidden = Vec::new();
            game.frame_geometry(camera, &mut hidden);
            assert!(!hidden.is_empty(), "the frame is still drawn");
            assert!(
                hidden.len() < shown.len(),
                "the item is left out: {} < {}",
                hidden.len(),
                shown.len()
            );
        });
    });
}

/// `ClientInformationUpdatedEvent`: a guest's client information packet reaches mods as its old
/// and new values, with the guest's identity; a connection with no guest is heard by nobody.
#[test]
#[ignore = "daily"]
fn a_guests_client_information_reaches_mods_as_old_and_new() {
    use horizon_protocol::packets::configuration::ClientInformation;
    use horizon_client::lan::hub::HostEvent;
    struct Info(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Info {
        fn client_information_updated(
            &self,
            _: &mut dyn mod_api::ServerHost,
            event: &mut mod_api::ClientInformationUpdatedEvent<'_>,
        ) {
            self.0.0.lock().unwrap().push(format!(
                "info {} {} {} {}",
                event.player,
                event.name,
                event.old.view_distance,
                event.new.view_distance
            ));
        }
    }
    let heard = Heard::default();
    let mods: mod_api::Mods = vec![ModEntry::new("info", Box::new(Info(heard.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_guest_turn_tests::with_guests(|game| {
            let old = ClientInformation::new(2);
            let mut new = ClientInformation::new(2);
            new.view_distance = 12;
            let host = game.lan.take().unwrap();
            game.lan = game.lan_process_events(
                host,
                [
                    HostEvent::ClientInformation(12, Box::new(old.clone()), Box::new(new.clone())),
                    HostEvent::ClientInformation(99, Box::new(old), Box::new(new)),
                ],
                &[],
                [0.5, 64.0, 0.5],
            );
            assert_eq!(*heard.0.lock().unwrap(), ["info 12 guest12 2 12".to_owned()]);
        });
    });
}

/// `player_client_loaded_world`: a guest's client that finished loading reaches mods with the
/// guest's identity; a connection with no guest is heard by nobody.
#[test]
#[ignore = "daily"]
fn a_guest_finishing_its_world_load_reaches_mods_with_its_identity() {
    use horizon_client::lan::hub::HostEvent;
    struct Loaded(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Loaded {
        fn player_client_loaded_world(
            &self,
            _: &mut dyn mod_api::ServerHost,
            event: &mut mod_api::PlayerClientLoadedWorldEvent<'_>,
        ) {
            self.0.0.lock().unwrap().push(format!("loaded {} {}", event.player, event.name));
        }
    }
    let heard = Heard::default();
    let mods: mod_api::Mods = vec![ModEntry::new("loaded", Box::new(Loaded(heard.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_guest_turn_tests::with_guests(|game| {
            let host = game.lan.take().unwrap();
            game.lan = game.lan_process_events(
                host,
                [HostEvent::PlayerLoaded(12), HostEvent::PlayerLoaded(99)],
                &[],
                [0.5, 64.0, 0.5],
            );
            assert_eq!(*heard.0.lock().unwrap(), ["loaded 12 guest12".to_owned()]);
        });
    });
}

/// `component_tooltip` through the host: a stack's lines for one component are the component's
/// own; a stack without it has none, and a component the tooltip does not list is refused.
#[test]
#[ignore = "daily"]
fn a_component_tooltip_is_the_components_own_lines_through_the_host() {
    use crate::game::api_values::TryIntoApi;
    use horizon_client::items::ItemStack;
    use mod_api::{ClientHost, ItemResource};
    with_client_game(|game| {
        let host: &dyn ClientHost = game;
        let mut stack = ItemStack::new("minecraft:iron_sword", 1);
        let lines = |stack: &ItemStack, id: &str| {
            ItemResource::of(&stack.clone().try_into_api().unwrap())
                .component_tooltip(host, id, false, false)
        };
        assert_eq!(lines(&stack, "minecraft:unbreakable").map(|l| l.len()), Some(0));
        stack
            .data_mut()
            .set_other("minecraft:unbreakable", Some(horizon_core::nbt::Tag::Compound(Default::default())));
        assert_eq!(lines(&stack, "minecraft:unbreakable").map(|l| l.len()), Some(1));
        assert_eq!(lines(&stack, "minecraft:bees").map(|l| l.len()), Some(0), "the other components are not in it");
        assert!(lines(&stack, "mymod:nothing").is_none(), "an unlisted component is refused");
    });
}

/// `component_tooltip` (the data-component overload): a component the stack carries gives its own
/// lines through the host, asked again it gives the same lines, and the other components the stack
/// carries are not in them.
#[test]
#[ignore = "daily"]
fn a_components_tooltip_through_the_host_is_only_that_components_lines() {
    use crate::game::api_values::TryIntoApi;
    use horizon_client::items::ItemStack;
    use horizon_core::nbt::{Compound, Tag};
    use mod_api::{ClientHost, ItemResource};
    with_client_game(|game| {
        let host: &dyn ClientHost = game;
        let mut stack = ItemStack::new("minecraft:iron_sword", 1);
        stack
            .data_mut()
            .set_other("minecraft:unbreakable", Some(Tag::Compound(Compound::new())));
        let lines = |id: &str| {
            ItemResource::of(&stack.clone().try_into_api().unwrap())
                .component_tooltip(host, id, false, false)
                .map(|l| l.len())
        };
        let own = lines("minecraft:unbreakable").expect("unbreakable is a listed component");
        assert_eq!(own, 1, "the carried component adds its line");
        assert_eq!(lines("minecraft:unbreakable"), Some(own), "asking again gives the same lines");
        assert_eq!(lines("minecraft:bees"), Some(0), "the other components are not in it");
    });
}

/// `camera_submersion`: the fluid the camera is in is the fog type a mod answers, here lava and
/// water for a camera in dry air; no answer leaves vanilla's.
#[test]
#[ignore = "daily"]
fn a_mod_sets_the_fluid_the_camera_is_in() {
    use horizon_client_render::camera::CameraFluid;
    use mod_api::client::fog::FogType;
    use std::sync::atomic::{AtomicU8, Ordering};
    struct Submersion(Arc<AtomicU8>);
    #[mod_api::__subscriptions]
    impl Hooks for Submersion {
        fn camera_submersion(
            &self,
            _: &dyn ClientHost,
            event: &mut mod_api::CameraSubmersionEvent<'_>,
        ) {
            match self.0.load(Ordering::SeqCst) {
                1 => *event.fog_type = FogType::Lava,
                2 => *event.fog_type = FogType::Water,
                _ => {}
            }
        }
    }
    let mode = Arc::new(AtomicU8::new(0));
    let mods: mod_api::Mods = vec![ModEntry::new("submersion", Box::new(Submersion(mode.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            joined_client(game);
            let at = [0.5, 300.0, 0.5];
            assert_eq!(game.camera_fluid(at), CameraFluid::None);
            mode.store(1, Ordering::SeqCst);
            assert_eq!(game.camera_fluid(at), CameraFluid::Lava);
            mode.store(2, Ordering::SeqCst);
            assert_eq!(game.camera_fluid(at), CameraFluid::Water);
            mode.store(0, Ordering::SeqCst);
            assert_eq!(game.camera_fluid(at), CameraFluid::None);
        });
    });
}

/// `chat_history_capacity`: the client asks once at startup and the answer sizes the submitted
/// message history (clamped to 100..=16384); with no mod it keeps 100.
#[test]
#[ignore = "daily"]
fn a_mod_extends_the_chat_history_the_client_keeps() {
    struct Capacity(u32);
    #[mod_api::__subscriptions]
    impl Hooks for Capacity {
        fn chat_history_capacity(
            &self,
            _: &dyn ClientHost,
            _: &mut mod_api::ChatHistoryCapacityEvent,
        ) -> Option<u32> {
            Some(self.0)
        }
    }
    let kept = |asked: Option<u32>| {
        let mods: mod_api::Mods = match asked {
            Some(n) => vec![ModEntry::new("capacity", Box::new(Capacity(n)))].into(),
            None => Vec::new().into(),
        };
        let out = Arc::new(Mutex::new(0));
        let sink = out.clone();
        mod_platform::testing::with_mods(mods, || {
            with_client_game(|game| {
                game.configure_chat_history();
                for i in 0..20_000 {
                    game.ui.chat.add_recent(&format!("sent-{i}"));
                }
                *sink.lock().unwrap() = game.ui.chat.recent.len();
            });
        });
        *out.lock().unwrap()
    };
    assert_eq!(kept(None), 100);
    assert_eq!(kept(Some(500)), 500);
    assert_eq!(kept(Some(1_000_000)), 16_384, "a request above the maximum is clamped");
    assert_eq!(kept(Some(10)), 100, "a request below vanilla keeps vanilla's");
}

/// `client_started`: what a mod does at startup through the host (here turning fullbright on) is
/// in the engine's state once the client has started, and a splitscreen guest's start leaves it off.
#[test]
#[ignore = "daily"]
fn a_mod_acts_at_client_start_and_the_engine_keeps_what_it_set() {
    struct Bright;
    #[mod_api::__subscriptions]
    impl Hooks for Bright {
        fn client_started(&self, host: &mut dyn ClientHost, _: &mut mod_api::ClientStartedEvent) {
            host.set_fullbright(true);
        }
    }
    let mods: mod_api::Mods = vec![ModEntry::new("bright", Box::new(Bright))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            assert!(!game.fullbright());
            game.options.split_guest = true;
            game.native_client_started();
            assert!(!game.fullbright(), "a splitscreen guest is not the client");
            game.options.split_guest = false;
            game.native_client_started();
            assert!(game.fullbright(), "the client's start ran the mod's answer");
        });
    });
}
