// Client entity hooks for Fabric mods' mixin targets, through a loopback client:
// `living_hurt_client` from a damage event (`LivingEntity.handleDamageEvent`),
// `living_swing_client` before a swing starts (`LivingEntity.swing`), `client_entity_tick` once
// the client ticked its entities (`ClientLevel.tickNonPassenger`), `entity_water_splash` when a
// mob's copy enters water (`Entity.doWaterSplashEffect`) and `player_pose` replacing the pose the
// player's tick chose (`Player.updatePlayerPose`). A cancel or an answer takes effect.
use crate::game::native_entity_refs::tests::{run_fresh_cases, with_client_game};
use crate::game::remote::*;
use horizon_client::{motion::PlayerMotion, pose::Pose};
use horizon_core::geometry::Vec3;
use horizon_protocol::packets::play::{self, Clientbound as C};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the listeners heard, one line per call.
static CALLS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Whether the swing and splash listeners cancel.
static CANCEL: AtomicBool = AtomicBool::new(false);
/// Whether `player_pose` puts the player in the swimming pose.
static CRAWL: AtomicBool = AtomicBool::new(false);

fn heard(line: String) {
    CALLS.lock().unwrap().push(line);
}

fn take_calls() -> Vec<String> {
    std::mem::take(&mut *CALLS.lock().unwrap())
}

fn flow() -> mod_api::Flow {
    if CANCEL.load(Ordering::Relaxed) {
        mod_api::Flow::Cancel
    } else {
        mod_api::Flow::Continue
    }
}

struct Probe;
#[mod_api::__subscriptions]
impl mod_api::Hooks for Probe {
    fn living_hurt_client(
        &self,
        _: &mut dyn mod_api::ClientHost,
        e: &mut mod_api::LivingHurtClientEvent<'_>,
    ) {
        heard(format!("hurt {} {} {:?}", e.entity, e.kind, e.damage_type));
    }
    fn living_swing_client(
        &self,
        _: &mut dyn mod_api::ClientHost,
        e: &mut mod_api::LivingSwingClientEvent<'_>,
    ) -> mod_api::Flow {
        heard(format!("swing {} {} {:?}", e.entity, e.kind, e.hand));
        flow()
    }
    fn client_entity_tick(
        &self,
        _: &mut dyn mod_api::ClientHost,
        e: &mut mod_api::ClientEntityTickEvent<'_>,
    ) {
        heard(format!("tick {} {}", e.entity, e.kind));
    }
    fn entity_water_splash(
        &self,
        _: &mut dyn mod_api::ClientHost,
        e: &mut mod_api::EntityWaterSplashEvent<'_>,
    ) -> mod_api::Flow {
        heard(format!(
            "splash {} {} {:.2}",
            e.entity, e.kind, e.velocity[1]
        ));
        flow()
    }
    fn player_pose(
        &self,
        _: &dyn mod_api::LoopContext,
        _: &mut mod_api::PlayerPoseEvent,
    ) -> Option<mod_api::Pose> {
        CRAWL
            .load(Ordering::Relaxed)
            .then_some(mod_api::Pose::Swimming)
    }
}

fn with_client(name: &str, test: impl FnOnce(&mut Game<'_>)) {
    let selector = format!("game::remote::tests::client_entity_mod_hooks_tests::{name}");
    if run_fresh_cases(&selector, "HORIZON_CLIENT_ENTITY_MOD_HOOKS", &["hooks"]) {
        return;
    }
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("entity_probe", Box::new(Probe))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            let (client, _server) = horizon_protocol::connection::Pipe::pair();
            game.connect_local(client, "EntityProbe").unwrap();
            let spawn = play::SpawnInfo {
                dimension_type: 0,
                dimension: "minecraft:overworld".into(),
                seed: 0,
                game_type: 1,
                previous_game_type: None,
                debug: false,
                flat: true,
                last_death: None,
                portal_cooldown: 0,
                sea_level: 63,
            };
            let reason = horizon_client::level_loading::Reason::Other;
            game.enter_remote_dimension(&spawn, false, reason);
            let remote = game.remote.as_mut().unwrap();
            remote.logged_in = true;
            remote.entity_id = 7;
            for x in -1..=1 {
                for z in -1..=1 {
                    let chunk = horizon_client::chunk::Chunk::empty(x, z);
                    game.streaming.insert_remote(&mut game.world, chunk);
                }
            }
            take_calls();
            test(game);
        });
    });
}

