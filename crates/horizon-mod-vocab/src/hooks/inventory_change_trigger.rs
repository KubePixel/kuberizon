//! The `inventory_change_trigger` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// `InventoryChangeTrigger.trigger(player, inventory, stack)` is about to test the
    /// `inventory_changed` criteria for slot `slot` of the server player `player` (UUID), in
    /// `Inventory` numbering: 0..36 the main inventory (0..9 the hotbar), 36..40 the armour
    /// (feet, legs, chest, head), 40 the off hand. `stack` is what the slot holds now (None
    /// once emptied) and `previous_count` its count at the last check (the
    /// emptied stack's count; 0 when it held another item or nothing). Fired once per changed slot, after
    /// `player_inventory_changed`. Cancel to skip vanilla's criteria test for this slot's
    /// change; when every changed slot is cancelled the advancement check does no work, as a
    /// cancelled `trigger` does. Server-side: single player, LAN guests and a dedicated
    /// server's players.
    #[hook(
        side = "server",
        contract = "cancel",
        out = "cancel",
        neoforge = "none (vanilla InventoryChangeTrigger; NeoForge adds no event)",
        cancellable = true
    )]
    fn inventory_change_trigger();
}
