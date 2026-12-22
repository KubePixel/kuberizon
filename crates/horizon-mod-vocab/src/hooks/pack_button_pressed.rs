//! The `pack_button_pressed` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The button `mod_id` put on `pack`'s row of the Resource Packs screen (`pack_button`) was
    /// pressed. Its own screen opens over the list next; remember `pack` to know what to draw.
    /// Only that mod hears it. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        owner = "mod_id",
        neoforge = "none (vanilla TransferableSelectionList.PackEntry.mouseClicked)"
    )]
    fn pack_button_pressed();
}
