//! Client environment effect claims.

pub trait Hooks {
    /// Claim environment effects of dimensions, once at client startup (NeoForge 26.3's
    /// `RegisterCustomEnvironmentEffectRendererEvent`): push an [`EnvironmentEffectClaim`] into
    /// `event.claims` for each effect of a dimension type the mod draws itself. Vanilla stops
    /// drawing a claimed effect in that dimension, and `Hooks::render_environment_effect` is asked
    /// for it every frame.
    #[notes = r#"## Environment effect renderers

`Hooks::register_environment_effect_renderers` is the counterpart of NeoForge 26.3's
`RegisterCustomEnvironmentEffectRendererEvent`: a mod replaces what vanilla draws for the weather
and the clouds of a dimension.

```rust,ignore
fn register_environment_effect_renderers(
    &self,
    _context: &RegistrationContext,
    event: &mut RegisterEnvironmentEffectRenderersEvent<'_>,
) {
    event.claims.push(EnvironmentEffectClaim::new(
        Identifier::parse("minecraft:overworld").unwrap(),
        EnvironmentEffect::Precipitation,
    ));
}
```

`EnvironmentEffect::Precipitation` is the rain and snow columns and `EnvironmentEffect::Clouds`
the cloud layer. The sky, sun, moon and stars stay vanilla's (change their values with
`sky_environment`, place the sun and moon with `sky_body`, draw under them with
`render_sky_backdrop` or over them at `RenderLevelStage::AfterSky`). A claim is keyed by the
dimension type id, so every dimension of that type is covered; other dimensions are unaffected.
With no claim nothing changes, in drawing or cost.

Each frame, for each effect the current dimension's type claims, `Hooks::render_environment_effect`
is asked with the view's `WorldDrawContext`; the precipitation it draws appears with the weather
(`RenderLevelStage::AfterWeather`) and the clouds just before it, as vanilla's do."#]
    #[hook(
        side = "client",
        contract = "collect",
        out = "claims",
        context = "registration",
        neoforge = "RegisterCustomEnvironmentEffectRendererEvent"
    )]
    fn register_environment_effect_renderers();
}
