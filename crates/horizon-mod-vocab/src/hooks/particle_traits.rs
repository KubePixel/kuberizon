//! The `particle_traits` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A particle was made and `particle_created` kept it: `particle` is its registry id, `serial`
    /// its own number there, `position` and `velocity` what it was asked for. Set `light` to draw
    /// it in that light for its whole life, whatever is around it (`Particle.getLightCoords`):
    /// block light plus sky light shifted left by 16, each 0 to 240, so 240 is a full block light
    /// and `0xF0_00F0` both; None, as it starts, keeps the particle's own. `lifetime` is how many
    /// ticks it lives (`Particle.setLifetime`): change it. Asked for the particles
    /// `particle_created` is asked for, and not for a `replacement`. It runs inside the particle
    /// engine with no `Host`: keep it cheap. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_render::particles::hooks::native_particle_traits",
        neoforge = "none (vanilla Particle.getLightCoords and setLifetime)"
    )]
    fn particle_traits(
        particle: &str,
        position: [f64; 3],
        velocity: [f64; 3],
        serial: u64,
        light: &mut Option<u32>,
        lifetime: &mut i32,
    );
}
