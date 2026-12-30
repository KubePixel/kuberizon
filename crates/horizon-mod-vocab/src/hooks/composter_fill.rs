//! The `composter_fill` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// One `item` went into the composter at `pos` of `level`, whoever put it there: a player, a
    /// villager at work, a hopper, a dropper or a mod's machine. Told once for each item, after its
    /// layer is applied (a villager's after all it puts in at once), also when the item added no
    /// layer. For a player [`Hooks::compost_item`] follows. Server-side.
    #[hook(
        side = "server",
        contract = "listen",
        neoforge = "none (vanilla ComposterBlock.addItem)"
    )]
    fn composter_fill(level: LevelRef, pos: [i32; 3], item: &str);
}
