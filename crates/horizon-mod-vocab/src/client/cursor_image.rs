//! Pictures for the mouse pointer: `ClientHost::set_cursor_image` and the `pointer_shape` hook.

/// What the mouse pointer stands for: the shapes `CursorShape` names, those of `CursorTypes` it
/// lacks, and 256 of a mod's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub enum PointerShape {
    /// The usual arrow.
    #[default]
    Arrow,
    /// Over text that can be edited or selected.
    Ibeam,
    /// Over something to press.
    PointingHand,
    /// Over something that cannot be used now.
    NotAllowed,
    /// Over something that moves up and down.
    ResizeNs,
    /// Over something that moves left and right.
    ResizeEw,
    /// A cross to aim with.
    Crosshair,
    /// Over something that moves every way.
    ResizeAll,
    /// Holding something.
    Grabbing,
    /// The game is working.
    Busy,
    /// Along the diagonal from the top left.
    ResizeNwse,
    /// Along the diagonal from the top right.
    ResizeNesw,
    /// A mod's own: the arrow until a picture is set for it.
    Custom(u8),
}

/// A picture for the mouse pointer (`ClientHost::set_cursor_image`).
#[derive(Clone, Debug, PartialEq, Eq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct CursorImage {
    /// Red, green, blue and alpha of each pixel, by rows from the top: `size[0] * size[1] * 4`
    /// bytes, the colours not multiplied by alpha.
    pub rgba: Vec<u8>,
    /// Width and height in the window's own pixels, whatever the GUI scale: 1 to 2048 each.
    pub size: [u16; 2],
    /// The pixel that points, inside `size`.
    pub hotspot: [u16; 2],
}

impl CursorImage {
    /// A picture of these pixels, size and hot spot.
    pub fn new(rgba: Vec<u8>, size: [u16; 2], hotspot: [u16; 2]) -> Self {
        Self {
            rgba,
            size,
            hotspot,
        }
    }
}
