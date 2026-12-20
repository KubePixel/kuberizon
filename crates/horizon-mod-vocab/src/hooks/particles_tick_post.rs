//! The `particles_tick_post` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The end of the client's particle tick (`ParticleEngine.tick` TAIL): every live particle
    /// after this tick's moves, as `(type id, position, age)` in `particles`, the engine's own
    /// first and then each registered group's. Push an index of `particles` to `remove` to take
    /// that particle out before the next frame (`Particle.remove`), as a culling or limit mod
    /// does; several mods' removals add up. Emitters and pickup animations are not listed. A
    /// mod's own particle type reports the vanilla type it is drawn as. Client-side, once a client
    /// tick while a world is shown; the list is built only while a mod listens.
    #[hook(
        side = "client",
        contract = "collect",
        out = "remove",
        neoforge = "none (vanilla ParticleEngine.tick; NeoForge adds no event)"
    )]
    fn particles_tick_post();
}
