#![cfg(test)]
//! What a client reads of the entities its server shows, from the packets that brought them.
use crate::game::{Game, native_entity_refs::tests::with_client_game};
use horizon_core::geometry::Vec3;
use horizon_protocol::packets::play::{self, Clientbound as C};

/// This client's own player, by its entity id.
const ME: i32 = 42;

fn joined(test: impl FnOnce(&mut Game<'_>)) {
    with_client_game(|game| {
        let (client, _server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(client, "reader").unwrap();
        let remote = game.remote.as_mut().unwrap();
        remote.logged_in = true;
        remote.entity_id = ME;
        game.player =
            Some(horizon_client::motion::PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
        test(game);
    });
}

fn add(game: &mut Game<'_>, id: i32, kind: &str, data: i32) {
    let kinds = &game.remote.as_ref().unwrap().builtin.registries["minecraft:entity_type"];
    let kind = kinds.id(kind).unwrap();
    game.handle_packet(C::AddEntity(play::AddEntity {
        id,
        uuid: id as u128,
        kind,
        position: [f64::from(id), 64.0, 0.0],
        velocity: [0.0; 3],
        pitch: 0,
        yaw: 0,
        head_yaw: 0,
        data,
    }))
    .unwrap();
}

/// `EndCrystal.time`: under 100000 when it appears, one more each client tick.
#[test]
#[ignore = "daily"]
fn a_client_reads_an_end_crystals_time() {
    joined(|game| {
        add(game, 50, "minecraft:end_crystal", 0);
        add(game, 51, "minecraft:pig", 0);
        let crystal = game.entity(50).unwrap();
        let start = crystal.end_crystal_time(game).unwrap();
        assert!((0..100_000).contains(&start));
        for _ in 0..3 {
            game.tick_remote_projectiles(|_, at| at);
        }
        assert_eq!(crystal.end_crystal_time(game), Some(start + 3));
        assert_eq!(game.entity(51).unwrap().end_crystal_time(game), None);
    });
}

/// `ExperienceOrb.DATA_VALUE` (8) and `Arrow.ID_EFFECT_COLOR` (11), as the server syncs them: the
/// colour of an arrow of swiftness is 0x33EBFF, opaque on the wire, and a plain arrow's is -1.
#[test]
#[ignore = "daily"]
fn a_client_reads_an_orbs_value_and_a_tipped_arrows_colour() {
    use horizon_protocol::entity_data::{Value, serializer};
    joined(|game| {
        add(game, 50, "minecraft:experience_orb", 0);
        add(game, 51, "minecraft:arrow", 0);
        add(game, 52, "minecraft:arrow", 0);
        let [orb, tipped, plain] = [50, 51, 52].map(|id| game.entity(id).unwrap());
        assert_eq!(plain.arrow_color(game), None);
        for (id, index, value) in [
            (50, 8, 2477),
            (51, 11, 0xFF33_EBFF_u32 as i32),
            (52, 11, -1),
        ] {
            game.handle_packet(C::SetEntityData(play::SetEntityData {
                id,
                values: vec![(index, serializer::INT, Value::Int(value))],
            }))
            .unwrap();
        }
        assert_eq!(orb.experience_orb_value(game), Some(2477));
        assert_eq!(tipped.arrow_color(game), Some(0x33_EBFF));
        assert_eq!(plain.arrow_color(game), None);
        assert_eq!(orb.arrow_color(game), None);
        assert_eq!(tipped.experience_orb_value(game), None);
    });
}

/// `Entity.isInWater` of what the server shows: water touches the box, deflated by 0.001. A source
/// is 8/9 high.
#[test]
#[ignore = "daily"]
fn a_client_reads_which_entities_are_in_water() {
    joined(|game| {
        let water = game
            .pack
            .assets
            .registry
            .default_state("minecraft:water")
            .unwrap();
        for chunk in [(3, 0), (3, -1), (4, 0), (4, -1)] {
            let chunk = horizon_client::chunk::Chunk::empty(chunk.0, chunk.1);
            game.streaming.insert_remote(&mut game.world, chunk);
        }
        add(game, 50, "minecraft:pig", 0);
        add(game, 52, "minecraft:pig", 0);
        add(game, 54, "minecraft:oak_boat", 0);
        add(game, 60, "minecraft:oak_boat", 0);
        for x in [49, 50, 53, 54] {
            for z in [-1, 0] {
                game.world.set(x, 64, z, water).unwrap();
            }
        }
        game.tick_remote_entities(true);
        let read = |game: &Game<'_>, id| game.entity(id).unwrap().is_in_water(game);
        assert_eq!(read(game, 50), Some(true));
        assert_eq!(read(game, 52), Some(false));
        assert_eq!(read(game, 54), Some(true));
        assert_eq!(read(game, 60), Some(false));
        assert_eq!(read(game, ME as u32), Some(false));
    });
}

struct NeedleNorth;
#[mod_api::__subscriptions]
impl mod_api::Hooks for NeedleNorth {
    fn compass_angle(&self, _: &dyn mod_api::ClientHost, event: &mut mod_api::CompassAngleEvent) {
        match event.entity as i32 {
            ME => event.yaw += 90.0,
            50 => event.yaw = f32::NAN,
            _ => {}
        }
    }
}

/// `CompassAngleState.getRotationTowardsCompassTarget` for a mob: `0.5 - (yaw / 360 - 0.25 - angle)`
/// with `angle` the target's `atan2 / 2 PI`. A target 10 blocks east (angle 0) of a holder facing 90:
/// 0.5, and facing 180: 0.25, which `range_dispatch` draws as frames 16 * 0.5 and 16 * 0.25 further.
#[test]
#[ignore = "daily"]
fn a_mod_turns_the_needle_of_a_held_compass() {
    let mods = vec![mod_api::ModEntry::new("needle", Box::new(NeedleNorth))].into();
    mod_platform::testing::with_mods(mods, || {
        joined(|game| {
            game.yaw = 90.0;
            assert_eq!(game.player_owner(None).visual_rotation_y_degrees, 180.0);
            add(game, 50, "minecraft:zombie", 0);
            add(game, 51, "minecraft:zombie", 0);
            for id in [50, 51] {
                let mut mob = game.mobs.iter().find(|m| m.id == id).unwrap().clone();
                mob.body_yaw = 30.0;
                let turned = |own| {
                    game.mob_item_owner(&mob, false, own)
                        .visual_rotation_y_degrees
                };
                assert_eq!(turned(false), 30.0, "{id}");
            }
            // The own player's model holds the compass by the look, not the body.
            let mut me = game.mobs[0].clone();
            (me.id, me.body_yaw) = (ME as u32, 30.0);
            assert_eq!(
                game.mob_item_owner(&me, false, true)
                    .visual_rotation_y_degrees,
                180.0
            );
        });
    });
}

/// `Projectile.recreateFromPacket`: the owner is the entity the packet's data names, of those the
/// client has by then; 0 is nobody. `FishingHook` names itself without one.
#[test]
#[ignore = "daily"]
fn a_client_reads_who_threw_a_projectile() {
    joined(|game| {
        add(game, 50, "minecraft:skeleton", 0);
        for (id, kind, data, owner) in [
            (60, "minecraft:arrow", 50, Some(50)),
            (61, "minecraft:ender_pearl", ME, Some(ME)),
            (62, "minecraft:splash_potion", ME, Some(ME)),
            (63, "minecraft:firework_rocket", 50, Some(50)),
            (64, "minecraft:trident", ME, Some(ME)),
            (65, "minecraft:snowball", 0, None),
            (66, "minecraft:arrow", 90, None),
            (67, "minecraft:fishing_bobber", 67, None),
            // The data of these is a block state and a facing, not an owner.
            (68, "minecraft:falling_block", 50, None),
            (69, "minecraft:item_frame", 50, None),
        ] {
            add(game, id, kind, data);
            let shot = game.entity(id as u32).unwrap();
            let read = shot.projectile_owner(game).map(|e| e.id() as i32);
            assert_eq!(read, owner, "{kind}");
        }
        // The entity 66's packet named comes later, which vanilla does not look up again.
        add(game, 90, "minecraft:skeleton", 0);
        assert_eq!(game.entity(66).unwrap().projectile_owner(game), None);
        let arrow = game.entity(60).unwrap();
        let ids = vec![50];
        game.handle_packet(C::RemoveEntities(play::RemoveEntities { ids }))
            .unwrap();
        assert_eq!(arrow.projectile_owner(game), None, "its owner is gone");
    });
}

/// `handleSetEntityPassengersPacket` ejects who rode and seats the listed ones in their order.
#[test]
#[ignore = "daily"]
fn a_client_reads_an_entitys_passengers_in_the_servers_order() {
    joined(|game| {
        add(game, 50, "minecraft:oak_boat", 0);
        add(game, 51, "minecraft:oak_boat", 0);
        for id in [60, 61] {
            add(game, id, "minecraft:pig", 0);
        }
        let seat = |game: &mut Game<'_>, vehicle: i32, passengers: &[i32]| {
            let passengers = passengers.to_vec();
            game.handle_packet(C::SetPassengers(play::SetPassengers {
                vehicle,
                passengers,
            }))
            .unwrap();
        };
        let aboard = |game: &Game<'_>, vehicle: u32| -> Vec<u32> {
            let riders = game.entity(vehicle).unwrap().passengers(game).unwrap();
            riders.into_iter().map(|e| e.id()).collect()
        };
        assert_eq!(aboard(game, 50), Vec::<u32>::new());
        // 99 is not in this client's level.
        seat(game, 50, &[61, 99, ME, 60]);
        assert_eq!(aboard(game, 50), [61, ME as u32, 60]);
        seat(game, 50, &[60, 61]);
        assert_eq!(aboard(game, 50), [60, 61]);
        seat(game, 51, &[61]);
        assert_eq!(aboard(game, 50), [60], "61 boarded the other one");
        assert_eq!(aboard(game, 51), [61]);
        let ids = vec![60];
        game.handle_packet(C::RemoveEntities(play::RemoveEntities { ids }))
            .unwrap();
        assert_eq!(aboard(game, 50), Vec::<u32>::new());
        seat(game, 51, &[]);
        assert_eq!(aboard(game, 51), Vec::<u32>::new());
        assert_eq!(game.entity(61).unwrap().vehicle(game), None);
    });
}

/// `getDismountLocationForPassenger` on a client, for its own player, another one and a mob, before
/// the server says where they are.
#[test]
#[ignore = "daily"]
fn a_client_reads_where_a_rider_would_get_off() {
    joined(|game| {
        let registry = game.pack.assets.registry;
        let stone = registry.default_state("minecraft:stone").unwrap();
        for chunk in [(2, -1), (2, 0), (3, -1), (3, 0)] {
            let empty = horizon_client::chunk::Chunk::empty(chunk.0, chunk.1);
            game.world.chunks.insert(chunk, std::sync::Arc::new(empty));
        }
        for (x, z) in (46..55).flat_map(|x| (-4..5).map(move |z| (x, z))) {
            game.world.set(x, 63, z, stone).unwrap();
        }
        add(game, 50, "minecraft:oak_boat", 0);
        for (id, kind) in [(51, "minecraft:zombie"), (52, "minecraft:player")] {
            add(game, id, kind, 0);
        }
        // `(1.375 * sqrt 2 + 0.6 + 1e-5) / 2` ahead of the boat's middle, on the floor.
        let ahead = 1.27229;
        let boat = game.entity(50).unwrap();
        let off = |game: &mut Game<'_>, rider: u32, yaw: f32| {
            game.yaw = yaw;
            let rider = mod_api::LivingRef::new(game.entity(rider).unwrap());
            boat.dismount_location(game, rider).unwrap()
        };
        for (rider, yaw, expected) in [
            (ME as u32, 0.0, [50.0, 64.0, ahead]),
            (ME as u32, 90.0, [50.0 - ahead, 64.0, 0.0]),
            (51, 90.0, [50.0, 64.0, ahead]),
            (52, 90.0, [50.0, 64.0, ahead]),
        ] {
            let at = off(game, rider, yaw);
            for (a, e) in at.iter().zip(expected) {
                assert!((a - e).abs() < 1.0e-4, "{rider} {yaw}: {at:?} {expected:?}");
            }
        }
    });
}

