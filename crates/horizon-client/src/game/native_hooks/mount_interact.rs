use super::*;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// The acting player's click on the mount `entity` of type `kind` reached the shared
    /// `AbstractHorse.mobInteract`; a `result` replaces it. Server-side.
    pub(in crate::game) fn native_mount_interact(
        &mut self,
        entity: EntityRef,
        kind: &str,
        hand: Hand,
        stack: Option<&ItemStack>,
        result: &mut Option<mod_api::InteractionResult>,
    ) {
        self.fire_mount_interact(entity, kind, hand, stack, result);
    }
}
