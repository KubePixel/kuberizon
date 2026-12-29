use super::*;
#[path = "book_screen/open.rs"]
mod open;
#[path = "book_screen/placement.rs"]
mod placement;

#[cfg(test)]
#[path = "book_screen/lifecycle_tests.rs"]
mod lifecycle_tests;

#[cfg(test)]
impl OpenNativeScreen {
    /// A mod's screen over window `window` for a test.
    pub(in crate::game) fn for_test(
        key: (i32, i32, i32),
        window: i32,
        screen: mod_api::Screen,
    ) -> Self {
        Self {
            layout_revision: 0,
            key,
            window,
            block: Some("minecraft:stone".into()),
            data: Vec::new(),
            extra: None,
            opening: false,
            screen,
        }
    }
}

impl Game<'_> {
    /// The mod screen showing now, if any.
    pub(in crate::game) fn shown_native_screen(&self) -> Option<&OpenNativeScreen> {
        self.mod_screen
            .as_ref()
            .filter(|s| self.screen == Screen::Inventory && self.container == Some(s.key))
    }
    /// Whether a mod's screen places the current container and player slots.
    pub(in crate::game) fn native_screen_shown(&self) -> bool {
        self.shown_native_screen().is_some()
    }
    /// The open mod screen's height.
    pub(in crate::game) fn native_screen_height(&self) -> Option<f32> {
        self.shown_native_screen().map(|s| s.screen.height)
    }
    pub(in crate::game) fn native_screen_menu(&self) -> Option<&str> {
        let screen = self.shown_native_screen()?;
        self.remote_menu_type()
            .or_else(|| self.mod_menu_at(screen.key))
    }
    /// Where the open mod screen's menu type puts the player's inventory
    /// (`player_inventory` in its declaration); the screen's own by default.
    pub(in crate::game) fn native_screen_inventory_place(
        &self,
    ) -> horizon_client::containers::ModPlayerInventory {
        self.native_screen_menu().map_or(
            horizon_client::containers::ModPlayerInventory::Screen,
            horizon_client::containers::mod_menu_player_inventory,
        )
    }
    pub(in crate::game) fn native_screen_toggle(&self) -> Option<[f32; 2]> {
        self.shown_native_screen()?.screen.recipe_book_toggle
    }
    pub(in crate::game) fn native_screen_block(&self) -> Option<&str> {
        self.shown_native_screen()?.block.as_deref()
    }
    /// The explicitly assigned book; declarations bind it to the actual menu.
    pub(in crate::game) fn native_screen_book(&self) -> Option<&mod_api::RecipeBookTypeKey> {
        self.shown_native_screen()?.screen.recipe_book.as_ref()
    }
}
