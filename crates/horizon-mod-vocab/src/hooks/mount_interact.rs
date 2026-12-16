//! The `mount_interact` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The acting player right-clicks the horse, donkey, mule, llama, trader llama, zombie horse
    /// or tamed skeleton horse `entity` of type `kind` with `hand`, holding `stack` (none in an
    /// empty hand), and the click reached the shared `AbstractHorse.mobInteract`: after
    /// `Mob.interact`'s lead, name tag and spawn egg handling and after the type's own feeding,
    /// anger and chest checks, before the shared part opens the inventory, saddles, carpets,
    /// equips or seats the player (for a mount someone rides, before the click passes). A camel
    /// (`Camel.mobInteract`) reaches it only as a baby while the player holds a golden dandelion
    /// and no camel food; a baby mount's golden dandelion is told before `AgeableMob` locks its
    /// age. Answer a result to replace the shared part: one that consumes the action uses the
    /// click (the hand swings), any other ends it unused. Server-side, the acting player's
    /// state in place.
    #[hook(
        side = "server",
        contract = "replace",
        out = "result",
        neoforge = "none (vanilla AbstractHorse.mobInteract; NeoForge adds no event for it)"
    )]
    fn mount_interact();
}
