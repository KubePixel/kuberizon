//! Layout for a content menu that has no matching block-owned screen.

pub trait Hooks {
    /// Lay out a content menu opened without a matching mod block, keyed by its
    /// registered menu type. List every container slot declared by that type.
    /// None leaves one out (`Slot.isActive` false): it is not drawn or clicked, but
    /// the server does not know the layout and still moves items into it, so
    /// refuse them there (`menu_slot_rules`). Leaving the answer empty closes the
    /// window. `ClientHost::screen_extra_data` answers here.
    /// The block-scoped screen and draw hooks still handle block-owned menus.
    /// To add controls, use the screen render and input hooks, matching
    /// the menu type in `ScreenView::menu`.
    #[hook(
        side = "client",
        contract = "replace",
        out = "screen",
        scope = "menu",
        key = "menu",
        neoforge = "RegisterMenuScreensEvent"
    )]
    fn menu_screen(menu: &str, screen: &mut Option<Screen>);
}
