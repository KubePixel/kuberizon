//! The `take_item_entity` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The client saw an entity picked up (`ClientPacketListener.handleTakeItemEntity`, as
    /// pickup notifiers such as Loot Journal hook it): an item entity, experience orb, arrow or
    /// trident `entity` was taken by `collector` (an entity id; this window's player's own id
    /// when it took it). `amount` is how much was taken: the item count (a partial pickup's
    /// part), or 1 for the rest. `item` is the item entity's stack as it lay before the take
    /// (none for an orb, arrow or trident; `EntityRef::experience_orb_value` reads the orb's points here). Asked once per take on the client, on a server and
    /// in single player alike (a vanilla server's `ClientboundTakeItemEntityPacket`), before
    /// the pickup animation starts and before the entity leaves the client's level. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla ClientPacketListener.handleTakeItemEntity)"
    )]
    fn take_item_entity(entity: u32, collector: u32, amount: i32, item: Option<&ItemStack>);
}
