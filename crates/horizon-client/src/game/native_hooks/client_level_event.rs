use super::*;

impl Game<'_> {
    /// The client is about to play level event `kind` at `pos` with `data`
    /// (`LevelEventHandler.levelEvent`). Set `cancel` and it plays nothing. Client-side.
    pub(in crate::game) fn native_client_level_event(
        &mut self,
        kind: i32,
        pos: [i32; 3],
        data: i32,
        cancel: &mut bool,
    ) {
        self.fire_client_level_event(kind, pos, data, cancel);
    }

    /// Whether a client mod canceled level event `kind` at `pos` (`client_level_event`); false at
    /// once on a server or while no mod listens.
    pub(in crate::game) fn client_level_event_canceled(
        &mut self,
        kind: i32,
        pos: [i32; 3],
        data: i32,
    ) -> bool {
        if !self.options.execution_role.is_client()
            || !mod_api::__private::listened(mod_api::HookId::ClientLevelEvent)
        {
            return false;
        }
        let mut cancel = false;
        self.native_client_level_event(kind, pos, data, &mut cancel);
        cancel
    }
}
