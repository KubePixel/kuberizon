//! The `fluid_animate_tick` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// `Fluid.animateTick`: the client's random display tick reached a block with a fluid in it,
    /// `fluid` at `pos`: water or lava itself, a waterlogged block, a mod's fluid. The same picks
    /// as `animate_tick`'s, after the fluid's own display effects, for each one once. `state` is
    /// the block there. Draw through `ClientHost` (`add_particle`, local sounds), with
    /// `LevelRef::fluid_flow` for the way it runs; use the mod's own random. Heard for every such
    /// pick (hundreds a tick under water), so keep it cheap. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla Fluid.animateTick)"
    )]
    fn fluid_animate_tick();
}