fn keys(forward: bool, sprint: bool) -> horizon_client::sprint::Keys {
    horizon_client::sprint::Keys {
        forward,
        sprint,
        ..Default::default()
    }
}

fn board(game: &mut Game<'_>, vehicle: i32) {
    let passengers = vec![ME];
    game.handle_packet(C::SetPassengers(play::SetPassengers {
        vehicle,
        passengers,
    }))
    .unwrap();
    assert_eq!(game.riding, Some(vehicle as u32));
}

/// Rowing leaves the hands free, and a boat lets its rider sprint; with no boat the hands are busy.
struct Rower;
#[mod_api::__subscriptions]
impl mod_api::Hooks for Rower {
    fn hands_busy(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::HandsBusyEvent) {
        event.busy = host
            .local_player()
            .is_some_and(|me| me.entity().vehicle(host).is_none());
    }
    fn vehicle_can_sprint(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::VehicleCanSprintEvent,
    ) {
        assert!(!event.can_sprint, "a boat cannot");
        event.can_sprint = event.vehicle.kind(host).is_some();
    }
}

fn with_rower(test: impl FnOnce()) {
    let mods = vec![mod_api::ModEntry::new("rower", Box::new(Rower))].into();
    mod_platform::testing::with_mods(mods, test);
}

/// `LocalPlayer.rideTick`: `handsBusy` while a boat this player steers is paddled.
#[test]
#[ignore = "daily"]
fn a_mod_frees_the_hands_of_a_rower() {
    joined(|game| {
        add(game, 50, "minecraft:oak_boat", 0);
        assert!(!game.hands_busy());
        with_rower(|| assert!(game.hands_busy(), "the mod's own answer on foot"));
        board(game, 50);
        assert!(!game.hands_busy(), "sitting still");
        let forward = winit::keyboard::KeyCode::KeyW;
        game.keys
            .press(forward, horizon_client::held::Source::Agent);
        assert!(game.hands_busy(), "rowing");
        with_rower(|| assert!(!game.hands_busy()));
    });
}

