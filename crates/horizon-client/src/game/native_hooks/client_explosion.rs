use super::*;

impl Game<'_> {
    /// The client is about to draw an explosion at `center` (`handleExplosion`): clear
    /// `vanilla_centre_particle` or `vanilla_block_particles` and that part is not drawn.
    /// Client-side.
    pub(in crate::game) fn native_client_explosion(
        &mut self,
        center: [f64; 3],
        radius: f32,
        particle: &str,
        block_count: i32,
        vanilla_centre_particle: &mut bool,
        vanilla_block_particles: &mut bool,
    ) {
        self.fire_client_explosion(
            center,
            radius,
            particle,
            block_count,
            vanilla_centre_particle,
            vanilla_block_particles,
        );
    }

    /// Whether this client draws vanilla's centre particle and block debris of an explosion
    /// (`client_explosion`): both at once on a server, or while no mod listens.
    pub(in crate::game) fn client_explosion_parts(
        &mut self,
        center: [f64; 3],
        radius: f32,
        emitter: Option<&horizon_client::particles::ParticleOptions>,
        block_count: i32,
    ) -> (bool, bool) {
        let (mut centre, mut blocks) = (true, true);
        if self.options.execution_role.is_client()
            && mod_api::__private::listened(mod_api::HookId::ClientExplosion)
        {
            let particle = emitter
                .map(horizon_client::particles::hooks::particle_id)
                .unwrap_or_default();
            self.native_client_explosion(
                center,
                radius,
                &particle,
                block_count,
                &mut centre,
                &mut blocks,
            );
        }
        (centre, blocks)
    }
}
