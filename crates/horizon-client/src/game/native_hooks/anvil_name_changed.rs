use super::*;

impl Game<'_> {
    /// The open anvil screen's name box changed to `name` (`AnvilScreen.onNameChanged`).
    pub(in crate::game) fn native_anvil_name_changed(&mut self, name: &str) {
        self.fire_anvil_name_changed(name);
    }
}
