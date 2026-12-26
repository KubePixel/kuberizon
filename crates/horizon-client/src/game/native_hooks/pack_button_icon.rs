use super::*;

impl Game<'_> {
    /// The GUI sprite the button `mod_id` put on `pack`'s row is drawn with, None the stock one.
    pub(in crate::game) fn native_pack_button_icon(
        &self,
        mod_id: &str,
        pack: &str,
        sprite: &mut Option<String>,
    ) {
        self.fire_pack_button_icon(mod_id, pack, sprite);
    }
}