/// `LocalPlayer.isSprintingPossible` asks `vehicleCanSprint` for a passenger, not the food.
#[test]
#[ignore = "daily"]
fn a_mod_lets_a_rider_sprint() {
    joined(|game| {
        add(game, 50, "minecraft:oak_boat", 0);
        board(game, 50);
        let sprints = |game: &mut Game<'_>, keys| {
            game.remote_ride(keys, 7).unwrap();
            game.player.as_ref().unwrap().sprinting
        };
        assert!(!sprints(game, keys(true, true)));
        with_rower(|| {
            assert!(!sprints(game, keys(true, false)), "no sprint key");
            assert!(sprints(game, keys(true, true)));
            assert!(sprints(game, keys(true, false)), "it goes on");
            assert!(
                !sprints(game, keys(false, false)),
                "until forward is let go"
            );
            assert!(sprints(game, keys(true, true)));
        });
        assert!(!sprints(game, keys(true, true)), "without the mod it stops");
    });
}

/// `ClientPacketListener.handleMountScreenOpen`: the screen is over the mount the packet names.
#[test]
#[ignore = "daily"]
fn a_client_reads_whose_inventory_screen_is_open() {
    use mod_api::prelude::ScreensClientHost;
    joined(|game| {
        add(game, 50, "minecraft:horse", 0);
        assert_eq!(ScreensClientHost::screen_entity(game), None);
        assert!(game.open_remote_mount_menu(50, 0));
        let horse = game.entity(50);
        assert!(horse.is_some());
        assert_eq!(ScreensClientHost::screen_entity(game), horse);
        game.close_container();
        game.set_screen(crate::game::Screen::Playing);
        assert_eq!(ScreensClientHost::screen_entity(game), None);
    });
}

