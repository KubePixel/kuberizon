//! The `station_result_take` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A player's click took the result `taken` of a loom, stonecutter, grindstone, anvil, smithing
    /// table or cartography table. `inputs` is what lay in its input slots before the click, in
    /// slot order, the empty ones left out: the stone a stonecutter cut. `menu` and `pos` are those
    /// of [`Hooks::menu_slot_take`], which is told first. Server-side, for every
    /// player's click: a dedicated server's, a LAN guest's, and in single player the window's own.
    #[hook(
        side = "server",
        contract = "listen",
        neoforge = "Slot.onTake of a result slot (no event)",
        cancellable = false
    )]
    fn station_result_take(
        player: u128,
        menu: &str,
        pos: Option<[i32; 3]>,
        inputs: &[ItemStack],
        taken: &ItemStack,
    );
}