fn add(game: &mut Game<'_>, id: i32, kind: &str, position: [f64; 3]) {
    let registry = game
        .remote
        .as_ref()
        .unwrap()
        .builtin
        .get("minecraft:entity_type");
    let kind = registry.unwrap().id(kind).unwrap();
    game.handle_packet(C::AddEntity(play::AddEntity {
        id,
        uuid: id as u128,
        kind,
        position,
        velocity: [0.0; 3],
        pitch: 0,
        yaw: 0,
        head_yaw: 0,
        data: 0,
    }))
    .unwrap();
}

fn swing(game: &mut Game<'_>, id: i32) {
    let packet = play::SwingAnimation {
        id,
        hand: 1,
        kind: 0,
        duration: 6,
    };
    game.handle_packet(C::SwingAnimation(packet)).unwrap();
}

/// A damage event tells the hurt entity with its damage type, the own player's too; a swing is
/// asked before it starts, and a cancelled one starts neither the mob's arm nor the player's.
#[test]
#[ignore = "daily"]
fn a_client_tells_hurt_animations_and_lets_a_mod_cancel_swings() {
    with_client(
        "a_client_tells_hurt_animations_and_lets_a_mod_cancel_swings",
        |game| {
            let mut registries = horizon_protocol::registry::Dynamic::default();
            registries.add(horizon_protocol::packets::configuration::RegistryData {
                registry: "minecraft:damage_type".into(),
                entries: vec![horizon_protocol::packets::configuration::RegistryEntry {
                    id: "minecraft:fall".into(),
                    data: None,
                }],
            });
            game.remote.as_mut().unwrap().registries = Arc::new(registries);
            add(game, 5, "minecraft:pig", [0.5, 70.0, 0.5]);
            take_calls();
            for id in [5, 7] {
                let event = play::DamageEvent {
                    id,
                    source_type: 0,
                    cause: None,
                    direct: None,
                    position: None,
                };
                game.handle_packet(C::DamageEvent(event)).unwrap();
            }
            assert_eq!(
                take_calls(),
                [
                    "hurt 5 minecraft:pig Some(\"minecraft:fall\")",
                    "hurt 7 minecraft:player Some(\"minecraft:fall\")",
                ]
            );
            let pig_swinging =
                |game: &Game<'_>| game.mobs.iter().any(|m| m.id == 5 && m.ai.swinging);

            CANCEL.store(true, Ordering::Relaxed);
            let started = game.swings_started;
            swing(game, 5);
            swing(game, 7);
            assert_eq!(
                take_calls(),
                ["swing 5 minecraft:pig Off", "swing 7 minecraft:player Off"]
            );
            assert!(
                !pig_swinging(game),
                "the cancelled mob swing does not start"
            );
            assert_eq!(game.swings_started, started, "nor does the player's");

            CANCEL.store(false, Ordering::Relaxed);
            swing(game, 5);
            swing(game, 7);
            take_calls();
            assert!(pig_swinging(game));
            assert_eq!(game.swings_started, started + 1);
        },
    );
}

/// Each client tick tells every entity of the level in ID order; a mob entering water is asked
/// before its splash, and a cancelled splash draws no particles; `player_pose` lays the player
/// down at the end of its tick.
#[test]
#[ignore = "daily"]
fn a_client_tells_entity_ticks_splashes_and_takes_a_mods_pose() {
    with_client(
        "a_client_tells_entity_ticks_splashes_and_takes_a_mods_pose",
        |game| {
            let player = PlayerMotion::new(game.motion, Vec3::new(8.5, 100.0, 8.5)).unwrap();
            game.player = Some(player);
            add(game, 6, "minecraft:cow", [4.5, 70.0, 4.5]);
            add(game, 5, "minecraft:pig", [0.5, 70.0, 0.5]);
            take_calls();
            game.tick().unwrap();
            assert_eq!(
                take_calls(),
                ["tick 5 minecraft:pig", "tick 6 minecraft:cow"]
            );
            assert_eq!(game.player.as_ref().unwrap().pose, Pose::Standing);

            let water = game
                .pack
                .assets
                .registry
                .default_state("minecraft:water")
                .unwrap();
            let air = game.world.air;
            let splash = |game: &mut Game<'_>| {
                game.world.set(0, 70, 0, water).unwrap();
                game.particles.clear();
                // Particles further than 32 blocks from the camera are not drawn at all.
                game.particles.camera = [0.5, 72.0, 0.5];
                game.tick().unwrap();
                let particles = game.particles.len();
                game.world.set(0, 70, 0, air).unwrap();
                game.tick().unwrap();
                particles
            };
            CANCEL.store(true, Ordering::Relaxed);
            assert_eq!(splash(game), 0, "a cancelled splash draws nothing");
            assert!(take_calls().contains(&"splash 5 minecraft:pig 0.00".to_owned()));
            CANCEL.store(false, Ordering::Relaxed);
            assert!(splash(game) > 0, "vanilla's splash draws its particles");
            assert!(take_calls().contains(&"splash 5 minecraft:pig 0.00".to_owned()));

            CRAWL.store(true, Ordering::Relaxed);
            game.tick().unwrap();
            let player = game.player.as_ref().unwrap();
            assert_eq!(player.pose, Pose::Swimming);
            assert_eq!(player.dimensions.height, 0.6, "the box follows the pose");
        },
    );
}

