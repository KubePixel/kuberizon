//! The mouse pointer's shapes for `DrawContext::request_cursor`.

/// The shapes a screen can ask of the mouse pointer (`CursorTypes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub enum CursorShape {
    /// The usual arrow.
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
}
