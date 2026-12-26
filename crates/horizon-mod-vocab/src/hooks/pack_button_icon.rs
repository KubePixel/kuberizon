//! The `pack_button_icon` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The picture of the button `mod_id` put on `pack`'s row of the Resource Packs screen
    /// (`pack_button`), asked right after it: set `sprite` to the id of a GUI sprite of 16 x 16
    /// GUI pixels (`mymod:pack/configure`, from `assets/mymod/textures/gui/sprites/`) and it is
    /// drawn instead of the stock button and its sliders. While the pointer is on it, the sprite
    /// of that name with `_highlighted` after it shows, if there is one. A sprite the atlas lacks
    /// leaves the stock button. A later listener sees what an earlier one set. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla TransferableSelectionList.PackEntry has no such button)"
    )]
    fn pack_button_icon();
}
