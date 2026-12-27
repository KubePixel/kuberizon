use super::*;
use horizon_core::geometry::Vec3;

impl Game<'_> {
    /// The client's entity `entity` of type `kind` splashed into water at `position`,
    /// moving at `velocity` (`Entity.doWaterSplashEffect`); set `canceled` and vanilla's splash is
    /// not drawn. Client-side.
    pub(in crate::game) fn native_entity_water_splash(
        &mut self,
        entity: u32,
        kind: &str,
        position: [f64; 3],
        velocity: [f64; 3],
        canceled: &mut bool,
    ) {
        self.fire_entity_water_splash(entity, kind, position, velocity, canceled);
    }

    /// Whether a mod canceled the splash of `entity`; false at once while no mod listens.
    pub(in crate::game) fn entity_water_splash(
        &mut self,
        entity: u32,
        kind: &str,
        position: [f64; 3],
        velocity: [f64; 3],
    ) -> bool {
        let mut canceled = false;
        if mod_api::__private::listened(mod_api::HookId::EntityWaterSplash) {
            self.native_entity_water_splash(entity, kind, position, velocity, &mut canceled);
        }
        canceled
    }

    /// `Entity.doWaterSplashEffect`'s sound and particles for an entity that is no mob; on a
    /// client a mod's `entity_water_splash` may cancel them.
    pub(in crate::game) fn water_splash_of(
        &mut self,
        entity: u32,
        kind: &str,
        at: Vec3,
        v: Vec3,
        splashes: Vec<horizon_client::entities::ItemSplash>,
    ) {
        if self.options.execution_role.is_client()
            && self.entity_water_splash(entity, kind, [at.x, at.y, at.z], [v.x, v.y, v.z])
        {
            return;
        }
        for splash in splashes {
            self.apply_item_splash(splash);
        }
    }

    /// `entity_water_splash` for the window's own player, at its place and speed after the
    /// motion tick that splashed.
    pub(in crate::game) fn own_water_splash_canceled(&mut self) -> bool {
        let (Some(r), Some(p)) = (self.remote.as_ref(), self.player.as_ref()) else {
            return false;
        };
        let (entity, at, v) = (r.entity_id as u32, p.position, p.velocity);
        self.entity_water_splash(entity, "minecraft:player", [at.x, at.y, at.z], [v.x, v.y, v.z])
    }
}
