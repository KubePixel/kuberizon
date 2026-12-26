//! Horizon Extras' dynamic lights (docs/extras.md): a torch, lantern or other light source held by
//! a player or mob, dropped as an item, or an entity on fire lights the blocks and entities
//! around it. Not in vanilla; off by default. A client mod's own (`ClientHost::set_dynamic_lights`)
//! are drawn with them.
//!
//! Client-only and at render time: the light engine, chunk meshes and saves never see it. Each
//! frame the game picks the [`LIGHTS`] sources nearest the camera; terrain.wgsl and entity.wgsl
//! raise a vertex's block light to `level - distance * falloff` when that is brighter, so a light
//! that moves meshes nothing again. With none, the list is empty and the shaders skip the loop.
use crate::blocks::BlockFacts;
use glam::DVec3;
use horizon_world::registry::BlockRegistry;
use std::collections::HashMap;

/// Coloured lights the shaders read: `Globals.colored_lights` in gfx.rs, terrain.wgsl and entity.wgsl.
pub const MAX: usize = 16;
/// Lights the shaders read: `Globals.dynamic_lights`, as a flat `array<vec4<f32>, 128>`.
// shortcut: the 64 nearest the camera, bin them by section when a scene needs more
pub const LIGHTS: usize = 64;
/// Camera-relative start and level; camera-relative end (the start again for a point) and the
/// levels lost per block.
pub type Light = [[f32; 4]; 2];
/// Camera-relative position and radius; RGB intensity in a second vec4. The shaders read it as a flat
/// `array<vec4<f32>, 32>` (nested arrays need ARB_arrays_of_arrays, absent from GL below 4.3).
pub type Colored = [[f32; 4]; 2];

/// Nearest validated native visual lights; never enters gameplay lighting.
pub fn select_colored(
    sources: impl Iterator<Item = ([f64; 3], u32, f32, f32)>,
    camera: DVec3,
) -> Vec<Colored> {
    let mut nearest: Vec<_> = sources.collect();
    nearest.sort_by(|a, b| {
        (DVec3::from(a.0) - camera)
            .length_squared()
            .total_cmp(&(DVec3::from(b.0) - camera).length_squared())
    });
    nearest
        .into_iter()
        .take(MAX)
        .map(|(at, rgb, radius, intensity)| {
            let at = (DVec3::from(at) - camera).as_vec3();
            [
                [at.x, at.y, at.z, radius],
                [
                    ((rgb >> 16) & 255) as f32 / 255.0,
                    ((rgb >> 8) & 255) as f32 / 255.0,
                    (rgb & 255) as f32 / 255.0,
                    intensity,
                ],
            ]
        })
        .collect()
}
/// What an entity on fire gives off, as a lit campfire or fire block does.
pub const BURNING: u8 = 15;
/// Sources farther than this from the camera light nothing it can see well.
const REACH: f64 = 256.0;

/// How brightly each item glows when held or dropped.
#[derive(Debug, Default)]
pub struct Luminance(HashMap<String, u8>);

impl Luminance {
    /// A block item glows like its block's default state (`getLightEmission`): torches 14,
    /// lanterns and glowstone 15, a lit redstone torch 7; a furnace's item, unlit, not at all.
    pub fn new(facts: &BlockFacts, registry: &BlockRegistry) -> Self {
        let mut map = HashMap::new();
        for (id, state) in facts.states.iter().enumerate() {
            if state.emission == 0 || *state.item != *state.name {
                continue;
            }
            if registry.default_state(&state.name).map(|d| d.0 as usize) == Some(id) {
                map.insert(state.item.to_string(), state.emission);
            }
        }
        // A bucket of lava glows as lava does.
        map.insert("minecraft:lava_bucket".into(), 15);
        Self(map)
    }

    pub fn of(&self, item: &str) -> u8 {
        self.0.get(item).copied().unwrap_or(0)
    }