/// What falls into a pool tells its splash with the speed it had: a mob that moves in by the
/// server's steps, a boat, a minecart, a dropped item, an arrow and what is thrown or lit; a
/// cancelled one draws nothing.
#[test]
#[ignore = "daily"]
fn a_client_tells_the_splash_of_whatever_falls_into_water() {
    with_client(
        "a_client_tells_the_splash_of_whatever_falls_into_water",
        |game| {
            let water = game
                .pack
                .assets
                .registry
                .default_state("minecraft:water")
                .unwrap();
            for x in 0..16 {
                for z in 0..16 {
                    for y in 66..70 {
                        game.world.set(x, y, z, water).unwrap();
                    }
                }
            }
            let falls = [
                (5, "minecraft:cow", 3.5),
                (6, "minecraft:oak_boat", 6.5),
                (8, "minecraft:item", 9.5),
                (9, "minecraft:arrow", 12.5),
                (10, "minecraft:egg", 1.5),
                (11, "minecraft:trident", 2.5),
                (12, "minecraft:tnt", 4.5),
                (13, "minecraft:splash_potion", 5.5),
                (14, "minecraft:minecart", 14.5),
            ];
            let mut fall = |cancel: bool| {
                CANCEL.store(cancel, Ordering::Relaxed);
                for (id, kind, x) in falls {
                    add(game, id, kind, [x, 71.0, 8.5]);
                }
                let stone = horizon_client::items::ItemStack::new("minecraft:stone", 1);
                let stone = game.to_network(&Some(stone));
                game.remote_item_data(8, &stone);
                game.particles.clear();
                game.particles.camera = [8.5, 72.0, 8.5];
                take_calls();
                let mut y = 71.0;
                for _ in 0..12 {
                    y -= 0.5;
                    for (id, kind, x) in falls.into_iter().filter(|f| [5, 6, 14].contains(&f.0)) {
                        let velocity = [0.0, -0.5, 0.0];
                        game.handle_packet(C::SetEntityMotion(play::SetEntityMotion {
                            id,
                            velocity,
                        }))
                        .unwrap_or_else(|e| panic!("{kind}: {e}"));
                        game.handle_packet(C::EntityPositionSync(play::EntityPositionSync {
                            id,
                            path: play::PositionPath::Linear([x, y, 8.5]),
                            yaw: 0.0,
                            pitch: 0.0,
                            on_ground: false,
                        }))
                        .unwrap();
                    }
                    game.tick().unwrap();
                }
                let splashes: Vec<String> = take_calls()
                    .into_iter()
                    .filter(|c| c.starts_with("splash "))
                    .collect();
                for (id, _, _) in falls {
                    game.handle_packet(C::RemoveEntities(play::RemoveEntities { ids: vec![id] }))
                        .unwrap();
                }
                (splashes, game.particles.len())
            };
            let (told, drawn) = fall(false);
            for (id, kind, _) in falls {
                let of: Vec<_> = (told.iter())
                    .filter(|c| c.starts_with(&format!("splash {id} {kind} ")))
                    .collect();
                assert_eq!(of.len(), 1, "{kind}: {told:?}");
                let speed: f64 = of[0].rsplit(' ').next().unwrap().parse().unwrap();
                assert!(speed < -0.1, "{kind} fell in: {told:?}");
            }
            let (again, cancelled) = fall(true);
            assert_eq!(again.len(), falls.len(), "{again:?}");
            assert!(
                drawn > cancelled + 100,
                "{drawn} drawn, {cancelled} cancelled"
            );
        },
    );
}
