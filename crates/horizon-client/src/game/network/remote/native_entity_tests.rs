//! A window joined to a server through memory, fed the server's packets as
//! it would receive them: what its native mods read of the entities and the
//! menu the server showed it.
use crate::game::{
    Audio, Game, Options, Progress, Settings, execution_role::ExecutionRole, load_resources,
};
use horizon_core::nbt::Tag;
use horizon_protocol::entity_data::Value;
use horizon_protocol::item::{Component, Stack, component};
use horizon_protocol::packets::play::{self, Clientbound as C};
use mod_api::EquipmentSlot;

fn spawn(dimension: &str) -> play::SpawnInfo {
    play::SpawnInfo {
        dimension_type: 0,
        dimension: dimension.into(),
        seed: 1,
        game_type: 0,
        previous_game_type: None,
        debug: false,
        flat: false,
        last_death: None,
        portal_cooldown: 0,
        sea_level: 63,
    }
}

#[test]
#[ignore = "daily"]
fn a_client_reads_the_entities_and_menu_the_server_shows_it() {
    let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    // Populate the same Parts registry epoch that the resource fixture will use.
    crate::game::api_values::register_game_keys([]);
    crate::game::mods::register_iterated_registries(&root).unwrap();
    let settings = Settings::default();
    let loaded = load_resources(
        horizon_assets::resource_source::ResourceRoot::directory(root.clone()),
        Vec::new(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        ExecutionRole::Client,
        &Progress::new(),
        &mut |_, _| unreachable!(),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&horizon_assets::resource_source::ResourceSource::directory(
            root.to_path_buf(),
        )),
        None,
    )
    .unwrap();
    {
        let _phase = mod_api::__private::PhaseOwner::scope(mod_api::__private::ModPhase::Setup);
        assert_eq!(
            mod_api::prelude::ClientViewClientHost::local_item_use(&game),
            None
        );
    }
    let (pipe, _server) = horizon_protocol::connection::Pipe::pair();
    game.connect_local(pipe, "Steve").unwrap();
    let builtin = game.remote.as_ref().unwrap().builtin.clone();
    let id = |registry: &str, name: &str| builtin.get(registry).unwrap().id(name).unwrap();
    let item = |name: &str| id("minecraft:item", name);
    let add = |entity: i32, uuid: u128, kind: &str, position: [f64; 3]| {
        C::AddEntity(play::AddEntity {
            id: entity,
            uuid,
            kind: id("minecraft:entity_type", kind),
            position,
            velocity: [0.0; 3],
            pitch: 0,
            yaw: 64,
            head_yaw: 64,
            data: 0,
        })
    };
    // No client level yet: no handle.
    assert_eq!(game.entity(20), None);
    game.handle_packet(C::Login(play::Login {
        player_id: 7,
        hardcore: false,
        levels: vec!["minecraft:overworld".into(), "minecraft:the_nether".into()],
        max_players: 20,
        chunk_radius: 8,
        simulation_distance: 8,
        reduced_debug_info: false,
        show_death_screen: true,
        limited_crafting: false,
        spawn: spawn("minecraft:overworld"),
        online_mode: false,
        enforces_secure_chat: false,
    }))
    .unwrap();

    // The window's own player, once the server's first teleport made it.
    game.handle_packet(C::PlayerPosition(play::PlayerPosition {
        teleport: 1,
        position: [0.5, 65.0, 0.5],
        delta: [0.0; 3],
        yaw: 45.0,
        pitch: 10.0,
        relatives: 0,
    }))
    .unwrap();
    let me = game.entity(7).expect("the own player");
    assert_eq!(
        game.entity_kind(me).map(|kind| kind.id(&game)).as_deref(),
        Some("minecraft:player")
    );
    assert_eq!(game.entity_position(me), Some([0.5, 65.0, 0.5]));
    assert_eq!(game.entity_rotation(me), Some([45.0, 10.0]));
    // Entity.onGround on a client: its own player's, from its own movement.
    game.player.as_mut().unwrap().ground.on_ground = true;
    assert_eq!(game.entity_on_ground(me), Some(true));
    game.player.as_mut().unwrap().ground.on_ground = false;
    assert_eq!(game.entity_on_ground(me), Some(false));
    // The profile the login named (the net thread's `Joined`).
    game.remote.as_mut().unwrap().profile_name = "Steve".into();
    assert_eq!(
        me.name(&game as &dyn mod_api::ClientHost).as_deref(),
        Some("Steve")
    );
    // Its team goes by that name too: `Entity.isInvisibleTo` of a team mate asks it.
    assert!(game.player_team().is_none());
    game.score.board.add_team("mates");
    game.score.board.add_to_team("Steve", "mates");
    assert_eq!(game.player_team().map(|t| t.name.as_str()), Some("mates"));

    // An armor stand with a custom name and a helmet.
    let uuid = 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff;
    game.handle_packet(add(20, uuid, "minecraft:armor_stand", [1.5, 64.0, 2.5]))
        .unwrap();
    game.handle_packet(C::SetEntityData(play::SetEntityData {
        id: 20,
        values: vec![(2, 6, Value::OptText(Some(Tag::String("Greeter".into()))))],
    }))
    .unwrap();
    game.handle_packet(C::SetEquipment(play::SetEquipment {
        id: 20,
        slots: vec![(5, Some(Stack::new(item("minecraft:diamond_helmet"), 1)))],
    }))
    .unwrap();
    let stand = game.entity(20).expect("the stand is tracked");
    assert_eq!(
        game.entity_kind(stand)
            .map(|kind| kind.id(&game))
            .as_deref(),
        Some("minecraft:armor_stand")
    );
    assert_eq!(game.entity_position(stand), Some([1.5, 64.0, 2.5]));
    assert_eq!(game.entity_block_position(stand), Some([1, 64, 2]));
    assert_eq!(game.entity_rotation(stand), Some([90.0, 0.0]));
    assert_eq!(game.entity_uuid(stand), Some(uuid));
    // The same UUID from a client hook's `&dyn ClientHost`, no `&mut` needed.
    assert_eq!(
        stand.known_uuid(&game as &dyn mod_api::ClientHost),
        Some(uuid)
    );
    assert_eq!(
        stand.name(&game as &dyn mod_api::ClientHost).as_deref(),
        Some("Greeter")
    );
    // LivingEntity.getItemBySlot on a client: what handleSetEquipment told.
    let living = game.living(stand).expect("a stand is a living entity");
    assert_eq!(
        game.living_equipment(living, EquipmentSlot::Head)
            .map(|s| s.item.to_string())
            .as_deref(),
        Some("minecraft:diamond_helmet")
    );
    // A client knows no saved data or tags, and changes nothing itself.
    assert_eq!(game.entity_nbt(stand), None);
    assert_eq!(game.entity_tags(stand), None);
    assert!(!game.entity_add_tag(stand, "seen"));
    assert!(!game.entity_set_velocity(stand, [0.0, 1.0, 0.0]));

    // An entity the client keeps no list of its own for: its type and
    // where the server put it.
    game.handle_packet(add(21, 5, "minecraft:text_display", [4.0, 70.0, -3.0]))
        .unwrap();
    let display = game.entity(21).expect("the display is tracked");
    assert_eq!(
        game.entity_kind(display)
            .map(|kind| kind.id(&game))
            .as_deref(),
        Some("minecraft:text_display")
    );
    assert_eq!(game.entity_position(display), Some([4.0, 70.0, -3.0]));
    assert_eq!(game.entity_uuid(display), Some(5));
    assert_eq!(game.entity(99), None);

    // Another living entity (another player is one too): the flag of the
    // server's last move packet (handleMoveEntity's setOnGround).
    game.handle_packet(add(23, 23, "minecraft:zombie", [5.5, 64.0, 5.5]))
        .unwrap();
    let zombie = game.entity(23).expect("the zombie is tracked");
    for on_ground in [true, false] {
        game.handle_packet(C::MoveEntityRot(play::MoveEntityRot(play::MoveEntity {
            id: 23,
            delta: None,
            rotation: Some((64, 0)),
            on_ground,
        })))
        .unwrap();
        assert_eq!(game.entity_on_ground(zombie), Some(on_ground));
    }

    // Another player sneaking: Entity.isCrouching is the synced DATA_POSE (5, CROUCHING),
    // isShiftKeyDown the shared flags' FLAG_SHIFT_KEY_DOWN (0x02), as its client copy reads them.
    game.handle_packet(add(24, 24, "minecraft:player", [6.5, 64.0, 6.5]))
        .unwrap();
    let other = game.entity(24).expect("the other player is tracked");
    assert_eq!(game.entity_pose(other), Some("standing"));
    assert_eq!(game.entity_is_crouching(other), Some(false));
    game.handle_packet(C::SetEntityData(play::SetEntityData {
        id: 24,
        values: vec![(0, 0, Value::Byte(0x02)), (6, 20, Value::Id(5))],
    }))
    .unwrap();
    assert_eq!(game.entity_pose(other), Some("crouching"));
    assert_eq!(game.entity_is_crouching(other), Some(true));
    assert_eq!(game.entity_is_shift_key_down(other), Some(true));
    // Not Enough Animations reads every player it animates: another player's sprinting
    // (FLAG_SPRINTING 0x08), its effects, its swing, its item use (DATA_LIVING_ENTITY_FLAGS)
    // and whether it climbs, from what the server synced.
    let living = game
        .living(other)
        .expect("another player is a living entity on a client");
    assert_eq!(game.entity_is_sprinting(other), Some(false));
    assert_eq!(game.living_effects(living).map(|e| e.len()), Some(0));
    assert_eq!(game.living_item_use_remaining(living), Some(0));
    assert_eq!(game.living_swing_state(living).map(|s| s.0), Some(false));
    assert_eq!(game.living_is_climbing(living), Some(false));
    game.handle_packet(C::SetEntityData(play::SetEntityData {
        id: 24,
        values: vec![(0, 0, Value::Byte(0x08)), (8, 0, Value::Byte(0x01))],
    }))
    .unwrap();
    assert_eq!(game.entity_is_sprinting(other), Some(true));
    assert_eq!(
        game.living_used_item_hand(living),
        Some(mod_api::Hand::Main)
    );
    game.handle_packet(C::UpdateMobEffect(play::UpdateMobEffect {
        id: 24,
        effect: id("minecraft:mob_effect", "minecraft:fire_resistance"),
        amplifier: 0,
        duration: 600,
        flags: 2,
    }))
    .unwrap();
    let effects = game.living_effects(living).unwrap();
    assert_eq!(
        effects
            .iter()
            .map(|e| (e.duration, e.amplifier))
            .collect::<Vec<_>>(),
        [(600, 0)]
    );
    game.handle_packet(C::SwingAnimation(play::SwingAnimation {
        id: 24,
        hand: 1,
        kind: 0,
        duration: 6,
    }))
    .unwrap();
    assert_eq!(
        game.living_swing_state(living),
        Some((true, 0, mod_api::Hand::Off)),
        "the off hand's swing has begun"
    );
    // LivingEntity.isBlocking of another player: the client counts the use itself, and a
    // shield blocks after its 5 ticks (`block_delay_seconds` 0.25).
    game.handle_packet(C::SetEquipment(play::SetEquipment {
        id: 24,
        slots: vec![(1, Some(Stack::new(item("minecraft:shield"), 1)))],
    }))
    .unwrap();
    game.handle_packet(C::SetEntityData(play::SetEntityData {
        id: 24,
        // DATA_LIVING_ENTITY_FLAGS: using, in the off hand. DATA_PLAYER_ABSORPTION_ID.
        values: vec![(8, 0, Value::Byte(0x03)), (17, 3, Value::Float(4.0))],
    }))
    .unwrap();
    assert_eq!(game.living_absorption(living), Some(4.0));
    for (counted, blocks) in [(5, false), (6, true)] {
        let copy = game.mobs.iter_mut().find(|m| m.id == 24).unwrap();
        copy.extra.using_item = counted;
        assert_eq!(game.living_is_blocking(living), Some(blocks), "{counted}");
    }
    assert_eq!(game.living_is_sleeping(living), Some(false));
    assert_eq!(game.living_is_gliding(living), Some(false));

    // A mob: its health (DATA_HEALTH_ID), what it wears and holds, and its attributes. An
    // attribute nothing synced has the type's default (Monster's 3 attack damage).
    let mob = game.living(zombie).expect("a mob is a living entity");
    game.handle_packet(C::SetEntityData(play::SetEntityData {
        id: 23,
        values: vec![(9, 3, Value::Float(12.5))],
    }))
    .unwrap();
    game.handle_packet(C::SetEquipment(play::SetEquipment {
        id: 23,
        slots: vec![
            (0, Some(Stack::new(item("minecraft:iron_sword"), 1))),
            (4, Some(Stack::new(item("minecraft:diamond_chestplate"), 1))),
        ],
    }))
    .unwrap();
    let registry_id = |name: &str| {
        let catalog = &game.motion.attributes;
        catalog.id(name).unwrap().registry_id()
    };
    let synced = |name: &str, base: f64, modifiers: &[(&str, f64, i32)]| play::AttributeSnapshot {
        attribute: registry_id(name),
        base,
        modifiers: modifiers
            .iter()
            .map(|(id, amount, operation)| play::AttributeModifier {
                id: (*id).into(),
                amount: *amount,
                operation: *operation,
            })
            .collect(),
    };
    let first = vec![
        synced("minecraft:max_health", 20.0, &[("test:tough", 0.5, 2)]),
        synced(
            "minecraft:armor",
            2.0,
            &[("minecraft:armor.chestplate", 8.0, 0)],
        ),
    ];
    // A later packet names only what changed.
    let second = vec![synced("minecraft:max_health", 24.0, &[])];
    game.handle_packet(C::UpdateAttributes(play::UpdateAttributes {
        id: 23,
        values: first,
    }))
    .unwrap();
    assert_eq!(game.living_health(mob), Some(12.5));
    assert_eq!(game.living_alive(mob), Some(true));
    assert_eq!(game.living_max_health(mob), Some(30.0));
    let value = |game: &Game<'_>, name: &str| {
        (
            game.living_attribute_value(mob, name),
            game.living_attribute_base(mob, name),
        )
    };
    assert_eq!(
        value(&game, "minecraft:max_health"),
        (Some(30.0), Some(20.0))
    );
    assert_eq!(value(&game, "minecraft:armor"), (Some(10.0), Some(2.0)));
    assert_eq!(
        value(&game, "minecraft:attack_damage"),
        (Some(3.0), Some(3.0))
    );
    let worn = game
        .living_attribute_modifiers(mob, "minecraft:armor")
        .unwrap();
    assert_eq!(worn.len(), 1);
    assert_eq!(
        (worn[0].id.to_string().as_str(), worn[0].amount),
        ("minecraft:armor.chestplate", 8.0)
    );
    game.handle_packet(C::UpdateAttributes(play::UpdateAttributes {
        id: 23,
        values: second,
    }))
    .unwrap();
    assert_eq!(
        value(&game, "minecraft:max_health"),
        (Some(24.0), Some(24.0))
    );
    assert_eq!(value(&game, "minecraft:armor"), (Some(10.0), Some(2.0)));
    let held = |game: &Game<'_>, slot| game.living_equipment(mob, slot).map(|s| s.item.to_string());
    assert_eq!(
        held(&game, EquipmentSlot::MainHand).as_deref(),
        Some("minecraft:iron_sword")
    );
    assert_eq!(
        held(&game, EquipmentSlot::Chest).as_deref(),
        Some("minecraft:diamond_chestplate")
    );
    assert_eq!(held(&game, EquipmentSlot::Saddle), None);
    assert_eq!(game.living_absorption(mob), None, "not synced");
    // Only its own player: the client writes nothing of another entity's.
    assert!(!game.living_set_health(mob, 1.0));
    assert!(!game.living_set_client_attribute_base(mob, "minecraft:armor", 0.0));
    // A mob's pose is its species' synced one; a zombie has none and stands.
    assert_eq!(game.entity_pose(zombie), Some("standing"));
    assert_eq!(game.entity_is_shift_key_down(zombie), Some(false));

    // Leashable.getLeashHolder on a client: the holder handleEntityLinkPacket named.
    assert_eq!(
        game.entity_leash_holder(zombie),
        Some(mod_api::LeashHolder::Unleashed)
    );
    game.handle_packet(C::SetEntityLink(play::SetEntityLink {
        source: 23,
        dest: 7,
    }))
    .unwrap();
    assert_eq!(
        game.entity_leash_holder(zombie),
        Some(mod_api::LeashHolder::Entity(me))
    );
    // The rope's start: the zombie's getLeashOffset (0, eye height 1.74, 0.4 of its 0.6
    // width) turned by its body yaw, here 0, from its feet.
    if let Some(m) = game.mobs.iter_mut().find(|m| m.id == 23) {
        m.body_yaw = 0.0;
        m.previous_body_yaw = 0.0;
        m.previous = m.position;
    }
    let close = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
    let start = game.entity_leash_attach_point(zombie, 0.5).unwrap();
    assert!(close(start, [5.5, 65.74, 5.74]), "{start:?}");
    // A mob holding a lead holds it at 0.7 of its eye height (Entity.getRopeHoldPosition).
    let held = game.entity_rope_hold_position(zombie, 0.5).unwrap();
    assert!(close(held, [5.5, 64.0 + 1.74 * 0.7, 5.5]), "{held:?}");
    assert!(game.entity_rope_hold_position(me, 1.0).is_some());
    assert_eq!(game.entity_leash_attach_point(me, 1.0), None);

    // Client mods can read the actual vehicle and type, including the local
    // player's predicted ride and the other passengers the server reports.
    game.handle_packet(add(22, 22, "minecraft:oak_boat", [3.5, 64.0, 3.5]))
        .unwrap();
    let boat = game.entity(22).expect("the boat is tracked");
    assert_eq!(
        game.entity_kind(boat).map(|kind| kind.id(&game)).as_deref(),
        Some("minecraft:oak_boat")
    );
    assert_eq!(game.entity_vehicle(me), None);
    assert_eq!(game.entity_vehicle(stand), None);
    game.remote_set_passengers(22, &[7, 20]);
    assert_eq!(game.entity_vehicle(me), Some(boat));
    assert_eq!(game.entity_vehicle(stand), Some(boat));
    // The client's own vehicle motion, pose and speed are already exposed
    // through the generic entity reads, without a boat-specific API.
    assert!(game.entity_position(boat).is_some());
    assert!(game.entity_rotation(boat).is_some());
    assert!(game.entity_velocity(boat).is_some());

    // Entity.getControllingPassenger on a client: the player at the front of a boat, not a
    // stand (AbstractBoat); a mob on a mob (Mob); on an animal, a player whose mount is ready.
    assert_eq!(game.entity_controlling_passenger(boat), game.living(me));
    game.remote_set_passengers(22, &[20, 7]);
    assert_eq!(game.entity_controlling_passenger(boat), None);
    for (id, kind) in [(25, "minecraft:pig"), (26, "minecraft:horse")] {
        game.handle_packet(add(id, id as u128, kind, [6.5, 64.0, 6.5]))
            .unwrap();
        let mount = game.entity(id as u32).unwrap();
        game.remote_set_passengers(id as i32, &[23]);
        assert_eq!(
            game.entity_controlling_passenger(mount),
            game.living(zombie)
        );
        game.remote_set_passengers(id as i32, &[24]);
        assert_eq!(game.entity_controlling_passenger(mount), None, "{kind}");
        game.handle_packet(C::SetEquipment(play::SetEquipment {
            id: id as i32,
            slots: vec![(7, Some(Stack::new(item("minecraft:saddle"), 1)))],
        }))
        .unwrap();
        // A saddled horse is steered as it is, a saddled pig with the stick in a hand.
        let steered = game.living(other).filter(|_| kind != "minecraft:pig");
        assert_eq!(game.entity_controlling_passenger(mount), steered, "{kind}");
        game.handle_packet(C::SetEquipment(play::SetEquipment {
            id: 24,
            slots: vec![(1, Some(Stack::new(item("minecraft:carrot_on_a_stick"), 1)))],
        }))
        .unwrap();
        assert_eq!(game.entity_controlling_passenger(mount), game.living(other));
        game.remote_set_passengers(id as i32, &[]);
        assert_eq!(game.entity_controlling_passenger(mount), None);
        game.handle_packet(C::SetEquipment(play::SetEquipment {
            id: 24,
            slots: vec![(1, None)],
        }))
        .unwrap();
    }

    game.remote_set_passengers(22, &[]);
    assert_eq!(game.entity_vehicle(me), None);
    assert_eq!(game.entity_vehicle(stand), None);
    // A retained relationship cannot resolve a vehicle the client lacks.
    game.remote
        .as_mut()
        .unwrap()
        .passenger_vehicles
        .insert(20, 999);
    assert_eq!(game.entity_vehicle(stand), None);
    game.remote.as_mut().unwrap().passenger_vehicles.remove(&20);

    // Before the chest opens, the player's inventory menu is current.
    let player = game.local_player().unwrap();
    let inventory = game.player_container_menu(player).unwrap();
    assert_eq!(game.menu_slot_count(inventory), Some(46));
    // A chest the server opened, by its slot numbers: the chest's 9,
    // then the inventory's 27, then the hotbar's 9.
    game.handle_packet(C::OpenScreen(play::OpenScreen {
        container: 3,
        menu: id("minecraft:menu", "minecraft:generic_9x1"),
        title: Tag::String("Loot".into()),
    }))
    .unwrap();
    let mut named = Stack::new(item("minecraft:diamond"), 2);
    named.added.push((
        component::CUSTOM_NAME,
        Component::Text(Tag::String("Gem".into())),
    ));
    let mut items = vec![None; 45];
    items[0] = Some(named);
    items[36] = Some(Stack::new(item("minecraft:stone"), 5));
    game.handle_packet(C::ContainerSetContent(play::ContainerSetContent {
        container: 3,
        state: 1,
        items,
        carried: None,
    }))
    .unwrap();
    let menu = game
        .player_container_menu(player)
        .expect("a server menu is open");
    assert_eq!(game.menu_slot_count(inventory), None);
    assert_eq!(game.menu_slot_count(menu), Some(45));
    let gem = game
        .menu_slot(menu, 0)
        .flatten()
        .expect("the chest's first slot");
    assert_eq!((&*gem.item, gem.count), ("minecraft:diamond", 2));
    assert_eq!(gem.custom_name().as_deref(), Some("Gem"));
    assert_eq!(game.menu_slot(menu, 1), Some(None));
    let stone = game
        .menu_slot(menu, 36)
        .flatten()
        .expect("the hotbar's first slot");
    assert_eq!((&*stone.item, stone.count), ("minecraft:stone", 5));
    // The hotbar's first slot is the player's inventory slot 0.
    assert_eq!(game.inventory[0].as_ref().map(|s| s.count), Some(5));

    // SynchedEntityData.assignValues invokes each accessor callback before
    // applying the next value. The enderman only plays its stare sound when
    // the stared-at flag is already set at the DATA_CREEPY callback.
    use horizon_protocol::entity_data::serializer;
    game.handle_packet(add(31, 31, "minecraft:enderman", [3.0, 64.0, 0.0]))
        .unwrap();
    game.handle_packet(add(32, 32, "minecraft:enderman", [4.0, 64.0, 0.0]))
        .unwrap();
    game.audio.heard.clear();
    game.audio.capture = Some(Vec::new());
    let metadata = |id, values| C::SetEntityData(play::SetEntityData { id, values });
    let creepy = |value| (17, serializer::BOOLEAN, Value::Bool(value));
    let stared = |value| (18, serializer::BOOLEAN, Value::Bool(value));
    game.handle_packet(metadata(31, vec![creepy(true), stared(true)]))
        .unwrap();
    assert_eq!(
        game.audio.heard.get("minecraft:entity.enderman.stare"),
        None
    );
    game.handle_packet(metadata(32, vec![stared(true), creepy(true)]))
        .unwrap();
    assert_eq!(
        game.audio.heard.get("minecraft:entity.enderman.stare"),
        Some(&1)
    );
    game.handle_packet(metadata(32, vec![creepy(false), stared(false)]))
        .unwrap();
    assert_eq!(
        game.audio.heard.get("minecraft:entity.enderman.stare"),
        Some(&1)
    );
    game.mobs.iter_mut().find(|mob| mob.id == 31).unwrap().age = 400;
    game.handle_packet(metadata(31, vec![creepy(false), stared(false)]))
        .unwrap();
    assert_eq!(
        game.audio.heard.get("minecraft:entity.enderman.stare"),
        Some(&2)
    );
    assert!(game.audio.capture.as_ref().unwrap().is_empty());

    // A new client level: the handles of the old one read as None.
    game.handle_packet(C::Respawn(play::Respawn {
        spawn: spawn("minecraft:the_nether"),
        keep: 0,
    }))
    .unwrap();
    assert_eq!(game.entity_position(stand), None);
    assert_eq!(game.entity_kind(display), None);
    assert_eq!(game.entity_vehicle(me), None);
}