    /// The HDR tier of an item that glows, as its block's (`mesher::hdr_tier`), 0 for the rest.
    pub fn hdr_tier(&self, item: &str) -> u8 {
        let name = item.strip_prefix("minecraft:").unwrap_or(item);
        crate::mesher::hdr_tier(name, self.of(item)) & !crate::mesher::WHOLE
    }

    #[cfg(test)]
    fn from_pairs(pairs: &[(&str, u8)]) -> Self {
        Self(pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect())
    }
}

/// One light this frame, in world space: a segment, or a point where both ends are one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub at: DVec3,
    pub to: DVec3,
    /// 0 to 15.
    pub level: f32,
    /// Levels lost per block of distance.
    pub falloff: f32,
}

impl Source {
    /// A point that fades a level per block, as block light does.
    pub fn point(at: DVec3, level: u8) -> Self {
        Self {
            at,
            to: at,
            level: f32::from(level),
            falloff: 1.0,
        }
    }
    fn distance_squared(&self, from: DVec3) -> f64 {
        let along = self.to - self.at;
        let length = along.length_squared();
        let part = if length > 0.0 {
            ((from - self.at).dot(along) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (self.at + along * part).distance_squared(from)
    }
}

/// The [`LIGHTS`] sources nearest `camera` within reach, as the shaders read them. Overwrites `out`.
pub fn select(sources: &[Source], camera: DVec3, out: &mut Vec<Light>) {
    select_iter(sources.iter().copied(), camera, out);
}

/// Streaming selection with the same stable distance order as [`select`]. Only the best
/// [`LIGHTS`] sources are kept, and each source's distance is evaluated once.
pub fn select_iter(sources: impl IntoIterator<Item = Source>, camera: DVec3, out: &mut Vec<Light>) {
    out.clear();
    let mut near = [(0.0_f64, Source::point(DVec3::ZERO, 0)); LIGHTS];
    let mut len = 0;
    for source in sources {
        let distance = source.distance_squared(camera);
        // The original <= test also rejects NaN and infinite distances.
        if source.level <= 0.0 || !(0.0..=REACH * REACH).contains(&distance) {
            continue;
        }
        let at = near[..len].partition_point(|(d, _)| d.total_cmp(&distance).is_le());
        if at == LIGHTS {
            continue;
        }
        // Insert after equal distances: the first LIGHTS sources in input order win ties.
        let end = len.min(LIGHTS - 1);
        near.copy_within(at..end, at + 1);
        near[at] = (distance, source);
        len = (len + 1).min(LIGHTS);
    }
    out.extend(near[..len].iter().map(|(_, s)| {
        let [at, to] = [s.at, s.to].map(|p| (p - camera).as_vec3());
        [
            at.extend(s.level.min(15.0)).to_array(),
            to.extend(s.falloff).to_array(),
        ]
    }));
}

/// The block light a vertex at `pos` (camera-relative) gets from `lights`, 0 to 15: the WGSL
/// `dynamic_block_light` in Rust, for tests.
#[cfg(test)]
pub(crate) fn level_at(pos: [f32; 3], lights: &[Light]) -> f32 {
    let pos = glam::Vec3::from_array(pos);
    lights.iter().fold(0.0f32, |level, [a, b]| {
        let [at, to] = [a, b].map(|v| glam::Vec4::from_array(*v).truncate());
        let along = to - at;
        let part = (pos - at).dot(along) / along.length_squared().max(1e-6);
        let near = at + along * part.clamp(0.0, 1.0);
        level.max(a[3] - pos.distance(near) * b[3])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_shine_as_their_blocks() {
        use crate::mesher::{BRIGHT, INCANDESCENT};
        let lum = Luminance::from_pairs(&[
            ("minecraft:torch", 14),
            ("minecraft:glowstone", 15),
            ("minecraft:lava_bucket", 15),
            ("minecraft:campfire", 15),
        ]);
        assert_eq!(lum.hdr_tier("minecraft:torch"), INCANDESCENT);
        assert_eq!(lum.hdr_tier("minecraft:glowstone"), BRIGHT);
        assert_eq!(lum.hdr_tier("minecraft:lava_bucket"), INCANDESCENT);
        // Items carry no sprite thresholds: only the tier, not "all over".
        assert_eq!(lum.hdr_tier("minecraft:campfire"), BRIGHT);
        assert_eq!(lum.hdr_tier("minecraft:apple"), 0);
    }

    #[test]
    fn colored_sources_are_camera_relative_and_bounded() {
        let lights = select_colored(
            (0..20).map(|x| ([x as f64, 64.0, 0.0], 0xff8040, 5.0, 0.5)),
            DVec3::new(2.0, 64.0, 0.0),
        );
        assert_eq!(lights.len(), MAX);
        assert_eq!(lights[0][0][0], 0.0);
        assert_eq!(lights[0][1], [1.0, 128.0 / 255.0, 64.0 / 255.0, 0.5]);
    }

    #[test]
    fn nearest_sources_win() {
        let camera = DVec3::new(100.0, 64.0, 100.0);
        let mut sources: Vec<Source> = (0..90)
            .map(|i| Source::point(camera + DVec3::X * f64::from(i), 14))
            .collect();
        sources.push(Source::point(camera + DVec3::X * 0.5, 0));
        sources.push(Source::point(camera + DVec3::Z * 300.0, 15));
        let mut out = Vec::new();
        select(&sources, camera, &mut out);
        assert_eq!(out.len(), 64);
        assert_eq!(out[0], [[0.0, 0.0, 0.0, 14.0], [0.0, 0.0, 0.0, 1.0]]);
        assert_eq!(out[63][0][0], 63.0);
        select(&[], camera, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn streaming_selection_matches_stable_full_sort() {
        let camera = DVec3::new(30_000_000.0, -64.0, -30_000_000.0);
        let mut seed = 0x8469_d28b_314a_723fu64;
        let mut sources = Vec::new();
        for i in 0..2048 {
            let offset = std::array::from_fn::<_, 3, _>(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (seed % 601) as f64 - 300.0
            });
            sources.push(Source::point(camera + DVec3::from(offset), (i % 22) as u8));
        }
        sources.extend([
            Source::point(camera + DVec3::X * 256.0, 14),
            Source::point(camera - DVec3::X * 256.0, 15),
            Source::point(camera + DVec3::X * 256.0001, 15),
            Source::point(DVec3::splat(f64::NAN), 15),
            Source::point(DVec3::splat(f64::INFINITY), 15),
        ]);
        let reference = |input: &[Source], camera: DVec3| {
            let mut selected: Vec<_> = input
                .iter()
                .filter(|s| s.level > 0.0 && s.at.distance_squared(camera) <= 256.0 * 256.0)
                .collect();
            selected.sort_by(|a, b| {
                a.at.distance_squared(camera)
                    .total_cmp(&b.at.distance_squared(camera))
            });
            selected
                .into_iter()
                .take(64)
                .map(|s| {
                    let p = (s.at - camera).as_vec3();
                    [[p.x, p.y, p.z, s.level.min(15.0)], [p.x, p.y, p.z, 1.0]]
                })
                .collect::<Vec<_>>()
        };
        let mut out = vec![[[999.0; 4]; 2]; 70];
        for input in [sources.clone(), sources.into_iter().rev().collect()] {
            for n in [0, 1, 63, 64, 65, 100, input.len()] {
                select_iter(input[..n].iter().copied(), camera, &mut out);
                assert_eq!(out, reference(&input[..n], camera));
            }
            select_iter(input.iter().copied(), DVec3::splat(f64::NAN), &mut out);
            assert!(out.is_empty());
        }
    }

    #[test]
    fn equal_distances_keep_first_sources_and_reach_is_inclusive() {
        // Every source ties: neither a different position nor a different light level
        // may win the last slot just because it was inserted later.
        let side = |i: usize| if i.is_multiple_of(2) { 256.0 } else { -256.0 };
        let sources: Vec<_> = (0..100)
            .map(|i| Source::point(DVec3::X * side(i), (i % 15 + 1) as u8))
            .collect();
        let mut out = Vec::new();
        select_iter(sources, DVec3::ZERO, &mut out);
        assert_eq!(out.len(), 64);
        for (i, [light, _]) in out.iter().enumerate() {
            assert_eq!(*light, [side(i) as f32, 0.0, 0.0, (i % 15 + 1) as f32]);
        }
    }

    #[test]
    fn light_falls_off_a_level_per_block() {
        let light = |x: f64, level| {
            let mut out = Vec::new();
            select(&[Source::point(DVec3::X * x, level)], DVec3::ZERO, &mut out);
            out[0]
        };
        let torch = [light(0.0, 14)];
        assert_eq!(level_at([0.0, 0.0, 0.0], &torch), 14.0);
        assert_eq!(level_at([3.0, 4.0, 0.0], &torch), 9.0);
        assert_eq!(level_at([20.0, 0.0, 0.0], &torch), 0.0);
        let two = [light(0.0, 14), light(10.0, 15)];
        assert_eq!(level_at([8.0, 0.0, 0.0], &two), 13.0);
        assert_eq!(level_at([0.0; 3], &[]), 0.0);
    }

    /// A light with its own falloff, and a segment, which measures from its nearest point: 15 of
    /// `level - distance * 15 / 7.75` is gone at 7.75 blocks, and 14 before 7.24.
    #[test]
    fn a_segment_fades_by_its_own_falloff_from_its_nearest_point() {
        let camera = DVec3::new(1000.5, 64.0, -2000.5);
        let mut out = Vec::new();
        let lit = |source: Source, at: [f64; 3], out: &mut Vec<Light>| {
            select(&[source], camera, out);
            level_at((DVec3::from(at) - camera).as_vec3().to_array(), out)
        };
        let torch = Source {
            falloff: 15.0 / 7.75,
            ..Source::point(DVec3::new(1000.0, 65.0, -2000.0), 14)
        };
        for (blocks, level) in [
            (0.0, 14.0),
            (0.5, 13.0323),
            (1.0, 12.0645),
            (3.0, 8.1935),
            (5.0, 4.3226),
            (7.0, 0.4516),
            (7.5, 0.0),
            (20.0, 0.0),
        ] {
            for at in [
                [1000.0 + blocks, 65.0, -2000.0],
                [1000.0, 65.0 - blocks, -2000.0],
                [1000.0 + blocks * 0.6, 65.0, -2000.0 - blocks * 0.8],
            ] {
                let got = lit(torch, at, &mut out);
                assert!(
                    (got - level).abs() < 1e-3,
                    "{blocks} blocks: {got}, not {level}"
                );
            }
        }
        // A beam up from y 70, and one between two places: beside it, past its ends.
        let beam = Source {
            to: torch.at + DVec3::Y * 255.0,
            at: torch.at + DVec3::Y * 5.0,
            level: 15.0,
            ..torch
        };
        for (at, blocks) in [
            ([1002.0, 200.0, -2000.0], 2.0),
            ([1000.0, 67.0, -2000.0], 3.0),
            ([1003.0, 66.0, -2000.0], 5.0),
        ] {
            let (got, level) = (lit(beam, at, &mut out), 15.0 - blocks * 15.0 / 7.75);
            assert!((got - level).abs() < 1e-3, "{at:?}: {got}, not {level}");
        }
        // It is as near as its nearest point: the beam's middle is at the camera's height.
        select(&[beam], DVec3::new(1000.0, 190.0, -2000.0), &mut out);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn item_luminance() {
        let l = Luminance::from_pairs(&[("minecraft:torch", 14)]);
        assert_eq!(l.of("minecraft:torch"), 14);
        assert_eq!(l.of("minecraft:stone"), 0);
    }
}
