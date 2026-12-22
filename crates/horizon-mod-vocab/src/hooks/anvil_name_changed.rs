//! The `anvil_name_changed` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The open anvil screen's name box changed (`AnvilScreen.onNameChanged`, at RETURN): typed in,
    /// pasted, set by `ClientHost::set_anvil_name`, or filled from a new item in the first slot
    /// (`slotChanged`). `name` is the box's text; the menu has its new result, and the rename packet
    /// has gone out if one was due. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla AnvilScreen.onNameChanged)"
    )]
    fn anvil_name_changed();
}