/// A horse walks through the leaves a mod excludes, at the pace of a block it is stuck in, and
/// stops where a box it carries meets a block.
#[test]
#[ignore = "daily"]
fn a_mod_changes_what_stops_the_ridden_mount() {
    joined(|game| {
        let chunk = std::sync::Arc::new(horizon_client::chunk::Chunk::empty(0, 0));
        game.world.chunks.insert((0, 0), chunk);
        let state = |name: &str| game.pack.assets.registry.default_state(name).unwrap();
        let (stone, leaves) = (state("minecraft:stone"), state("minecraft:oak_leaves"));
        for (x, z) in (0..16).flat_map(|x| (0..16).map(move |z| (x, z))) {
            game.world.set(x, 63, z, stone).unwrap();
            if z == 8 {
                game.world.set(x, 64, z, leaves).unwrap();
                game.world.set(x, 65, z, leaves).unwrap();
            }
        }
        add(game, 50, "minecraft:horse", 0);
        let refused = Err(mod_api::CollisionExclusionsError::Stale);
        assert_eq!(game.set_vehicle_collision_exclusions(&[]), refused);
        assert_eq!(game.set_vehicle_carried_boxes(&[]), refused);
        assert!(!game.make_vehicle_stuck_in_block([0.9, 1.5, 0.9]));
        let i = game.mobs.iter().position(|m| m.id == 50).unwrap();
        game.mobs[i].extra.set_saddled(true);
        board(game, 50);
        assert!(game.driven_mount().is_some());
        // Its half width, 1.3964844 / 2, from the leaves at z 8.
        let half = f64::from(game.mobs[i].width()) / 2.0;
        let walk = |game: &mut Game<'_>, dz: f64| {
            let mount = &mut game.mobs[i];
            mount.position = Vec3::new(8.5, 64.0, 7.0);
            mount.velocity = Vec3::new(0.0, 0.0, dz);
            mount.on_ground = true;
            let mut mount = game.mobs[i].clone();
            let mut lent = horizon_client::health::LentLevel::take(&mut game.world);
            let hooks = game.damage_hooks.client_side();
            let base = game.mob_world_base(&[]);
            let registry = game.pack.assets.registry;
            let mut level = horizon_client::health::DamageLevel::lent(
                &game.world,
                registry,
                &mut lent,
                None,
                None,
                &hooks,
            )
            .on_client(true);
            mount.do_move(&base, &mut level, &mut Vec::new(), &mut Default::default());
            drop(level);
            lent.give_back(&mut game.world);
            mount.position.z
        };
        assert!(
            (walk(game, 0.5) - (8.0 - half)).abs() < 1.0e-6,
            "leaves stop it"
        );
        let wall = [[0.0, 64.0, 8.0, 16.0, 66.0, 9.0]];
        assert_eq!(game.set_vehicle_collision_exclusions(&wall), Ok(()));
        assert!((walk(game, 0.5) - 7.5).abs() < 1.0e-9);
        assert!(game.make_vehicle_stuck_in_block([0.9, 1.5, 0.9]));
        assert!((walk(game, 0.5) - 7.45).abs() < 1.0e-9);
        game.mobs[i].stuck_multiplier = Vec3::ZERO;
        // A rider's box over its head, a block of stone in its way.
        game.world.set(8, 67, 8, stone).unwrap();
        assert!((walk(game, 0.5) - 7.5).abs() < 1.0e-9, "over the horse");
        let rider = [[-0.3, 2.0, -0.3, 0.3, 3.8, 0.3]];
        assert_eq!(game.set_vehicle_carried_boxes(&rider), Ok(()));
        assert!(
            (walk(game, 0.8) - 7.7).abs() < 1.0e-9,
            "the rider's box meets it"
        );
        assert_eq!(game.set_vehicle_carried_boxes(&[]), Ok(()));
        assert!((walk(game, 0.8) - 7.8).abs() < 1.0e-9);
    });
}

