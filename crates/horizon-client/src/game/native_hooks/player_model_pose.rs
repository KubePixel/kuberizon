use super::*;

impl Game<'_> {
    /// Asks the mods for the pose of a player's model this frame: `parts` holds the humanoid
    /// parts as vanilla posed them, and what the mods write there poses every model drawn for it;
    /// `transform` (row-major 3x4, the identity on entry) moves the whole model.
    pub(in crate::game) fn native_player_model_pose(
        &self,
        player: &MobRender<'_>,
        who: &PlayerRender<'_>,
        parts: &mut PosedParts,
        transform: &mut [f32; 12],
    ) {
        self.fire_player_model_pose(player, who, parts, transform);
    }
}
