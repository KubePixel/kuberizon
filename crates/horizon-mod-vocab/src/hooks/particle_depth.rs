//! The `particle_depth` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A particle was made and `particle_created` kept it: `particle` is its registry id, `serial`
    /// its own number there, `position` where it was asked for. Set `write` to false to blend it
    /// over what is behind it without writing depth for its whole life, so its see-through edge
    /// hides nothing drawn after it; it starts false only for a mod's particle whose file says
    /// `"depth_write": false`. A particle that is added to what is behind it never writes depth,
    /// and one of an opaque render group always does. Asked for the particles `particle_traits` is
    /// asked for, after it. It runs inside the particle engine with no `Host`: keep it cheap.
    /// Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_render::particles::hooks::native_particle_depth",
        neoforge = "none (vanilla SingleQuadParticle.getLayer)"
    )]
    fn particle_depth(particle: &str, position: [f64; 3], serial: u64, write: &mut bool);
}