/// `Entity.getTeam` and `TamableAnimal.getOwner` from what the server sent: this client's player
/// and another one by name, a pig by its UUID, a wolf's owner from its synced data.
#[test]
#[ignore = "daily"]
fn a_client_reads_teams_and_a_pets_owner() {
    use horizon_protocol::entity_data::{Value, serializer};
    joined(|game| {
        for (id, kind) in [
            (50, "minecraft:pig"),
            (51, "minecraft:pig"),
            (52, "minecraft:wolf"),
        ] {
            add(game, id, kind, 0);
        }
        let remote = game.remote.as_mut().unwrap();
        (remote.profile, remote.profile_name) = (42, "reader".into());
        remote.level_players.insert(51, 51);
        remote.level_player_names.insert(51, "alice".into());
        let pig = horizon_protocol::crypto::uuid_string(50);
        let text = || horizon_core::nbt::Tag::String("red".into());
        game.handle_packet(C::SetPlayerTeam(play::SetPlayerTeam {
            name: "red".into(),
            method: 0,
            parameters: Some(play::TeamParameters {
                display_name: text(),
                prefix: text(),
                suffix: text(),
                name_tag_visibility: 0,
                collision_rule: 0,
                color: None,
                options: 2,
            }),
            players: vec!["reader".into(), "alice".into(), pig],
        }))
        .unwrap();
        for (id, team) in [(ME, true), (50, true), (51, true), (52, false)] {
            let read = game.entity_team(game.entity(id as u32).unwrap());
            let read = read.map(|team| (team.name, team.allow_friendly_fire));
            assert_eq!(read, team.then(|| ("red".to_owned(), false)), "{id}");
        }
        let wolf = game.living(game.entity(52).unwrap()).unwrap();
        assert_eq!(game.living_owner(wolf), None);
        let me = game.remote.as_ref().unwrap().profile;
        game.handle_packet(C::SetEntityData(play::SetEntityData {
            id: 52,
            values: vec![
                (18, serializer::BYTE, Value::Byte(4)),
                (
                    19,
                    serializer::OPTIONAL_LIVING_ENTITY_REFERENCE,
                    Value::OptUuid(Some(me)),
                ),
            ],
        }))
        .unwrap();
        assert_eq!(game.living_owner(wolf), Some(me));
        let team = game.entity_team(wolf.entity()).unwrap();
        assert_eq!(team.name, "red", "a pet is on its owner's team");
    });
}

/// `getViewVector`, `getBbWidth`, `getBbHeight` and `tickCount` of the client's own copy.
#[test]
#[ignore = "daily"]
fn a_client_reads_an_entitys_look_size_and_ticks() {
    joined(|game| {
        add(game, 50, "minecraft:pig", 0);
        let pig = game.entity(50).unwrap();
        assert_eq!(game.entity_view_vector(pig), Some([0.0, 0.0, 1.0]));
        let [width, height] = game.entity_dimensions(pig).unwrap();
        assert!((width - 0.9).abs() < 1e-6 && (height - 0.9).abs() < 1e-6);
        let start = game.entity_tick_count(pig).unwrap();
        for _ in 0..3 {
            game.tick_remote_entities(true);
        }
        assert_eq!(game.entity_tick_count(pig), Some(start + 3));
        let me = game.entity(ME as u32).unwrap();
        assert_eq!(game.entity_tick_count(me), None);
        assert!(game.entity_view_vector(me).is_some() && game.entity_dimensions(me).is_some());
    });
}
