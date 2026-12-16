use super::*;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// A wither skeleton skull was just placed at `pos` in `level` and the game is about to look for
    /// a wither there (`WitherSkullBlock.checkSpawn`, HEAD); `cancel` skips the search.
    /// Server-side.
    pub(in crate::game) fn native_wither_skull_check_spawn(
        &mut self,
        level: LevelRef,
        pos: [i32; 3],
        cancel: &mut bool,
    ) {
        self.fire_wither_skull_check_spawn(level, pos, cancel);
    }
}