/// #8589: the server sends entity event 42 (the raid sweat) for a villager;
/// the client must draw the particles, as it does for the events it let
/// through before. An event with no particle table row (2) draws nothing.
#[test]
#[ignore = "daily"]
fn a_villager_raid_sweat_event_draws_particles() {
    let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let settings = Settings::default();
    let loaded = load_resources(
        horizon_assets::resource_source::ResourceRoot::directory(root.clone()),
        Vec::new(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        ExecutionRole::Client,
        &Progress::new(),
        &mut |_, _| unreachable!(),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&horizon_assets::resource_source::ResourceSource::directory(
            root.to_path_buf(),
        )),
        None,
    )
    .unwrap();
    let (pipe, _server) = horizon_protocol::connection::Pipe::pair();
    game.connect_local(pipe, "Steve").unwrap();
    let builtin = game.remote.as_ref().unwrap().builtin.clone();
    let kind = builtin
        .get("minecraft:entity_type")
        .unwrap()
        .id("minecraft:villager")
        .unwrap();
    game.handle_packet(C::Login(play::Login {
        player_id: 7,
        hardcore: false,
        levels: vec!["minecraft:overworld".into()],
        max_players: 20,
        chunk_radius: 8,
        simulation_distance: 8,
        reduced_debug_info: false,
        show_death_screen: true,
        limited_crafting: false,
        spawn: spawn("minecraft:overworld"),
        online_mode: false,
        enforces_secure_chat: false,
    }))
    .unwrap();
    game.handle_packet(C::PlayerPosition(play::PlayerPosition {
        teleport: 1,
        position: [0.5, 65.0, 0.5],
        delta: [0.0; 3],
        yaw: 45.0,
        pitch: 10.0,
        relatives: 0,
    }))
    .unwrap();
    game.handle_packet(C::AddEntity(play::AddEntity {
        id: 21,
        uuid: 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff,
        kind,
        // Within 32 blocks of the camera, which starts at the origin: the
        // particle engine drops a particle farther away than that.
        position: [1.5, 1.0, 2.5],
        velocity: [0.0; 3],
        pitch: 0,
        yaw: 64,
        head_yaw: 64,
        data: 0,
    }))
    .unwrap();
    // `len` counts only particles already ticked in; `made` counts every
    // particle created, which is what the event handler does at once.
    let made = |g: &Game| g.particles.made().values().sum::<u64>();
    let before = made(&game);
    game.handle_packet(C::EntityEvent(play::EntityEvent { id: 21, event: 2 }))
        .unwrap();
    assert_eq!(made(&game), before, "event 2 has no particle row");
    game.handle_packet(C::EntityEvent(play::EntityEvent { id: 21, event: 42 }))
        .unwrap();
    assert!(made(&game) > before, "event 42 draws the sweat");
}

impl super::Remote {
    /// Lists this client's own player with `latency`, as the server's player info update does.
    pub(in crate::game) fn list_self(&mut self, latency: i32) {
        let mut me = horizon_client::tab_list::TabPlayer::new(self.profile, "SessionReadTest");
        me.latency = latency;
        self.tab_players.insert(self.profile, me);
    }
}

// The mods' general entities on the wire.
#[path = "general_entity_tests.rs"]
mod general_entity_tests;
