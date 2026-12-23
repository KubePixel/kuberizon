#![cfg(test)]
//! The hooks a mod changes vehicles with on the server: `boat_step_height`, `boat_has_space_for`,
//! `entity_size` asked again, and the sheared-equipment trigger.
use super::{Game, boats::Boat, native_entity_refs::tests::with_game};
use horizon_client::{chunk::Chunk, mobs::Mob};
use horizon_core::geometry::Vec3;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Lets boats climb 0.15 and carry polar bears but not sheep, and halves what `small` is on for.
#[derive(Clone, Default)]
struct Boats {
    small: Arc<AtomicBool>,
}
#[mod_api::__subscriptions]
impl mod_api::Hooks for Boats {
    fn boat_step_height(&self, host: &dyn mod_api::Host, event: &mut mod_api::BoatStepHeightEvent) {
        assert_eq!(event.step, 0.0);
        assert!(event.boat.kind(host).is_some());
        event.step = 0.15;
    }
    fn boat_has_space_for(
        &self,
        host: &dyn mod_api::Host,
        event: &mut mod_api::BoatHasSpaceForEvent,
    ) {
        let kind = event.entity.kind(host).unwrap().id(host);
        // 1.4 and 0.9 wide, of a boat's 1.375.
        assert_eq!(event.fits, kind == "minecraft:sheep");
        event.fits = !event.fits;
    }
    fn entity_size(&self, _: &dyn mod_api::Host, event: &mut mod_api::EntitySizeEvent<'_>) {
        if self.small.load(Ordering::Relaxed) {
            event.size[0] *= 0.5;
        }
    }
}

fn with_boats<R>(mods: &Boats, test: impl FnOnce() -> R) -> R {
    let mods = vec![mod_api::ModEntry::new("boats", Box::new(mods.clone()))].into();
    mod_platform::testing::with_mods(mods, test)
}

/// `Entity.collide` with `maxUpStep`: a carpet (1/16) stops a boat, whose step is 0, and one that
/// steps 0.15 climbs it; a slab (1/2) stops both.
#[test]
#[ignore = "daily"]
fn a_mod_lets_a_boat_climb_a_carpet() {
    with_game(|game| {
        let chunk = Arc::new(Chunk::empty(0, 0));
        game.world.chunks.insert((0, 0), chunk);
        let state = |name: &str| game.pack.assets.registry.default_state(name).unwrap();
        let [stone, carpet, slab] =
            ["stone", "white_carpet", "oak_slab"].map(|n| state(&format!("minecraft:{n}")));
        for (x, z) in (0..16).flat_map(|x| (0..16).map(move |z| (x, z))) {
            game.world.set(x, 63, z, stone).unwrap();
        }
        let sail = |game: &mut Game<'_>, step| {
            for (x, z) in (0..16).flat_map(|x| (7..16).map(move |z| (x, z))) {
                game.world.set(x, 64, z, step).unwrap();
            }
            let mut boat = Boat::new(12, "oak".into(), Vec3::new(8.5, 64.0, 6.0), 0.0);
            boat.velocity = Vec3::new(0.0, 0.0, 1.0);
            boat.on_ground = true;
            game.boats.clear();
            game.boats.push(boat.clone());
            game.tick_boat(boat, false).position
        };
        // Its half width, 1.375 / 2, from the carpet's edge at z 7.
        let stopped = Vec3::new(8.5, 64.0, 7.0 - 0.6875);
        assert_eq!(sail(game, carpet), stopped);
        let mods = Boats::default();
        let climbed = with_boats(&mods, || sail(game, carpet));
        assert!(climbed.z > stopped.z, "{climbed:?}");
        assert!((climbed.y - 64.0625).abs() < 1.0e-6, "{climbed:?}");
        assert_eq!(with_boats(&mods, || sail(game, slab)), stopped);
    });
}

/// `AbstractBoat.hasEnoughSpaceFor`: narrower than the boat.
#[test]
#[ignore = "daily"]
fn a_mod_chooses_who_fits_in_a_boat() {
    with_game(|game| {
        let mut boards = |kind: &str| {
            let kind = game.res.mob_types().get(kind).unwrap().clone();
            let at = Vec3::new(0.5, 64.0, 0.5);
            game.boats.clear();
            game.mobs.clear();
            game.boats.push(Boat::new(1, "oak".into(), at, 0.0));
            game.mobs.push(Mob::new(3, kind, at, 0.0));
            game.boat_contacts(0);
            game.mob_rides(1)
        };
        let both = |boards: &mut dyn FnMut(&str) -> bool| {
            ["minecraft:sheep", "minecraft:polar_bear"].map(|kind| boards(kind))
        };
        assert_eq!(both(&mut boards), [true, false]);
        assert_eq!(
            with_boats(&Boats::default(), || both(&mut boards)),
            [false, true]
        );
    });
}

/// `Entity.refreshDimensions`: the size is asked again though nothing of vanilla's changed.
#[test]
#[ignore = "daily"]
fn a_mod_has_a_size_worked_out_again() {
    with_game(|game| {
        let sheep = game.res.mob_types().get("minecraft:sheep").unwrap().clone();
        game.mobs
            .push(Mob::new(3, sheep, Vec3::new(0.5, 64.0, 0.5), 0.0));
        game.next_entity = game.next_entity.max(4);
        let mods = Boats::default();
        with_boats(&mods, || {
            game.native_mob_sizes();
            assert_eq!(game.mobs[0].width(), 0.9);
            mods.small.store(true, Ordering::Relaxed);
            game.native_mob_sizes();
            assert_eq!(game.mobs[0].width(), 0.9, "already asked for this pose");
            let sheep = game.entity(3).unwrap();
            assert!(sheep.refresh_dimensions(game));
            assert_eq!(game.mobs[0].width(), 0.45);
            mods.small.store(false, Ordering::Relaxed);
            assert!(sheep.refresh_dimensions(game));
            assert_eq!(game.mobs[0].width(), 0.9);
            game.mobs.clear();
            assert!(!sheep.refresh_dimensions(game));
        });
    });
}
