//! The `screen_slot_changed` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Slot `slot` of the client's open menu holds another stack than the listeners were last
    /// told (vanilla's `ContainerListener.slotChanged`, which `AnvilScreen` and mods' screens
    /// add to their menu). Told right after each of the server's packets that set slots and after
    /// each click this client predicts, so two packets within one tick are told one by one. A
    /// menu's first contents come from empty slots (`old` None), as `addSlotListener` tells them.
    /// `menu` is the open menu, the player's inventory menu too; `slot` its slot number
    /// (`Slot.index`). An item, count or component that differs is a change. Client-side only.
    #[hook(side = "client", contract = "listen", cancellable = false)]
    fn screen_slot_changed(
        menu: MenuRef,
        slot: usize,
        old: Option<&ItemStack>,
        new: Option<&ItemStack>,
    );
}
