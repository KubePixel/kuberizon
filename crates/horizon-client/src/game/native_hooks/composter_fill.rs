use super::*;

impl Game<'_> {
    /// One item went into a composter, whoever put it there.
    pub(in crate::game) fn native_composter_fill(
        &mut self,
        call: mod_api::__private::ComposterFillCall<'_>,
    ) {
        self.fire_composter_fill(call);
    }
    /// `native_composter_fill` for `item` put in at `pos` of the level in place.
    pub(in crate::game) fn composter_filled(&mut self, pos: [i32; 3], item: &str) {
        if mod_api::__private::listened(mod_api::HookId::ComposterFill)
            && let Some(level) = self.level(self.dim.id())
        {
            self.native_composter_fill(mod_api::__private::ComposterFillCall { level, pos, item });
        }
    }
}
