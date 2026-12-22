use super::*;

impl Game<'_> {
    /// `ParticleEngine.tick` TAIL: the live particles, how each looks, and those mods remove.
    pub(in crate::game) fn native_particles_tick_post(
        &mut self,
        particles: &[(String, [f64; 3], i32)],
        looks: &[mod_api::ParticleLook],
        remove: &mut Vec<u32>,
    ) {
        self.fire_particles_tick_post(particles, looks, remove);
    }
}
