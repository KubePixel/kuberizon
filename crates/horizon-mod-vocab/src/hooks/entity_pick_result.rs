//! The `entity_pick_result` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The item the pick key takes from the general entity `entity` of type `kind`
    /// (`Entity.getPickResult`; `Registrar::declare_general_entity`): `item` arrives None, vanilla's
    /// answer. A creative player gets the stack, any other the slot that holds it. Asked of the
    /// `EntityPart`s of the type when a player in reach picks an entity `entity_pickable` allows: on the server.
    #[hook(
        side = "both",
        contract = "listen",
        host = "read",
        scope = "entity",
        key = "kind",
        neoforge = "IEntityExtension.getPickedResult"
    )]
    fn entity_pick_result(kind: &str, entity: EntityRef, item: &mut Option<ItemStack>);
}
