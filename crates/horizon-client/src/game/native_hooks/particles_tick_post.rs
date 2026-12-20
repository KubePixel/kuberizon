use super::*;

impl Game<'_> {
    /// `ParticleEngine.tick` TAIL: the live particles, and those mods remove.
    pub(in crate::game) fn native_particles_tick_post(
        &mut self,
        particles: &[(String, [f64; 3], i32)],
        remove: &mut Vec<u32>,
    ) {
        self.fire_particles_tick_post(particles, remove);
    }
}
