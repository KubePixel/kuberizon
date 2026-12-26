//! Horizon Extras' and the mods' dynamic lights (`horizon_client::dynamic_light`): the light sources
//! near the camera this frame. Nothing is gathered while the extra is off and no mod has set one.
use super::Game;
use glam::DVec3;
use horizon_client::dynamic_light::{self, BURNING, Luminance, Source};

/// The brighter hand (the second wins ties), or fire if it outshines both. Item names
/// borrow the entity's stack; even sources outside the selected ones need no allocation.
fn brighter<'a>(
    lum: &Luminance,
    items: [Option<&'a str>; 2],
    on_fire: bool,
) -> (u8, Option<&'a str>) {
    let (level, item) = items
        .into_iter()
        .flatten()
        .map(|i| (lum.of(i), Some(i)))
        .max_by_key(|(level, _)| *level)
        .unwrap_or((0, None));
    if on_fire && BURNING > level {
        (BURNING, None)
    } else {
        (level, item.filter(|_| level > 0))
    }
}

/// The lights the mods set (`ClientHost::set_dynamic_lights`).
#[derive(Default)]
pub(super) struct ModLights {
    /// Each mod's own list, None for a caller that is no mod.
    lists: std::collections::BTreeMap<Option<&'static str>, Vec<mod_api::DynamicLight>>,
    /// The least block light each entity they name is drawn with.
    entities: std::collections::HashMap<u32, u8>,
}

/// The packed light `light` (sky high, block low) with a block light of at least `level`.
pub(super) fn raise_block_light(light: u8, level: u8) -> u8 {
    light & 0xF0 | (light & 15).max(level)
}

impl Game<'_> {
    /// `ClientHost::set_dynamic_lights`: the calling mod's lights, in place of its last ones.
    pub(super) fn set_dynamic_lights(&mut self, lights: Vec<mod_api::DynamicLight>) -> bool {
        use mod_api::DynamicLightShape as Shape;
        let valid = |l: &mod_api::DynamicLight| {
            (0.0..=15.0).contains(&l.level)
                && (0.0..=15.0).contains(&l.falloff)
                && match l.shape {
                    Shape::Point(at) => at.iter().all(|v| v.is_finite()),
                    Shape::Segment(a, b) => a.iter().chain(&b).all(|v| v.is_finite()),
                    Shape::Column { x, z, .. } => x.is_finite() && z.is_finite(),
                    _ => false,
                }
        };
        if !self.native_window() || self.player.is_none() || !lights.iter().all(valid) {
            return false;
        }
        let set = &mut self.mod_lights;
        set.lists
            .insert(mod_api::content::crash::current_native_mod(), lights);
        set.entities.clear();
        for light in set.lists.values().flatten() {
            if let Some(id) = light.entity {
                let level = set.entities.entry(id).or_default();
                *level = (*level).max(light.level as u8);
            }
        }
        true
    }
    /// The least block light the mods' lights give entity `id` itself, whole levels as
    /// `EntityRenderer.getBlockLightLevel`'s are.
    pub(super) fn own_light(&self, id: u32) -> u8 {
        self.mod_lights.entities.get(&id).copied().unwrap_or(0)
    }
    /// The level's packed light entity `id` is drawn with from the block at `x`, `y`, `z`. What
    /// shines on it from elsewhere the shader adds to each vertex.
    pub(super) fn entity_light(&self, id: u32, x: i32, y: i32, z: i32) -> u8 {
        raise_block_light(self.world.light(x, y, z), self.own_light(id))
    }
    /// The mods' lights as the frame draws them.
    fn mod_light_sources(&self) -> impl Iterator<Item = Source> {
        use mod_api::DynamicLightShape as Shape;
        let layout = self.world.layout();
        let (bottom, top) = (f64::from(layout.min_y()), f64::from(layout.max_y()));
        self.mod_lights
            .lists
            .values()
            .flatten()
            .filter_map(move |light| {
                let (at, to) = match light.shape {
                    Shape::Point(at) => (at, at),
                    Shape::Segment(a, b) => (a, b),
                    Shape::Column { x, z, from_y } => {
                        let from = from_y.map_or(bottom, f64::from);
                        ([x, from, z], [x, top.max(from), z])
                    }
                    _ => return None,
                };
                Some(Source {
                    at: at.into(),
                    to: to.into(),
                    level: light.level,
                    falloff: light.falloff,
                })
            })
    }
    /// How brightly each item glows, built on first use.
    pub(super) fn luminance(&self) -> &Luminance {
        self.luminance
            .get_or_init(|| Luminance::new(self.res.facts(), self.pack.assets.registry))
    }
    /// The player's, mobs' and dropped items' sources in their original order, with borrowed
    /// item names (none for fire). Nothing, including luminance, is visited while disabled.
    pub(super) fn dynamic_light_sources(
        &self,
        alpha: f64,
    ) -> impl Iterator<Item = (Source, Option<&str>)> {
        let lum = self
            .settings
            .extras
            .dynamic_lights
            .then(|| self.luminance());
        lum.into_iter().flat_map(move |lum| {
            let player = self.player.as_ref().filter(|p| !p.spectator).map(move |p| {
                let feet = self
                    .previous_position
                    .lerp(p.position, self.clock.camera_fraction());
                let (level, item) = brighter(
                    lum,
                    [
                        self.stack_in(self.selected).map(|s| &*s.item),
                        self.offhand_worn().map(|s| &*s.item),
                    ],
                    p.fire_ticks > 0,
                );
                (
                    Source::point(DVec3::new(feet.x, feet.y + 1.2, feet.z), level),
                    item,
                )
            });
            let mobs = self
                .mobs
                .iter()
                .filter(|m| !m.removed)
                .filter_map(move |m| {
                    let (level, item) = brighter(
                        lum,
                        [m.extra.main_hand_id(), m.extra.off_hand_id()],
                        m.fire_ticks > 0,
                    );
                    if level == 0 {
                        return None;
                    }
                    let at = m.previous.lerp(m.position, alpha);
                    Some((
                        Source::point(
                            DVec3::new(at.x, at.y + f64::from(m.height()) * 0.6, at.z),
                            level,
                        ),
                        item,
                    ))
                });
            let dropped = self.dropped.iter().filter_map(move |dropped| {
                let (level, item) = brighter(
                    lum,
                    [Some(&*dropped.stack.item), None],
                    dropped.fire_ticks > 0,
                );
                if level == 0 {
                    return None;
                }
                let at = dropped.previous.lerp(dropped.position, alpha);
                Some((
                    Source::point(DVec3::new(at.x, at.y + 0.25, at.z), level),
                    item,
                ))
            });
            player.into_iter().chain(mobs).chain(dropped)
        })
    }
    /// The nearest LIGHTS sources, without building an intermediate list or owning item names.
    pub(super) fn gather_dynamic_lights(&mut self, camera: DVec3, alpha: f64) {
        if !self.settings.extras.dynamic_lights && self.mod_lights.lists.is_empty() {
            self.dynamic_lights.clear();
            return;
        }
        let _span = horizon_client::spans::guard("pr_light_gather");
        let mut out = std::mem::take(&mut self.dynamic_lights);
        dynamic_light::select_iter(
            self.dynamic_light_sources(alpha)
                .map(|(s, _)| s)
                .chain(self.mod_light_sources()),
            camera,
            &mut out,
        );
        self.dynamic_lights = out;
    }
}

