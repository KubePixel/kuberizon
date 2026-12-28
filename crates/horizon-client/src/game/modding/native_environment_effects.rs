//! Environment effects a mod draws itself (`native_register_environment_effect_renderers`,
//! NeoForge's `RegisterCustomEnvironmentEffectRendererEvent`): the claims are kept once at start,
//! and the weather and cloud extraction skip a claimed effect of the level's dimension type.
use super::Game;
use mod_api::{EnvironmentEffect, EnvironmentEffectClaim};
use std::sync::{
    PoisonError, RwLock,
    atomic::{AtomicBool, Ordering},
};

/// The claims as (dimension type id, effect).
static CLAIMS: RwLock<Vec<(String, EnvironmentEffect)>> = RwLock::new(Vec::new());
/// Whether any claim exists: the one load a frame costs when no mod registers one.
static ANY: AtomicBool = AtomicBool::new(false);

/// Keep the mods' claims, replacing the earlier ones.
pub(super) fn register(claims: Vec<EnvironmentEffectClaim>) {
    let claims: Vec<_> = claims
        .into_iter()
        .map(|c| (c.dimension_type.to_string(), c.effect))
        .collect();
    ANY.store(!claims.is_empty(), Ordering::Relaxed);
    *CLAIMS.write().unwrap_or_else(PoisonError::into_inner) = claims;
}

impl Game<'_> {
    /// Whether a mod draws `effect` for the level's dimension type instead of vanilla.
    pub(in crate::game) fn environment_effect_claimed(&self, effect: EnvironmentEffect) -> bool {
        if !ANY.load(Ordering::Relaxed) {
            return false;
        }
        let id = &self.dimension_type().id;
        CLAIMS
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|(dim, e)| *e == effect && dim == id)
    }

    /// Ask the mods to draw `effect` if this level's dimension type claims it.
    pub(super) fn draw_environment_effect(
        &self,
        effect: EnvironmentEffect,
        view: &mod_api::WorldRenderView,
        draw: &mut horizon_client::world_geometry::WorldGeometry,
    ) {
        if self.environment_effect_claimed(effect) {
            self.native_render_environment_effect(effect, view, draw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::native_entity_refs::tests::with_client_game;
    use glam::Mat4;
    use horizon_client::gfx::world_primitives;
    use horizon_client::world_geometry::WorldGeometry;
    use mod_api::__private::game::RegistrationContextNew as _;
    use mod_api::{
        ClientHost, Hooks, Identifier, ModEntry, RegisterEnvironmentEffectRenderersEvent,
        RenderEnvironmentEffectEvent, WorldDepth, WorldLine,
    };

    struct Weather;
    #[mod_api::__subscriptions]
    impl Hooks for Weather {
        fn register_environment_effect_renderers(
            &self,
            _: &mod_api::RegistrationContext,
            event: &mut RegisterEnvironmentEffectRenderersEvent<'_>,
        ) {
            event.claims.push(EnvironmentEffectClaim::new(
                Identifier::parse("minecraft:overworld").unwrap(),
                EnvironmentEffect::Precipitation,
            ));
        }
        fn render_environment_effect(
            &self,
            _: &dyn ClientHost,
            event: &mut RenderEnvironmentEffectEvent<'_>,
        ) {
            let line = WorldLine::new(
                [1.0, 64.0, 1.0],
                [2.0, 64.0, 1.0],
                0xFFFFFFFF,
                1.0,
                WorldDepth::Tested,
            );
            event.draw.lines(&[line]).unwrap();
        }
    }

    fn frame(game: &mut crate::game::Game<'_>) -> (usize, usize) {
        let mut draw = WorldGeometry::default();
        let camera = [8.5, 64.0, 8.5];
        game.fill_world_geometry(false, camera, Mat4::IDENTITY, 0.0, &mut draw, &mut vec![]);
        let before_weather = draw.batch().stage_ends[world_primitives::CLOUDS][2];
        assert_eq!(before_weather, 0, "the rain draws with the weather");
        let weather = game.weather_geometry(glam::DVec3::from(camera), 0.0).len();
        (draw.batch().lines.len(), weather)
    }

    // Vanilla's rain is absent for a claimed dimension type and the mod's lines are drawn;
    // without the claim the rain is back and the mod is not asked.
    #[test]
    #[ignore = "daily"]
    fn a_claimed_effect_replaces_vanillas_rain_for_that_dimension_type_only() {
        crate::game::in_own_process(
            "game::native_environment_effects::tests::a_claimed_effect_replaces_vanillas_rain_for_that_dimension_type_only",
            || {
                with_client_game(|game| {
                    mod_platform::__private::install(
                        vec![ModEntry::new("weather", Box::new(Weather))].into(),
                    );
                    // Rain over plains: a loaded chunk gives the columns their biome.
                    game.world.weather.rain_level = (1.0, 1.0);
                    let plains = world_biomes!(game).id("minecraft:plains");
                    let mut chunk = horizon_client::chunk::Chunk::empty(0, 0);
                    for y in 0..chunk.sections.len() as i32 * 4 {
                        for (x, z) in (0..4).flat_map(|x| (0..4).map(move |z| (x, z))) {
                            chunk.set_biome_cell(x, y, z, plains);
                        }
                    }
                    game.world.chunks.insert((0, 0), std::sync::Arc::new(chunk));
                    let (_, vanilla) = frame(game);
                    assert!(vanilla > 0, "vanilla draws rain in this setup");

                    let mut claims = Vec::new();
                    Game::native_register_environment_effect_renderers(
                        &mod_api::RegistrationContext::new(),
                        &mut claims,
                    );
                    register(claims);
                    assert!(game.environment_effect_claimed(EnvironmentEffect::Precipitation));
                    assert!(!game.environment_effect_claimed(EnvironmentEffect::Clouds));
                    let (mod_lines, rain) = frame(game);
                    assert_eq!((mod_lines, rain), (1, 0));

                    // Claimed clouds draw before the weather, where vanilla's do.
                    register(vec![EnvironmentEffectClaim::new(
                        Identifier::parse("minecraft:overworld").unwrap(),
                        EnvironmentEffect::Clouds,
                    )]);
                    let mut draw = WorldGeometry::default();
                    let camera = [8.5, 64.0, 8.5];
                    game.fill_world_geometry(
                        false,
                        camera,
                        Mat4::IDENTITY,
                        0.0,
                        &mut draw,
                        &mut vec![],
                    );
                    let ends = draw.batch().stage_ends.map(|end| end[2]);
                    assert_eq!(ends[world_primitives::CLOUDS - 1], 0);
                    assert_eq!(ends[world_primitives::CLOUDS], 1);

                    // Another dimension type is not claimed.
                    register(vec![EnvironmentEffectClaim::new(
                        Identifier::parse("minecraft:the_nether").unwrap(),
                        EnvironmentEffect::Precipitation,
                    )]);
                    assert_eq!(frame(game), (0, vanilla));
                });
            },
        );
    }
}
