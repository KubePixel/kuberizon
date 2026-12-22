//! The `pack_button` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The Resource Packs screen is about to list `pack` (its id: `file/<name>` for a pack of the
    /// `resourcepacks` folder, `vanilla`), selected or not. Answer a text to put a small
    /// options button on its row, saying it when hovered: a press tells `pack_button_pressed`,
    /// then opens your mod's own screen over this one, as a `ScreenButton` does. Each row has one
    /// such button, the first mod's that answers. Asked for every pack each time the screen's
    /// lists are made, in a world and from the title; not on Create World's Data Packs screen.
    /// Client-side.
    #[hook(
        side = "client",
        contract = "replace",
        out = "button",
        answered_by = "mod",
        neoforge = "none (vanilla TransferableSelectionList.PackEntry has no such button)"
    )]
    fn pack_button();
}
