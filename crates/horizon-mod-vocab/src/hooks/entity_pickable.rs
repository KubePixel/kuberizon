//! The `entity_pickable` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Whether the crosshair picks the general entity `entity` of type `kind`
    /// (`Entity.isPickable`; `Registrar::declare_general_entity`): `pickable` arrives false, vanilla's
    /// answer. Set it to true and the view stops at the entity's box: a use and an attack go to the
    /// server, which checks the reach and tells `entity_interact_specific`, `entity_interact` and
    /// `attack_entity`; the pick key takes what `entity_pick_result` names; and
    /// `ClientHost::crosshair_target` names it, for a mod that draws its outline. Projectiles strike it
    /// too (`Entity.canBeHitByProjectile`): an arrow turns back, a thrown item breaks. Asked on both
    /// sides, of the `EntityPart`s of the type, whenever the view, a click or a projectile looks for an
    /// entity: answer quickly, and alike on both.
    #[hook(
        side = "both",
        contract = "listen",
        host = "read",
        scope = "entity",
        key = "kind",
        neoforge = "none (vanilla Entity.isPickable)"
    )]
    fn entity_pickable();
}
