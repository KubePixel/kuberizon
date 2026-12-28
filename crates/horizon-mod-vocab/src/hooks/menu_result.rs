//! The `menu_result` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The result a loom (`minecraft:loom`) or a smithing table (`minecraft:smithing`) shows for its
    /// inputs, to change (vanilla's `LoomMenu.setupResultSlot` and `SmithingMenu.createResult`,
    /// which a mod injects into). `result` arrives holding the game's own, None where it makes
    /// none, and the slot holds what the parts leave. `context` is `menu_slot_rules`': its
    /// `Main` slots 0 to 2 are the banner, the dye and the pattern item, or the template, the base
    /// and the addition. Asked each time the menu works its result out: an input changed, or a loom
    /// pattern was picked. An empty loom or smithing table is not asked. A take uses one of each
    /// input up as for the game's own result, and asks again: a loom's are the banner and the dye,
    /// or the banner and the pattern item where there is no dye. The slots take an input only the mod knows once `menu_slot_rules` lets it in.
    /// Runs on server and client prediction with the read `Host`: it is a query, so it can neither
    /// write nor cancel; the server's answer stands. Before `prepare_smithing`, which is the server's
    /// alone. A part that fails is logged and the game's own result stays.
    #[hook(
        side = "both",
        contract = "listen",
        scope = "menu",
        key = "menu",
        host = "read",
        cancellable = false,
        neoforge = "none (vanilla LoomMenu and SmithingMenu; NeoForge adds no event for their results)"
    )]
    fn menu_result(menu: &str, context: &MenuSlotContext, result: &mut Option<ItemStack>);
}
