use super::*;

impl Game<'_> {
    /// The button `mod_id` added to `screen` with `action` was pressed.
    pub(in crate::game) fn native_screen_button_pressed(
        &mut self,
        mod_id: &str,
        screen: &str,
        action: u32,
    ) {
        self.fire_screen_button_pressed(mod_id, screen, action);
    }
}
