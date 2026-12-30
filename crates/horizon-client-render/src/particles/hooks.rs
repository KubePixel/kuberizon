//! The particle engine's mod hook points (declared in `horizon-mod-vocab/src/hooks/`): no game is
//! at hand inside the engine, so each calls its dispatch directly, with no host.
use super::{Particle, ParticleOptions, ParticleType};
use mod_api::HookId;

/// Hook point for native mods (`particle_created`, vanilla's `ParticleEngine.createParticle`):
/// the particle `particle` was made at `position` with `velocity`; `color` and `size` start as
/// its own, and a `replacement` id makes that particle instead. `source`, `source_entity` and
/// `source_data` name the caller that added it (`ParticleEngine::from_source_data`).
#[inline(never)]
pub fn native_particle_created(call: mod_api::__private::ParticleCreatedCall<'_>) {
    mod_api::dispatch_particle_created(call);
}

/// Hook point for native mods (`particle_traits`, vanilla's `Particle.getLightCoords` and
/// `setLifetime`): the light and lifetime of a particle `particle_created` kept.
#[inline(never)]
pub fn native_particle_traits(call: mod_api::__private::ParticleTraitsCall<'_>) {
    mod_api::dispatch_particle_traits(call);
}

/// Hook point for native mods (`particle_depth`, the depth write of the render type
/// `SingleQuadParticle.getLayer` names): whether a particle `particle_created` kept writes depth.
#[inline(never)]
pub fn native_particle_depth(call: mod_api::__private::ParticleDepthCall<'_>) {
    mod_api::dispatch_particle_depth(call);
}

/// The mods' `particle_depth` for `particle`, just made of `options`.
pub(super) fn particle_depth(
    options: &ParticleOptions,
    position: [f64; 3],
    particle: &mut Particle,
) {
    if !mod_api::__private::listened(HookId::ParticleDepth) {
        return;
    }
    let mut write = !particle.no_depth;
    native_particle_depth(mod_api::__private::ParticleDepthCall {
        particle: &particle_id(options),
        position,
        serial: particle.serial,
        write: &mut write,
    });
    particle.no_depth = !write;
}

/// The mods' `particle_traits` for `particle`, just made of `options`.
pub(super) fn particle_traits(
    options: &ParticleOptions,
    position: [f64; 3],
    velocity: [f64; 3],
    particle: &mut Particle,
) {
    if !mod_api::__private::listened(HookId::ParticleTraits) {
        return;
    }
    let mut light = None;
    native_particle_traits(mod_api::__private::ParticleTraitsCall {
        particle: &particle_id(options),
        position,
        velocity,
        serial: particle.serial,
        light: &mut light,
        lifetime: &mut particle.lifetime,
    });
    if let Some(light) = light {
        particle.light = super::Light::Fixed(light);
    }
}

/// What the mods' `particle_created` decided for a particle just made.
pub(super) enum Created {
    Keep,
    Cancel,
    /// Make these options instead, at the same position and velocity.
    Replace(ParticleOptions),
}

/// Hook point for native mods (`rain_particle`, vanilla's
/// `WeatherEffectRenderer.tickRainParticles`): the weather is about to spawn `particle` at
/// `position`.
#[inline(never)]
pub fn native_rain_particle(particle: &mut String, position: [f64; 3], cancel: &mut bool) {
    mod_api::dispatch_rain_particle(particle, position, cancel);
}

/// The registry id a particle of `options` has: a mod type's own name, else `minecraft:<type>`.
pub fn particle_id(options: &ParticleOptions) -> std::borrow::Cow<'static, str> {
    match &options.mod_particle {
        Some(name) => name.clone(),
        None => format!("minecraft:{}", options.ty.name()).into(),
    }
}

/// Hook point for native mods (`particle_material`): a particle that carries the block or item
/// `material` was made.
#[inline(never)]
pub fn native_particle_material(call: mod_api::__private::ParticleMaterialCall<'_>) {
    mod_api::dispatch_particle_material(call);
}

/// The mods' `particle_material` for a particle just made of `options`; Keep for one that
/// carries no block or item.
fn particle_material(options: &ParticleOptions, position: [f64; 3], velocity: [f64; 3]) -> Created {
    let Some(material) = &options.source else {
        return Created::Keep;
    };
    if !mod_api::__private::listened(HookId::ParticleMaterial) {
        return Created::Keep;
    }
    let (mut cancel, mut replacement) = (false, None);
    native_particle_material(mod_api::__private::ParticleMaterialCall {
        particle: &particle_id(options),
        material,
        position,
        velocity,
        replacement: &mut replacement,
        cancel: &mut cancel,
    });
    match (cancel, replacement) {
        (true, _) => Created::Cancel,
        (false, None) => Created::Keep,
        (false, Some(id)) => Created::Replace(named_options(&id)),
    }
}

/// The mods' `particle_material`, then `particle_created`, for `particle`, just made of `options`.
pub(super) fn particle_created(
    options: &ParticleOptions,
    position: [f64; 3],
    velocity: [f64; 3],
    (source, source_entity, source_data): (&str, Option<i32>, Option<i32>),
    particle: &mut Particle,
) -> Created {
    let made_of = particle_material(options, position, velocity);
    if !matches!(made_of, Created::Keep) {
        return made_of;
    }
    if !mod_api::__private::listened(HookId::ParticleCreated) {
        return Created::Keep;
    }
    let (mut cancel, mut replacement) = (false, None);
    native_particle_created(mod_api::__private::ParticleCreatedCall {
        particle: &particle_id(options),
        position,
        velocity,
        color: &mut particle.rgba,
        size: &mut particle.size,
        replacement: &mut replacement,
        source,
        source_entity,
        source_data,
        serial: particle.serial,
        cancel: &mut cancel,
    });
    match (cancel, replacement) {
        (true, _) => Created::Cancel,
        (false, None) => Created::Keep,
        (false, Some(id)) => {
            let mut options = named_options(&id);
            options.color = particle.rgba;
            Created::Replace(options)
        }
    }
}

/// The options of particle `id`: a vanilla type with its default options, else a mod's own type.
fn named_options(id: &str) -> ParticleOptions {
    match id
        .strip_prefix("minecraft:")
        .and_then(ParticleType::from_name)
    {
        Some(ty) => ParticleOptions::simple(ty),
        None => ParticleOptions::named(id),
    }
}

/// The rain's `options` at `position` after the mods' `rain_particle`: the particle a mod named
/// instead (a vanilla type with its default options, else a mod's own type), or None when one
/// cancelled it.
pub fn rain_particle(options: ParticleOptions, position: [f64; 3]) -> Option<ParticleOptions> {
    if !mod_api::__private::listened(HookId::RainParticle) {
        return Some(options);
    }
    let original = particle_id(&options);
    let mut particle = original.to_string();
    let mut cancel = false;
    native_rain_particle(&mut particle, position, &mut cancel);
    if cancel {
        return None;
    }
    if particle == original {
        return Some(options);
    }
    Some(named_options(&particle))
}
