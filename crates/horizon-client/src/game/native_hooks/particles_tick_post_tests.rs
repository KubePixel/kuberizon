//! `particles_tick_post`: the live particles after the particle tick, and those a mod removes
//! (Smart Particles drops the ones out of view).
#![cfg(test)]
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::particles::{ParticleOptions, ParticleType};
use mod_api::{
    ClientHost, Flow, Hooks, ModEntry, ParticleCreatedEvent, ParticleLook, ParticlesTickPostEvent,
};
use std::sync::{Arc, Mutex};

type Seen = Vec<(String, [f64; 3], i32)>;

struct Cull {
    seen: Arc<Mutex<Vec<Seen>>>,
    looks: Arc<Mutex<Vec<Vec<ParticleLook>>>>,
    created: Arc<Mutex<Vec<u64>>>,
}
#[mod_api::__subscriptions]
impl Hooks for Cull {
    fn particle_created(&self, event: &mut ParticleCreatedEvent<'_>) -> Flow {
        self.created.lock().unwrap().push(event.serial);
        if event.position[0] > 0.0 {
            *event.color = [0.25, 0.5, 0.75, 0.5];
        } else {
            *event.replacement = Some("minecraft:small_flame".into());
        }
        Flow::Continue
    }
    fn particles_tick_post(&self, _: &mut dyn ClientHost, event: &mut ParticlesTickPostEvent<'_>) {
        self.seen.lock().unwrap().push(event.particles.to_vec());
        self.looks.lock().unwrap().push(event.looks.to_vec());
        // Drop every particle west of x = 0.
        for (i, p) in event.particles.iter().enumerate() {
            if p.1[0] < 0.0 {
                event.remove.push(i as u32);
            }
        }
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_sees_the_live_particles_after_the_tick_and_removes_some() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let looks = Arc::new(Mutex::new(Vec::new()));
    let created = Arc::new(Mutex::new(Vec::new()));
    let cull = Cull {
        seen: seen.clone(),
        looks: looks.clone(),
        created: created.clone(),
    };
    let mods = vec![ModEntry::new("cull", Box::new(cull))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            game.particles.clear();
            // ClientLevel.addParticle: within 32 blocks of the camera.
            game.particles.camera = [0.5, 200.0, 0.5];
            // Still particles (no velocity, no gravity for a flame) at x = -2 and x = 3.
            let flame = ParticleOptions::simple(ParticleType::Flame);
            game.particles.add(&flame, [-2.0, 200.0, 0.5], [0.0; 3]);
            game.particles.add(&flame, [3.0, 200.0, 0.5], [0.0; 3]);
            game.tick_particle_engine();
            game.tick_particle_engine();
        })
    });
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 2, "once a tick");
    let first: Vec<_> = seen[0].iter().map(|p| (p.0.as_str(), p.2)).collect();
    // ParticleEngine.tick: particles added before it join at its end (`particlesToAdd`), age 0.
    assert_eq!(
        first,
        [("minecraft:small_flame", 0), ("minecraft:flame", 0)]
    );
    assert!(seen[0][0].1[0] < 0.0, "the west one first");
    // The west one is gone by the next tick; the other aged on.
    let second: Vec<_> = seen[1].iter().map(|p| (p.1[0].round(), p.2)).collect();
    assert_eq!(second, [(3.0, 1)]);
    // Each keeps the number `particle_created` gave it, a replacement that of the replaced one.
    let created = created.lock().unwrap().clone();
    assert_eq!(created.len(), 2);
    assert!(created[0] != created[1] && !created.contains(&0));
    let looks = looks.lock().unwrap().clone();
    let serials = |tick: usize| looks[tick].iter().map(|l| l.serial).collect::<Vec<_>>();
    assert_eq!(serials(0), created);
    assert_eq!(serials(1), [created[1]]);
    assert_eq!(looks[1][0].color, [0.25, 0.5, 0.75, 0.5]);
    assert_eq!(
        looks[1][0].previous, seen[0][1].1,
        "where the tick before left it"
    );
}
