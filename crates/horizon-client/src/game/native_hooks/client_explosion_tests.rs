#![cfg(test)]
//! `client_explosion` (`ClientPacketListener.handleExplosion`): a client mod hears each explosion
//! packet and can leave out vanilla's centre particle or block debris.
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::particles::{ParticleLevel, ParticleType};
use horizon_protocol::entity_data::Particle;
use horizon_protocol::packets::play::{self, Clientbound as C};
use mod_api::{ClientHost, Hooks, ModEntry};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Listener {
    heard: Arc<Mutex<Vec<([f64; 3], f32, String, i32)>>>,
    /// What it sets `vanilla_centre_particle` and `vanilla_block_particles` to.
    keep: Arc<Mutex<(bool, bool)>>,
}
#[mod_api::__subscriptions]
impl Hooks for Listener {
    fn client_explosion(
        &self,
        _: &mut dyn ClientHost,
        event: &mut mod_api::ClientExplosionEvent<'_>,
    ) {
        self.heard.lock().unwrap().push((
            event.center,
            event.radius,
            event.particle.to_string(),
            event.block_count,
        ));
        let (centre, blocks) = *self.keep.lock().unwrap();
        event.vanilla_centre_particle = centre;
        event.vanilla_block_particles = blocks;
    }
}

pub(super) fn login() -> C {
    C::Login(play::Login {
        player_id: 7,
        hardcore: false,
        levels: vec!["minecraft:overworld".into()],
        max_players: 20,
        chunk_radius: 8,
        simulation_distance: 8,
        reduced_debug_info: false,
        show_death_screen: true,
        limited_crafting: false,
        spawn: play::SpawnInfo {
            dimension_type: 0,
            dimension: "minecraft:overworld".into(),
            seed: 1,
            game_type: 0,
            previous_game_type: None,
            debug: false,
            flat: false,
            last_death: None,
            portal_cooldown: 0,
            sea_level: 63,
        },
        online_mode: false,
        enforces_secure_chat: false,
    })
}

/// A TNT-sized blast that broke 10 blocks: the server's `explosion_emitter` at the centre and
/// `poof` debris (`ServerExplosion`'s defaults).
#[test]
#[ignore = "daily"]
fn a_client_mod_hears_an_explosion_and_keeps_vanilla_particles_out() {
    let listener = Listener::default();
    let mods: mod_api::Mods = vec![ModEntry::new("blasts", Box::new(listener.clone()))].into();
    crate::entry::install_client_hooks();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            let (pipe, _server) = horizon_protocol::connection::Pipe::pair();
            game.connect_local(pipe, "Steve").unwrap();
            game.handle_packet(login()).unwrap();
            let builtin = game.remote.as_ref().unwrap().builtin.clone();
            let particle = |name: &str| Particle {
                id: builtin
                    .get("minecraft:particle_type")
                    .unwrap()
                    .id(name)
                    .unwrap(),
                data: None,
            };
            let center = [0.5, 70.0, 0.5];
            let explode = C::Explode(play::Explode {
                center,
                radius: 4.0,
                block_count: 10,
                knockback: None,
                particle: particle("minecraft:explosion_emitter"),
                sound: (0, None),
                block_particles: vec![play::ExplosionParticle {
                    particle: particle("minecraft:poof"),
                    scaling: 0.5,
                    speed: 1.0,
                    weight: 1,
                }],
                play_sound: false,
            });
            // What the client adds for the packet, then for its next particle tick.
            let drawn = |game: &mut crate::game::Game<'_>, keep| {
                *listener.keep.lock().unwrap() = keep;
                game.particles.requested = Some(Vec::new());
                game.handle_packet(explode.clone()).unwrap();
                let level = ParticleLevel {
                    world: &game.world,
                    facts: game.res.facts(),
                    collision: game.collision,
                    player: None,
                    cached_chunk: std::cell::Cell::new(None),
                    entities: None,
                };
                game.particles.tick(&level);
                let added = game.particles.requested.take().unwrap();
                let count = |ty| added.iter().filter(|(o, ..)| o.ty == ty).count();
                (
                    count(ParticleType::ExplosionEmitter),
                    count(ParticleType::Poof),
                )
            };
            let (centre, debris) = drawn(game, (true, true));
            assert_eq!(centre, 1);
            assert!(debris > 0, "a blast that broke blocks throws debris");
            assert_eq!(drawn(game, (false, true)).0, 0);
            assert!(drawn(game, (false, true)).1 > 0);
            assert_eq!(drawn(game, (true, false)), (1, 0));
            assert_eq!(drawn(game, (false, false)), (0, 0));
            let heard = listener.heard.lock().unwrap();
            assert_eq!(heard.len(), 5);
            assert_eq!(
                heard[0],
                (center, 4.0, "minecraft:explosion_emitter".to_owned(), 10)
            );
        });
    });
}
