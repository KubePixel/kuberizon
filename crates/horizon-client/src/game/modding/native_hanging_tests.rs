//! `entity_set_hanging_direction` and `entity_set_item_frame_rotation` on a server: a frame and a
//! painting turn and their bounds follow, a painting refuses up and down, a frame's item turns
//! with vanilla's wrap, and another kind is refused.
use super::native_entity_refs::tests::with_game;
use horizon_client::entities::{ItemFrame, Painting};
use horizon_core::geometry::Direction;

const FRAME: u32 = 900;
const PAINTING: u32 = 901;

/// A server's game with a south-facing item frame and painting hanging at 4, 70, 4 and 4, 70, 6.
fn with_hanging(test: impl FnOnce(&mut super::Game<'_>)) {
    with_game(|game| {
        game.options.dedicated = Some(Vec::new());
        with_hanging_in(game);
        test(game);
    });
}

fn with_hanging_in(game: &mut super::Game<'_>) {
    game.item_frames.push(ItemFrame {
        attachment_lifetime: Default::default(),
        join: Default::default(),
        id: FRAME,
        pos: [4, 70, 4],
        facing: 3,
        glow: false,
        item: None,
        rotation: 0,
        drop_chance: 1.0,
        fixed: false,
        invisible: false,
        custom_name: None,
        random: horizon_core::random::EntityRandom::own(horizon_core::random::LegacyRandom::new(0)),
        check_interval: 0,
    });
    game.paintings.push(Painting {
        attachment_lifetime: Default::default(),
        join: Default::default(),
        id: PAINTING,
        pos: [4, 70, 6],
        facing: 0,
        variant: "minecraft:kebab".into(),
        width: 1,
        height: 1,
        check_interval: 0,
    });
    game.next_entity = game.next_entity.max(PAINTING);
}

/// Which axes of a box are thin (a hanging entity's depth).
fn thin((lo, hi): ([f64; 3], [f64; 3])) -> [bool; 3] {
    std::array::from_fn(|axis| hi[axis] - lo[axis] < 0.1)
}

#[test]
#[ignore = "daily"]
fn a_frame_turns_to_every_direction_and_its_bounds_follow() {
    with_hanging(|game| {
        let frame = game.entity(FRAME).expect("the frame's handle");
        assert_eq!(thin(game.item_frames[0].bounds()), [false, false, true]);
        assert!(game.entity_set_hanging_direction(frame, Direction::West));
        assert_eq!(game.item_frames[0].facing, 4);
        assert_eq!(thin(game.item_frames[0].bounds()), [true, false, false]);
        assert!(game.entity_set_hanging_direction(frame, Direction::Up));
        assert_eq!(game.item_frames[0].facing, 1);
        assert_eq!(thin(game.item_frames[0].bounds()), [false, true, false]);
        assert!(game.entity_set_hanging_direction(frame, Direction::Down));
        assert_eq!(game.item_frames[0].facing, 0);
        assert!(game.entity_set_hanging_direction(frame, Direction::South));
        assert_eq!(game.item_frames[0].facing, 3);
        assert_eq!(game.entity_hanging_direction(frame), Some(Direction::South));
        assert!(game.entity_set_hanging_direction(frame, Direction::Up));
        assert_eq!(game.entity_hanging_direction(frame), Some(Direction::Up));
    });
}

#[test]
#[ignore = "daily"]
fn the_facing_is_read_back_and_other_kinds_answer_none() {
    with_hanging(|game| {
        let frame = game.entity(FRAME).expect("the frame's handle");
        let painting = game.entity(PAINTING).expect("the painting's handle");
        // Both start south (data value 3 for the frame, 0 for the painting).
        assert_eq!(game.entity_hanging_direction(frame), Some(Direction::South));
        assert_eq!(
            game.entity_hanging_direction(painting),
            Some(Direction::South)
        );
        assert!(game.entity_set_hanging_direction(painting, Direction::East));
        assert_eq!(
            game.entity_hanging_direction(painting),
            Some(Direction::East)
        );
        // A stale handle answers None, as a set does.
        let stale =
            mod_api::EntityRef::new(mod_api::WorldEpoch::new(frame.epoch().get() + 1), FRAME);
        assert_eq!(game.entity_hanging_direction(stale), None);
    });
}

#[test]
#[ignore = "daily"]
fn a_painting_turns_only_to_a_horizontal_direction() {
    with_hanging(|game| {
        let painting = game.entity(PAINTING).expect("the painting's handle");
        // Its 2D data value: south 0, west 1, north 2, east 3.
        assert!(game.entity_set_hanging_direction(painting, Direction::East));
        assert_eq!(game.paintings[0].facing, 3);
        assert_eq!(thin(game.paintings[0].bounds()), [true, false, false]);
        assert!(game.entity_set_hanging_direction(painting, Direction::North));
        assert_eq!(game.paintings[0].facing, 2);
        assert!(!game.entity_set_hanging_direction(painting, Direction::Up));
        assert!(!game.entity_set_hanging_direction(painting, Direction::Down));
        assert_eq!(
            game.paintings[0].facing, 2,
            "a refused direction changes nothing"
        );
    });
}

#[test]
#[ignore = "daily"]
fn a_frames_item_turns_with_vanillas_wrap_and_other_kinds_are_refused() {
    with_hanging(|game| {
        let frame = game.entity(FRAME).expect("the frame's handle");
        let painting = game.entity(PAINTING).expect("the painting's handle");
        assert!(game.entity_set_item_frame_rotation(frame, 5));
        assert_eq!(game.item_frames[0].rotation, 5);
        // ItemFrame.setRotation keeps `rotation % 8`.
        assert!(game.entity_set_item_frame_rotation(frame, 13));
        assert_eq!(game.item_frames[0].rotation, 5);
        assert!(game.entity_set_item_frame_rotation(frame, 8));
        assert_eq!(game.item_frames[0].rotation, 0);
        // A painting has no item to turn.
        assert!(!game.entity_set_item_frame_rotation(painting, 2));
    });
}

/// `Entity.isValid`: a frame is valid while it hangs, a stale handle never is.
#[test]
#[ignore = "daily"]
fn a_hanging_entity_is_valid_until_it_is_gone() {
    with_hanging(|game| {
        let frame = game.entity(FRAME).expect("the frame's handle");
        assert!(game.entity_is_valid(frame));
        let stale = mod_api::EntityRef::new(
            mod_api::WorldEpoch::new(frame.epoch().get().wrapping_add(1)),
            FRAME,
        );
        assert!(!game.entity_is_valid(stale));
        game.item_frames.clear();
        assert!(!game.entity_is_valid(frame));
    });
}

/// The facing (`HangingEntity.DATA_DIRECTION`, entry 8) the tracker holds for entity `id`: its
/// value, or the default it sends once the value is left out (`ServerEntity.sendDirtyEntityData`).
fn tracked_facing(game: &mut super::Game<'_>, id: u32) -> Option<i32> {
    use horizon_protocol::entity_data::Value;
    let mut states = horizon_client::lan::entity::States::default();
    game.lan_object_states(&mut states, false, 0);
    let state = states
        .as_slice()
        .iter()
        .find(|e| e.id == id as i32)
        .expect("the hanging entity is tracked");
    let entry = state
        .meta
        .iter()
        .chain(&state.defaults)
        .find(|m| m.0 == 8)?;
    match entry.2 {
        Value::Id(facing) => Some(facing),
        _ => None,
    }
}

#[test]
#[ignore = "daily"]
fn a_hanging_entity_turned_back_to_south_is_sent_south() {
    super::native_guest_turn_tests::with_guests(|game| {
        game.options.dedicated = Some(Vec::new());
        with_hanging_in(game);
        let frame = game.entity(FRAME).expect("the frame's handle");
        let painting = game.entity(PAINTING).expect("the painting's handle");
        for (entity, id, away) in [(frame, FRAME, 4), (painting, PAINTING, 4)] {
            assert!(game.entity_set_hanging_direction(entity, Direction::West));
            assert_eq!(tracked_facing(game, id), Some(away));
            // South is the default, left out of the entity's data: the clients still hold west
            // unless the default is sent.
            assert!(game.entity_set_hanging_direction(entity, Direction::South));
            assert_eq!(tracked_facing(game, id), Some(3));
        }
    });
}

#[test]
#[ignore = "daily"]
fn a_client_turns_its_painting_with_the_servers_direction() {
    use horizon_protocol::entity_data::{Value, serializer};
    super::native_entity_refs::tests::with_client_game(|game| {
        let (pipe, _server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(pipe, "Paintings").unwrap();
        with_hanging_in(game);
        let direction = |d| [(8, serializer::DIRECTION, Value::Id(d))];
        // West (3D value 4): the painting keeps its 2D value, 1.
        game.remote_object_data(PAINTING as i32, &direction(4));
        assert_eq!(game.paintings[0].facing, 1);
        // Up is no direction a painting takes: it stays.
        game.remote_object_data(PAINTING as i32, &direction(1));
        assert_eq!(game.paintings[0].facing, 1);
        // Back to south, the default the server sends: 0.
        game.remote_object_data(PAINTING as i32, &direction(3));
        assert_eq!(game.paintings[0].facing, 0);
    });
}

/// A listener that records the dimension `hanging_break` names, and keeps the frame.
struct BreakWatcher(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

#[mod_api::__subscriptions]
impl mod_api::Hooks for BreakWatcher {
    fn hanging_break(
        &self,
        _host: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::HangingBreakEvent<'_>,
    ) -> mod_api::Flow {
        self.0.lock().unwrap().push(event.dimension.to_owned());
        mod_api::Flow::Cancel
    }
}

/// `hanging_break` names the level the frame hangs in: a frame in the Nether reports
/// `minecraft:the_nether`, not the overworld.
#[test]
#[ignore = "daily"]
fn hanging_break_names_the_nether_it_happens_in() {
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "break-watcher",
        Box::new(BreakWatcher(seen.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        with_hanging(|game| {
            game.dim = super::Dim::Nether;
            assert!(!game.break_frame_by(0, None), "the listener kept the frame");
            assert_eq!(*seen.lock().unwrap(), vec!["minecraft:the_nether"]);
        });
    });
}

/// The variant (`Painting.DATA_PAINTING_VARIANT_ID`, entry 9) the tracker holds for the painting.
fn tracked_variant(game: &mut super::Game<'_>) -> Option<i32> {
    use horizon_protocol::entity_data::Value;
    let mut states = horizon_client::lan::entity::States::default();
    game.lan_object_states(&mut states, false, 0);
    let state = states
        .as_slice()
        .iter()
        .find(|e| e.id == PAINTING as i32)
        .expect("the painting is tracked");
    match state
        .meta
        .iter()
        .chain(&state.defaults)
        .find(|m| m.0 == 9)?
        .2
    {
        Value::Id(holder) => Some(holder),
        _ => None,
    }
}

/// `Painting.setVariant` (Cycle Paintings): the same painting takes the new variant and its
/// 2x2 size, the clients are told, and turning back to the registry's first variant
/// (`minecraft:alban`, holder 1) is told too; other kinds, unknown variants and stale handles are
/// refused.
#[test]
#[ignore = "daily"]
fn a_painting_changes_its_variant_in_place() {
    super::native_guest_turn_tests::with_guests(|game| {
        game.options.dedicated = Some(Vec::new());
        with_hanging_in(game);
        let frame = game.entity(FRAME).expect("the frame's handle");
        let painting = game.entity(PAINTING).expect("the painting's handle");
        let kebab = tracked_variant(game);
        assert!(game.entity_set_painting_variant(painting, "minecraft:wither"));
        let p = &game.paintings[0];
        assert_eq!((p.id, &*p.variant), (PAINTING, "minecraft:wither"));
        assert_eq!((p.width, p.height), (2, 2), "the wither painting is 2x2");
        let wither = tracked_variant(game);
        assert!(
            wither.is_some() && wither != kebab,
            "{kebab:?} -> {wither:?}"
        );

        // A bare path reads as minecraft:.
        assert!(game.entity_set_painting_variant(painting, "alban"));
        assert_eq!(&*game.paintings[0].variant, "minecraft:alban");
        assert_eq!(tracked_variant(game), Some(1));
        assert_eq!(
            game.entity_painting_variant(painting).as_deref(),
            Some("minecraft:alban")
        );
        assert_eq!(game.entity_painting_variant(frame), None);

        assert!(!game.entity_set_painting_variant(painting, "minecraft:no_such_painting"));
        assert!(!game.entity_set_painting_variant(frame, "minecraft:wither"));
        let stale = mod_api::EntityRef::new(
            mod_api::WorldEpoch::new(painting.epoch().get().wrapping_add(1)),
            PAINTING,
        );
        assert!(!game.entity_set_painting_variant(stale, "minecraft:wither"));
        assert_eq!(&*game.paintings[0].variant, "minecraft:alban");
        assert_eq!(game.paintings.len(), 1, "no painting was added or removed");
    });
}

type Seen = std::sync::Arc<std::sync::Mutex<Vec<String>>>;
fn item(key: mod_api::ItemKey) -> Option<String> {
    mod_api::__private::item_key_id(key).map(Into::into)
}
/// Writes down which frame it is told of, and dyes what a broken one drops.
struct Dyer(Seen);
#[mod_api::__subscriptions]
impl mod_api::Hooks for Dyer {
    fn hanging_place(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::HangingPlaceEvent<'_>,
    ) -> mod_api::Flow {
        let stack = event.stack.and_then(|s| item(s.item()));
        let line = format!("{} {:?} {stack:?}", event.dimension, event.entity);
        self.0.lock().unwrap().push(line);
        mod_api::Flow::Continue
    }
    fn hanging_break(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::HangingBreakEvent<'_>,
    ) -> mod_api::Flow {
        self.0
            .lock()
            .unwrap()
            .push(format!("break {}", event.entity));
        mod_api::Flow::Continue
    }
    fn item_frame_drop(
        &self,
        host: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::ItemFrameDropEvent<'_>,
    ) {
        // What a mod keeps on the frame still answers: vanilla's killed entity is still there.
        let dye = DYE.get_existing(host, mod_api::Holder::Entity(event.entity));
        let line = format!(
            "drop {} {:?} {} {dye:?} {}",
            event.entity,
            event.pos,
            item(event.stack.item()).unwrap(),
            host.entity(event.entity).is_some(),
        );
        self.0.lock().unwrap().push(line);
        event.stack.set_count(3).unwrap();
    }
}

static DYE: mod_api::AttachmentType<i32> = mod_api::AttachmentType {
    namespace: "test",
    name: "dye",
    default: || 0,
    codec: None,
    copy_on_death: false,
    sync: false,
};

/// A frame's life by its id: `hanging_place` names the id it gets, its level and the stack it is
/// placed with, `hanging_break` the same id, and `item_frame_drop` changes what it drops, with
/// the frame and its attachments still there, whichever way it breaks. The placing player is on the
/// server thread of a single player's own world, who is heard like any other.
#[test]
#[ignore = "daily"]
fn a_mod_follows_a_frame_from_its_stack_to_its_drop() {
    use horizon_client::items::ItemStack;
    let seen = Seen::default();
    let mods = vec![mod_api::ModEntry::new("dyer", Box::new(Dyer(seen.clone())))];
    let told = || std::mem::take(&mut *seen.lock().unwrap());
    mod_platform::testing::with_mods(mods.into(), || {
        super::native_guest_turn_tests::with_guests(|game| {
            game.options.dedicated = Some(Vec::new());
            let wall = game
                .pack
                .assets
                .registry
                .default_state("minecraft:stone")
                .unwrap();
            let chunk = horizon_client::chunk::Chunk::empty(0, 0);
            game.world.chunks.insert((0, 0), std::sync::Arc::new(chunk));
            game.world.set(4, 64, 6, wall).unwrap();
            let stack = ItemStack::new("minecraft:item_frame", 1);
            game.options.execution_role = super::execution_role::ExecutionRole::IntegratedServer;
            let hit = super::Hit {
                pos: [4, 64, 6],
                face: [-1, 0, 0],
                point: [4.0, 64.5, 6.5],
                inside: false,
            };
            type Break = fn(&mut super::Game<'_>);
            let blast: Break = |game| assert!(game.break_frame_by(0, None));
            let hit_by_player: Break = |game| {
                let id = game.item_frames[0].id;
                game.as_guest(12, |game| game.projectile_hurts_frame(id, true, false))
                    .unwrap();
            };
            let wall_gone: Break = |game| {
                game.world
                    .set(4, 64, 6, horizon_world::registry::BlockStateId(0))
                    .unwrap();
                for _ in 0..=100 {
                    game.tick_item_frames();
                }
            };
            for break_it in [blast, hit_by_player, wall_gone] {
                assert!(
                    game.as_guest(12, |game| game.place_item_frame(&hit, &stack))
                        .unwrap()
                );
                let id = game.item_frames[0].id;
                DYE.set(game, mod_api::Holder::Entity(id), 7).unwrap();
                let with = Some("minecraft:item_frame");
                assert_eq!(told(), [format!("minecraft:overworld Some({id}) {with:?}")]);
                break_it(game);
                assert!(game.item_frames.is_empty());
                let drop = format!("drop {id} [3, 64, 6] minecraft:item_frame Ok(Some(7)) true");
                assert_eq!(told(), [format!("break {id}"), drop]);
                let dropped: Vec<_> = (game.dropped.drain(..))
                    .map(|d| (d.stack.item.to_string(), d.stack.count))
                    .collect();
                assert_eq!(dropped, [("minecraft:item_frame".to_owned(), 3)]);
            }
        });
    });
}
