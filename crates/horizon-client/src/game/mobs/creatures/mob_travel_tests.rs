//! `mob_travel` (`LivingEntity.travel`, HEAD): a mod zeroes a mob's input or cancels its travel,
//! through the real creature pass.
use super::*;
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::chunk::Chunk;
use mod_api::ModEntry;
use std::sync::{Arc, Mutex};

const COW: u32 = 72;
const HORSE: u32 = 73;
const ZOMBIE: u32 = 74;

/// RideTogether's waiting horse: `cancel` skips the travel, otherwise the input is zeroed.
struct Wait {
    cancel: bool,
}

#[mod_api::__subscriptions]
impl mod_api::Hooks for Wait {
    fn mob_travel(
        &self,
        host: &dyn mod_api::Host,
        event: &mut mod_api::MobTravelEvent<'_>,
    ) -> mod_api::Flow {
        if event.mob.entity().id() != COW {
            return mod_api::Flow::Continue;
        }
        assert!(event.mob.living().health(host).is_some(), "the mob reads");
        if self.cancel {
            return mod_api::Flow::Cancel;
        }
        *event.input = [0.0; 3];
        mod_api::Flow::Continue
    }
}

/// A cow dropped 2 blocks above a stone floor, tempted by the player's wheat 5 blocks away: where
/// it is after 60 creature ticks.
fn cow_after_a_while(game: &mut Game<'_>) -> Vec3 {
    stone_floor(game);
    game.player = Some(
        horizon_client::motion::PlayerMotion::new(game.motion, Vec3::new(13.5, 64.0, 8.5)).unwrap(),
    );
    game.inventory[game.selected] = Some(ItemStack::new("minecraft:wheat", 1));
    let kind = game.res.mob_types().get("minecraft:cow").unwrap().clone();
    let mut cow = Mob::new(COW, kind, Vec3::new(8.5, 66.0, 8.5), 0.0);
    cow.persistent = true;
    game.mobs.push(cow);
    for _ in 0..60 {
        game.tick_creature_entities().unwrap();
    }
    game.mobs.iter().find(|m| m.id == COW).unwrap().position
}

/// A server level with a stone floor at y 63 under chunk 0 0.
fn stone_floor(game: &mut Game<'_>) {
    game.options.dedicated = Some(Vec::new());
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let stone = game
        .pack
        .assets
        .registry
        .default_state("minecraft:stone")
        .unwrap();
    for x in 0..16 {
        for z in 0..16 {
            game.world.set(x, 63, z, stone).unwrap();
        }
    }
}

fn run(mods: mod_api::Mods) -> Vec3 {
    let mut at = Vec3::ZERO;
    mod_platform::testing::with_mods(mods, || with_game(|game| at = cow_after_a_while(game)));
    at
}

fn waiting(cancel: bool) -> mod_api::Mods {
    vec![ModEntry::new("wait", Box::new(Wait { cancel }))].into()
}

/// With no mod the cow lands and walks to the wheat; with its input zeroed it lands and stays;
/// with its travel cancelled it hangs where it was, no gravity either.
#[test]
#[ignore = "daily"]
fn a_mod_keeps_a_mob_from_travelling() {
    let vanilla = run(Vec::new().into());
    assert_eq!(vanilla.y, 64.0, "the cow lands");
    assert!(vanilla.x > 9.5, "and walks to the wheat: {vanilla:?}");

    let zeroed = run(waiting(false));
    assert_eq!(zeroed.y, 64.0, "a zeroed input still falls");
    assert_eq!((zeroed.x, zeroed.z), (8.5, 8.5), "but walks nowhere");

    let cancelled = run(waiting(true));
    assert_eq!(
        (cancelled.x, cancelled.y, cancelled.z),
        (8.5, 66.0, 8.5),
        "a cancelled travel moves nothing"
    );
}

/// What a listener read of a horse's passengers (`getPassengers`, by id) at each of its travels.
struct Riders(Arc<Mutex<Vec<Option<Vec<u32>>>>>);