#[cfg(test)]
mod tests {
    use mod_api::content::crash::{ModCall, enter_native_mod};
    use mod_api::{DynamicLight, DynamicLightShape as Shape};

    /// A mod's lights reach the frame from their places, whatever another mod sets; the entity one
    /// names is drawn with its whole levels at least, the player's hand too; the level's own light
    /// stays as it is, and an empty list or leaving the world puts them out.
    #[test]
    #[ignore = "daily"]
    fn a_mods_lights_are_drawn_and_raise_their_own_entity() {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            let as_mod = |id| {
                enter_native_mod(ModCall {
                    id,
                    hook: "client_tick",
                    part: None,
                })
            };
            let camera = glam::DVec3::new(0.5, 65.5, 0.5);
            let frame = |game: &mut crate::game::Game<'_>| {
                game.gather_dynamic_lights(camera, 0.0);
                game.dynamic_lights.clone()
            };
            assert!(!game.settings.extras.dynamic_lights);
            let feet = horizon_core::geometry::Vec3::new(0.5, 64.0, 0.5);
            game.player =
                Some(horizon_client::motion::PlayerMotion::new(game.motion, feet).unwrap());
            assert!(frame(game).is_empty());

            let player = game.own_entity_id() as u32;
            let mut torch = DynamicLight::new(Shape::Point([0.5, 65.0, 0.5]), 13.9);
            torch.falloff = 15.0 / 7.75;
            torch.entity = Some(player);
            let beam = DynamicLight::new(
                Shape::Column {
                    x: 4.5,
                    z: 0.5,
                    from_y: Some(70),
                },
                15.0,
            );
            {
                let _call = as_mod("one");
                assert!(game.set_dynamic_lights(vec![beam, torch]));
            }
            let own = [[0.0, -0.5, 0.0, 13.9], [0.0, -0.5, 0.0, 15.0 / 7.75]];
            let top = game.world.layout().max_y() as f32 - 65.5;
            assert_eq!(
                frame(game),
                [own, [[4.0, 4.5, 0.0, 15.0], [4.0, top, 0.0, 1.0]]]
            );
            // Whole levels, for that entity alone, and never less than the level's.
            let dark = game.world.light(0, 65, 0);
            assert_eq!(
                game.entity_light(player, 0, 65, 0),
                dark & 0xF0 | (dark & 15).max(13)
            );
            assert_eq!(game.entity_light(player + 1, 0, 65, 0), dark);
            assert_eq!(game.world.light(0, 65, 0), dark);

            let spark = DynamicLight::new(Shape::Segment([1.5, 65.5, 0.5], [2.5, 65.5, 0.5]), 3.0);
            {
                let _call = as_mod("two");
                assert!(game.set_dynamic_lights(vec![spark]));
                assert_eq!(frame(game).len(), 3);
                let mut wrong = spark;
                for level in [-1.0, 15.1, f32::NAN] {
                    wrong.level = level;
                    assert!(!game.set_dynamic_lights(vec![wrong]));
                }
                let lost = DynamicLight::new(Shape::Point([f64::NAN, 0.0, 0.0]), 3.0);
                assert!(!game.set_dynamic_lights(vec![lost]));
                assert_eq!(frame(game).len(), 3, "a refused list changes nothing");
            }
            {
                let _call = as_mod("one");
                assert!(game.set_dynamic_lights(Vec::new()));
            }
            assert_eq!(
                frame(game),
                [[[1.0, 0.0, 0.0, 3.0], [2.0, 0.0, 0.0, 1.0]]],
                "the other mod's stay"
            );
            assert_eq!(game.own_light(player), 0);

            game.options.execution_role =
                crate::game::execution_role::ExecutionRole::DedicatedServer;
            assert!(!game.set_dynamic_lights(vec![spark]));
        });
    }
}
