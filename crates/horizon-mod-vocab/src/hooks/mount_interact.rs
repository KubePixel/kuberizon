//! The `mount_interact` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The acting player right-clicks the horse, donkey, mule, zombie horse or tamed skeleton
    /// horse `entity` of type `kind` with `hand`, holding `stack` (none in an empty hand), and the
    /// click reached the shared `AbstractHorse.mobInteract`: after `Mob.interact`'s lead, name tag
    /// and spawn egg handling and after the type's own feeding, anger and chest checks, before
    /// the shared part opens the inventory, saddles, equips or seats the player (for a horse
    /// someone rides, before the click passes). Answer a result to replace the shared part: one
    /// that consumes the action uses the click (the hand swings), any other ends it unused.
    /// Camels and llamas, whose own `mobInteract` does the shared part's work, are not told.
    /// Server-side, the acting player's state in place.
    #[hook(
        side = "server",
        contract = "replace",
        out = "result",
        neoforge = "none (vanilla AbstractHorse.mobInteract; NeoForge adds no event for it)"
    )]
    fn mount_interact();
}
