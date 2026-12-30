//! A client's entity reads find their entity by its place in its list, not by a walk:
//! the same answers as the walk.
use super::tests::with_client_game;
use crate::game::{
    Game,
    commands::Target,
    entity::{Entity as _, EntityHandle, with_entity},
    native_client_session::tests::logged_client,
};
use horizon_core::geometry::Vec3;
use mod_api::EntityRef;

const KINDS: [&str; 7] = [
    "minecraft:zombie",
    "minecraft:item",
    "minecraft:villager",
    "minecraft:oak_boat",
    "minecraft:minecart",
    "minecraft:armor_stand",
    "minecraft:experience_orb",
];

/// An entity as its spawn packet makes it, an item with its stack.
fn add(game: &mut Game<'_>, id: i32, kind: &str, y: f64) {
    let at = [f64::from(id), y, 0.5];
    game.spawn_entity(id, kind, at, [0.0; 3]);
    if kind == "minecraft:item" {
        let stack = horizon_items::items::ItemStack::new("minecraft:stone", 1);
        let position = Vec3::new(at[0], at[1], at[2]);
        let item =
            horizon_client::entities::ItemEntity::new(id as u32, stack, position, Vec3::ZERO, 0.0);
        game.dropped.push(item);
    } else {
        game.spawn_remote_object(id, kind, at, (0.0, 0.0), 0);
    }
}

fn walked(game: &Game<'_>, id: u32) -> Option<EntityHandle> {
    game.entity_handles()
        .find(|h| with_entity!(game, *h, e => e.id() == id))
}

/// Every read of every id that is or was about, against a walk over the lists.
fn agrees_with_the_walk(game: &Game<'_>, when: &str) {
    let corners = |b: horizon_core::geometry::Aabb| {
        use horizon_core::geometry::Axis::{X, Y, Z};
        [
            [b.min(X), b.min(Y), b.min(Z)],
            [b.max(X), b.max(Y), b.max(Z)],
        ]
    };
    let epoch = game.native_lifecycle.epoch().unwrap();
    // Up, then in leaps: the last place found helps the first order alone.
    for id in (1..460).chain((0..460).map(|i| 1 + i * 131 % 459)) {
        let (entity, handle) = (EntityRef::new(epoch, id), walked(game, id));
        assert_eq!(
            game.native_walk_entity(id),
            handle,
            "{when}: handle of {id}"
        );
        let target = game.native_client_entity_target(entity);
        if id == 7 {
            assert_eq!(target, Some(Target::Player), "{when}: the own player");
            continue;
        }
        let Some(handle) = handle else {
            assert!(
                matches!(
                    target,
                    None | Some(Target::Frame(_) | Target::Dragon(_) | Target::DragonPart(_))
                ),
                "{when}: {id} is {target:?} and in no list"
            );
            continue;
        };
        let gone = matches!(handle, EntityHandle::Mob(i) if game.mobs[i].removed);
        assert_eq!(target.is_none(), gone, "{when}: target of {id}");
        let (at, box_, speed, ground) = with_entity!(game, handle, e =>
            (e.position(), e.bounds(), e.velocity(), e.on_ground()));
        let live = |v| (!gone).then_some(v);
        if !gone {
            assert_eq!(
                game.entity_position(entity),
                Some([at.x, at.y, at.z]),
                "{when}: {id}"
            );
        }
        assert_eq!(
            game.entity_bounding_box(entity),
            live(corners(box_)),
            "{when}: {id}"
        );
        assert_eq!(
            game.entity_velocity(entity),
            (!gone).then_some([speed.x, speed.y, speed.z]),
            "{when}: {id}"
        );
        assert_eq!(
            game.entity_on_ground(entity),
            (!gone).then_some(ground),
            "{when}: {id}"
        );
        assert_eq!(
            game.living(entity).is_some(),
            !gone && matches!(handle, EntityHandle::Mob(_) | EntityHandle::ArmorStand(_)),
            "{when}: {id}"
        );
    }
}

/// Entities that leave, come back under an id used before, are marked removed, or are out of
/// their list for a pass: each read answers as a walk over the lists does.
#[test]
#[ignore = "daily"]
fn a_client_reads_each_entity_as_a_walk_would_find_it() {
    use horizon_client::join_seq::RestoreOrder;
    use horizon_protocol::packets::play;
    with_client_game(|game| {
        let _server = logged_client(game);
        game.player =
            Some(horizon_client::motion::PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
        for id in 100..240 {
            let kind = KINDS[id as usize % KINDS.len()];
            add(game, id, kind, 64.0);
        }
        add(game, 300, "minecraft:item_frame", 64.0);
        add(game, 400, "minecraft:ender_dragon", 64.0);
        // Not the frame and the dragon: the walk leaves those kinds out.
        assert_eq!(game.entity_handles().count(), 140);
        agrees_with_the_walk(game, "all shown");

        game.handle_packet(play::Clientbound::RemoveEntities(play::RemoveEntities {
            ids: vec![100, 101, 105, 119, 170, 238, 239],
        }))
        .unwrap();
        agrees_with_the_walk(game, "seven gone");

        // 105 was a villager's or a cart's; the server gives the ids to others.
        add(game, 105, "minecraft:oak_boat", 70.0);
        add(game, 119, "minecraft:zombie", 70.0);
        agrees_with_the_walk(game, "two ids used again");

        let last = game.mobs.len() - 1;
        game.mobs[0].removed = true;
        game.mobs[last].removed = true;
        game.mobs[last / 2].velocity = Vec3::new(0.1, 0.2, 0.3);
        agrees_with_the_walk(game, "two marked removed");

        // In the middle of a pass: the list is out, and two are born meanwhile.
        let taken = game.mobs.lift();
        add(game, 441, "minecraft:zombie", 70.0);
        add(game, 442, "minecraft:villager", 70.0);
        agrees_with_the_walk(game, "the mobs out for their pass");
        game.mobs.restore(taken, RestoreOrder::SpawnsFirst);
        agrees_with_the_walk(game, "the mobs back after the new ones");
        game.mobs.retain(|m| !m.removed);
        agrees_with_the_walk(game, "the removed swept");
    });
}
