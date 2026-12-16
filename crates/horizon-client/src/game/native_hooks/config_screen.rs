use super::*;

impl Game<'_> {
    /// Mod `mod_id`'s own config screen (`IConfigScreenFactory`): asked with `open` false as
    /// Options > Mods lists the mods (`provides` turns its Config button on), and with `open`
    /// true when the player pressed it, before its screen opens.
    pub(in crate::game) fn native_config_screen(
        &mut self,
        mod_id: &str,
        open: bool,
        provides: &mut bool,
    ) {
        self.fire_config_screen(mod_id, open, provides);
    }
}

impl Game<'_> {
    /// Whether mod `mod_id` has a config screen of its own (`native_config_screen`).
    pub(in crate::game) fn mod_has_config_screen(&mut self, mod_id: &str) -> bool {
        if !mod_api::__private::listened(mod_api::HookId::ConfigScreen) {
            return false;
        }
        let mut provides = false;
        self.native_config_screen(mod_id, false, &mut provides);
        provides
    }
    /// Options > Mods' Config for the mod at `index` of the list, one with a screen of its
    /// own: the mod hears it opens, then its screen opens over the list
    /// (`open_mod_screen_over`). False when nothing opened.
    pub(in crate::game) fn open_mod_config_screen(&mut self, index: usize) -> bool {
        let Some(id) = (self.settings.mods.installed.get(index)).map(|row| row.id.clone()) else {
            return false;
        };
        let mut provides = true;
        self.native_config_screen(&id, true, &mut provides);
        provides && self.open_mod_screen_over(&id)
    }
}
