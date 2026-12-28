use super::*;

impl Game<'_> {
    /// The result a loom or a smithing table shows for the inputs in `context`: `result` arrives
    /// holding the game's own and the menu type's parts may change it. A read-only fire, asked each
    /// time the menu works its result out.
    #[inline(never)]
    pub(in crate::game) fn native_menu_result(
        &self,
        call: mod_api::__private::MenuResultCall<'_>,
    ) {
        self.fire_menu_result(call);
    }
}
