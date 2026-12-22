use super::*;

impl Game<'_> {
    /// `Entity.load` HEAD: the record an entity of type `kind` loads from in `dimension`.
    pub(in crate::game) fn native_entity_load_data(
        &mut self,
        call: mod_api::__private::EntityLoadDataCall<'_>,
    ) {
        self.fire_entity_load_data(call);
    }
}
