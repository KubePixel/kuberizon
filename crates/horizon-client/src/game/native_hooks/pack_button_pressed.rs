use super::*;

impl Game<'_> {
    /// The button `mod_id` put on `pack`'s row of the Resource Packs screen was pressed.
    pub(in crate::game) fn native_pack_button_pressed(&mut self, mod_id: &str, pack: &str) {
        self.fire_pack_button_pressed(mod_id, pack);
    }
}
