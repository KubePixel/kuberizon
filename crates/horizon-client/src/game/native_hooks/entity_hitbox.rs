use super::*;

impl Game<'_> {
    /// An entity's F3 + B hitbox is about to be drawn: a mod recolours, fades or hides it.
    pub(in crate::game) fn native_entity_hitbox(
        &self,
        call: mod_api::__private::EntityHitboxCall<'_>,
    ) {
        self.fire_entity_hitbox(call);
    }
}
