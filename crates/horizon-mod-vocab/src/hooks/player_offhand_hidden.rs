//! The `player_offhand_hidden` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Whether the player `player` (an entity id) wears nothing in the off hand although the
    /// inventory keeps `offhand` there, as a two-handed weapon in `main` makes it: a mod's Mixin on
    /// `LivingEntity.getItemBySlot(OFFHAND)` answering `ItemStack.EMPTY`. Set `hidden` and the stack
    /// gives no attribute modifier, enchantment effect, totem or shield, can't be used or steer a
    /// mount, ends its use if it was in use, and is drawn neither in the hand (others don't see it
    /// either) nor beside the hotbar; `LivingRef::equipment` reads none. The slot itself is as it
    /// was: the inventory screen, the swap-hands key, ammunition and `player_inventory_slot` see the
    /// stack. Asked each time the game reads the off hand, only while it holds something: answer
    /// from the two stacks alone, the same on both sides. A read of the off hand from inside a
    /// listener is the plain slot's. Register it on both sides: the server decides what the stack
    /// does, each client what it draws for its own player.
    #[hook(
        side = "both",
        contract = "listen",
        host = "read",
        neoforge = "none (vanilla LivingEntity.getItemBySlot)"
    )]
    fn player_offhand_hidden(
        player: u32,
        main: Option<&ItemStack>,
        offhand: &ItemStack,
        hidden: &mut bool,
    );
}