#[mod_api::__subscriptions]
impl mod_api::Hooks for Riders {
    fn mob_travel(
        &self,
        host: &dyn mod_api::Host,
        event: &mut mod_api::MobTravelEvent<'_>,
    ) -> mod_api::Flow {
        let horse = event.mob.entity();
        if horse.id() == HORSE {
            let riders = horse.passengers(host);
            let ids = riders.map(|r| r.iter().map(|e| e.id()).collect());
            self.0.lock().unwrap().push(ids);
        }
        mod_api::Flow::Continue
    }
}

/// `LivingEntity.travel` sees the horse's passengers as `getPassengers` does elsewhere: a
/// saddled horse ridden by a zombie answers the zombie at every travel, not none.
#[test]
#[ignore = "daily"]
fn a_travelling_horse_reads_its_passengers() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mods = vec![ModEntry::new("riders", Box::new(Riders(seen.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_game(|game| {
            stone_floor(game);
            for (id, name) in [(HORSE, "minecraft:horse"), (ZOMBIE, "minecraft:zombie")] {
                let kind = game.res.mob_types().get(name).unwrap().clone();
                let mut mob = Mob::new(id, kind, Vec3::new(8.5, 64.0, 8.5), 0.0);
                mob.persistent = true;
                game.mobs.push(mob);
            }
            let horse = game.mobs.iter_mut().find(|m| m.id == HORSE).unwrap();
            horse.extra.set_saddled(true);
            use crate::game::commands::Target;
            let (zombie, horse) = (Target::Mob(ZOMBIE), Target::Mob(HORSE));
            assert!(game.start_riding_target(zombie, horse, true));
            for _ in 0..5 {
                game.tick_creature_entities().unwrap();
            }
        })
    });
    let seen = seen.lock().unwrap();
    assert!(!seen.is_empty(), "the horse travelled");
    assert!(
        seen.iter().all(|riders| *riders == Some(vec![ZOMBIE])),
        "{seen:?}"
    );
}

/// RideTogether's whole replacement: the input zeroed and, with `stop`, the horizontal velocity
/// too (`setDeltaMovement(0, y, 0)`), every travel of the cow.
struct Hold {
    stop: bool,
}

#[mod_api::__subscriptions]
impl mod_api::Hooks for Hold {
    fn mob_travel(
        &self,
        _: &dyn mod_api::Host,
        event: &mut mod_api::MobTravelEvent<'_>,
    ) -> mod_api::Flow {
        if event.mob.entity().id() == COW {
            *event.input = [0.0; 3];
            if self.stop {
                event.velocity[0] = 0.0;
                event.velocity[2] = 0.0;
            }
        }
        mod_api::Flow::Continue
    }
}

/// A cow standing on the floor, pushed east at 0.5 blocks a tick: where it is 3 ticks later.
fn pushed_cow(stop: bool) -> Vec3 {
    let mut at = Vec3::ZERO;
    let mods = vec![ModEntry::new("hold", Box::new(Hold { stop }))].into();
    mod_platform::testing::with_mods(mods, || {
        with_game(|game| {
            stone_floor(game);
            let kind = game.res.mob_types().get("minecraft:cow").unwrap().clone();
            let mut cow = Mob::new(COW, kind, Vec3::new(8.5, 64.0, 8.5), 0.0);
            cow.persistent = true;
            cow.on_ground = true;
            cow.velocity = Vec3::new(0.5, 0.0, 0.0);
            game.mobs.push(cow);
            for _ in 0..3 {
                game.tick_creature_entities().unwrap();
            }
            at = game.mobs.iter().find(|m| m.id == COW).unwrap().position;
        })
    });
    at
}

/// A zeroed input alone lets a push carry the cow off, slowing on friction; zeroing the
/// horizontal velocity at the head of each travel keeps it on its spot.
#[test]
#[ignore = "daily"]
fn a_mod_stops_a_pushed_mob_where_it_stands() {
    let slid = pushed_cow(false);
    assert!(slid.x > 9.0, "the push carries it: {slid:?}");
    let held = pushed_cow(true);
    assert_eq!((held.x, held.y, held.z), (8.5, 64.0, 8.5));
}
