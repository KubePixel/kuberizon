//! The `cloud_shape` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The shape of the clouds' cells (`CloudRenderer`), each frame. `size` is a cell in blocks,
    /// 12 by 4 by 12: another width scales the layer about the camera, with the same cells in it.
    /// `shades` are the brightnesses of the bottom, the top, the north and south sides, and the
    /// west and east ones: 0.7, 1, 0.8 and 0.9. `alphas` multiply the cloud colour's alpha at a
    /// cell's bottom and at its top, blended between them: 1 and 1. Fast clouds are the bottom
    /// alone, with the top's shade. A shader pack's clouds follow. A value that is not finite, or
    /// a size not above 0, leaves the frame vanilla's shape. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla CloudRenderer.buildMesh)"
    )]
    fn cloud_shape(size: &mut [f32; 3], shades: &mut [f32; 4], alphas: &mut [f32; 2]);
}
