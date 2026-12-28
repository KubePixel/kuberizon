//! The `pointer_shape` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// What the mouse pointer shows after a frame (`GuiGraphicsExtractor.applyCursor`): `shape` is
    /// what the widgets under it and the mods' `request_cursor` asked for, the arrow when none did.
    /// Write it for another one, `Grabbing` while a stack is carried for example. Asked each frame
    /// while the pointer is free, not while it is grabbed to look around; with Allow Cursor Changes
    /// off it isn't asked, and the pointer stays the arrow. `ClientHost::set_cursor_image` gives a
    /// shape a picture. Every listener sees what the ones before it wrote. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla GuiGraphicsExtractor.applyCursor)"
    )]
    fn pointer_shape(shape: &mut PointerShape);
}
