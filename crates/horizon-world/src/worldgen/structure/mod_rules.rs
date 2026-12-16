//! Structure rules a mod registers in code, handed over once at startup next to
//! [`mod_types`](super::mod_types): structure sets a mod switches off, the
//! structure processor types a processor list names (`"processor_type":
//! "modid:thing"`) and the placement types a structure set names
//! (`"placement": {"type": "modid:thing"}`). Read while a bundle's structures
//! decode, and by the processors while a template places, on the worldgen
//! worker threads: a type keeps no mutable state.
use super::{BlockInfo, StructureResources, processor::PlaceSettings};
use crate::{
    heightmap::HeightmapType, registry::BlockStateId, worldgen::placement::PlacementQueryError,
};
use horizon_core::{nbt::Tag, position::ChunkPos};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

/// What a mod's processor reads and writes around the block it processes: the
/// level the template places into, as `ProcessorLevel` shows it to the mod.
pub trait ModProcessorWorld {
    /// The block at `pos` in the region being generated.
    fn block_state(&mut self, pos: [i32; 3]) -> Result<BlockStateId, PlacementQueryError>;
    /// Whether the fluid at `pos` is empty.
    fn fluid_is_empty(&mut self, pos: [i32; 3]) -> Result<bool, PlacementQueryError>;
    /// The heightmap's first free height at (x, z).
    fn height(&mut self, kind: HeightmapType, x: i32, z: i32) -> Result<i32, PlacementQueryError>;
    /// `ChunkAccess.setBlockState(pos, state, false)`: a write past the template.
    fn set_chunk_block(
        &mut self,
        pos: [i32; 3],
        state: BlockStateId,
    ) -> Result<(), PlacementQueryError>;
}

/// Where a processor's block sits in its template's placement.
#[derive(Clone, Copy, Debug)]
pub struct ProcessorSite {
    /// The piece's position (`StructureTemplate.placeInWorld`'s `pos`).
    pub origin: [i32; 3],
    /// The structure's pivot (its `reference`).
    pub reference: [i32; 3],
    /// The block's position in the untransformed template.
    pub relative: [i32; 3],
}

/// An entity a template saved, moved and turned with the template, as
/// `StructureProcessor.processEntity` sees it.
#[derive(Clone, Debug)]
pub struct EntityPlacement {
    /// Where the entity stands.
    pub pos: [f64; 3],
    /// The block it hangs on or stands in.
    pub block_pos: [i32; 3],
    /// Its saved NBT, before the placement turns its rotation and facing.
    pub nbt: horizon_core::nbt::Compound,
}

/// A structure processor type's engine side: vanilla's `StructureProcessor`
/// bound to its `StructureProcessorType`, as the executable's adapter sees it.
pub trait ModProcessorType: Send + Sync {
    /// Prepare a processor definition once at load; the game owns the JSON-to-NBT boundary.
    fn prepare_config(&self, config: &serde_json::Value) -> Result<Arc<Tag>, String>;
    /// `StructureProcessor.processBlock`: the block that takes `info`'s place,
    /// or None to remove it.
    #[allow(clippy::too_many_arguments)]
    fn process_block(
        &self,
        world: &mut dyn ModProcessorWorld,
        resources: &StructureResources,
        config: &Arc<Tag>,
        site: ProcessorSite,
        info: BlockInfo,
        settings: &mut PlaceSettings<'_>,
    ) -> Result<Option<BlockInfo>, PlacementQueryError>;
    /// `StructureProcessor.processEntity`: the entity that takes `entity`'s
    /// place, or None to drop it.
    fn process_entity(
        &self,
        config: &Arc<Tag>,
        entity: EntityPlacement,
        settings: &PlaceSettings<'_>,
    ) -> Option<EntityPlacement>;
}

/// A structure placement type's engine side: vanilla's `StructurePlacement`
/// subclass, whose `isPlacementChunk` a mod's code answers.
pub trait ModPlacementType: Send + Sync {
    /// Prepare a placement definition once at load; the game owns the JSON-to-NBT boundary.
    fn prepare_config(&self, config: &serde_json::Value) -> Result<Arc<Tag>, String>;
    /// `StructurePlacement.isPlacementChunk` for `chunk`: the set's own
    /// frequency and exclusion zone still apply after a true answer, as they
    /// do after vanilla's. `origin` is the generator's origin chunk.
    fn is_placement_chunk(
        &self,
        seed: i64,
        salt: i32,
        config: &Arc<Tag>,
        chunk: ChunkPos,
        origin: ChunkPos,
    ) -> bool;
    /// `RandomSpreadStructurePlacement.spacing()` of a type extending it, for the
    /// locate search; `None` leaves the set out of it, as vanilla does.
    fn spacing(&self, seed: i64, salt: i32, config: &Arc<Tag>, origin: ChunkPos) -> Option<i32> {
        let _ = (seed, salt, config, origin);
        None
    }
    /// `getPotentialStructureChunk` for the square holding `chunk`; `None` lets the
    /// registry take the square's first placement chunk.
    fn potential_chunk(
        &self,
        seed: i64,
        salt: i32,
        config: &Arc<Tag>,
        chunk: ChunkPos,
        origin: ChunkPos,
    ) -> Option<ChunkPos> {
        let _ = (seed, salt, config, chunk, origin);
        None
    }
}

/// What the mods registered in code, set once before any world opens.
#[derive(Default, Clone)]
pub struct ModStructureRules {
    /// Structure sets switched off (`minecraft:strongholds`): the registry decodes
    /// none of them, so they never start and never answer a locate.
    pub disabled_sets: BTreeSet<String>,
    /// `modid:thing` → processor type.
    pub processors: BTreeMap<String, Arc<dyn ModProcessorType>>,
    /// `modid:thing` → placement type.
    pub placements: BTreeMap<String, Arc<dyn ModPlacementType>>,
}

static RULES: OnceLock<ModStructureRules> = OnceLock::new();
static EMPTY: ModStructureRules = ModStructureRules {
    disabled_sets: BTreeSet::new(),
    processors: BTreeMap::new(),
    placements: BTreeMap::new(),
};

#[cfg(test)]
thread_local! {
    /// The rules a test installs, in place of the process-wide table.
    static TEST_RULES: std::cell::Cell<Option<&'static ModStructureRules>> =
        const { std::cell::Cell::new(None) };
}

/// Install the process-wide rules once; a second installation keeps the first.
pub fn install_mod_structure_rules(rules: ModStructureRules) -> Result<(), ModStructureRules> {
    RULES.set(rules)
}

/// The installed rules: empty until the executable installs the mods', and a
/// test's own while one is installed.
pub fn mod_structure_rules() -> &'static ModStructureRules {
    #[cfg(test)]
    if let Some(rules) = TEST_RULES.get() {
        return rules;
    }
    RULES.get().unwrap_or(&EMPTY)
}

#[cfg(test)]
/// Runs `with` over a test's own rules, as the registry and the processors read them.
pub fn with_test_rules<T>(rules: &ModStructureRules, with: impl FnOnce() -> T) -> T {
    let leaked: &'static ModStructureRules = Box::leak(Box::new(rules.clone()));
    let prev = TEST_RULES.replace(Some(leaked));
    let out = with();
    TEST_RULES.set(prev);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worldgen::{
        anchor::WorldGenerationContext,
        biome::BiomeId,
        block_feature::FeatureBlockBindings,
        structure::{
            StateTransforms,
            jigsaw::JigsawContext,
            mod_types::{ModStructureType, ModStructureTypes, tests::Boxed, with_test_types},
            start::{NoiseColumnTarget, StartContext, StructureRegistry},
        },
    };
    use serde_json::json;

    /// Places a start only in chunk (3, 4), whatever the seed.
    struct AtThreeFour;
    impl ModPlacementType for AtThreeFour {
        fn prepare_config(&self, config: &serde_json::Value) -> Result<Arc<Tag>, String> {
            horizon_core::json_nbt::json_to_tag(config)
                .map(Arc::new)
                .map_err(|e| e.to_string())
        }
        fn is_placement_chunk(
            &self,
            _: i64,
            _: i32,
            _: &Arc<Tag>,
            chunk: ChunkPos,
            _: ChunkPos,
        ) -> bool {
            (chunk.x, chunk.z) == (3, 4)
        }
    }

    struct Flat;
    impl JigsawContext for Flat {
        fn min_y(&self) -> i32 {
            -64
        }
        fn max_y(&self) -> i32 {
            320
        }
        fn base_height(&mut self, _: i32, _: i32, _: HeightmapType) -> i32 {
            63
        }
        fn column_has_valid_biome(&mut self, _: i32, _: i32, _: i32, _: i32) -> bool {
            true
        }
    }
    impl StartContext for Flat {
        fn seed(&self) -> i64 {
            7
        }
        fn sea_level(&self) -> i32 {
            63
        }
        fn base_column(&mut self, _: i32, _: i32, _: HeightmapType) -> Vec<bool> {
            unimplemented!()
        }
        fn base_columns_by(
            &mut self,
            _: i32,
            _: i32,
            _: usize,
            _: &dyn Fn(usize) -> HeightmapType,
        ) -> Vec<Vec<bool>> {
            unimplemented!()
        }
        fn noise_column_into(&mut self, _: i32, _: i32, _: &mut dyn NoiseColumnTarget) {
            unimplemented!()
        }
        fn cold_enough_to_snow(&mut self, _: BiomeId, _: [i32; 3]) -> bool {
            false
        }
        fn generation(&self) -> WorldGenerationContext {
            WorldGenerationContext::new(-64, 384, 63)
        }
        fn noise_biome(&mut self, _: [i32; 3]) -> BiomeId {
            BiomeId(0)
        }
        fn noise_biomes(&mut self, quarts: &[[i32; 3]]) -> Vec<BiomeId> {
            quarts.iter().map(|_| BiomeId(0)).collect()
        }
        fn set_valid_biomes(&mut self, _: Option<&BTreeSet<BiomeId>>) {}
    }

    /// A start in chunk (3, 4) of the sets of `rules`, by name.
    fn starts_of(rules: &ModStructureRules) -> Vec<String> {
        let types: ModStructureTypes = BTreeMap::from([(
            "testmod:boxed".to_owned(),
            Arc::new(Boxed(vec![[0, 0, 0]])) as Arc<dyn ModStructureType>,
        )]);
        let tower = json!({"type": "testmod:boxed", "biomes": "minecraft:plains"}).to_string();
        let one = |structure: &str, placement: serde_json::Value| {
            json!({"structures": [{"structure": structure, "weight": 1}],
                "placement": placement})
            .to_string()
        };
        // Vanilla's `minecraft:mineshafts` on a placement that picks every chunk, and a
        // mod set on the mod's own placement type.
        let sets = BTreeMap::from([
            (
                "minecraft:mineshafts".to_owned(),
                one(
                    "testmod:tower",
                    json!({"type": "minecraft:random_spread", "spacing": 1, "separation": 0}),
                ),
            ),
            (
                "testmod:towers".to_owned(),
                one(
                    "testmod:tower2",
                    json!({"type": "testmod:at_three_four", "salt": 9}),
                ),
            ),
        ]);
        let names = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"];
        let blocks: &'static _ = Box::leak(Box::new(
            crate::registry::BlockRegistry::from_nbt(&Tag::compound([
                ("DataVersion", Tag::Int(crate::DATA_VERSION)),
                (
                    "states",
                    Tag::List(
                        names
                            .iter()
                            .map(|n| Tag::compound([("id", Tag::String((*n).into()))]))
                            .collect(),
                    ),
                ),
                (
                    "defaults",
                    Tag::Compound(
                        names
                            .iter()
                            .enumerate()
                            .map(|(i, n)| ((*n).into(), Tag::Int(i as i32)))
                            .collect(),
                    ),
                ),
            ]))
            .unwrap(),
        ));
        let resources = StructureResources::new(
            blocks,
            StateTransforms::default(),
            std::path::Path::new("unused"),
            BTreeMap::new(),
            &BTreeMap::new(),
        );
        let bindings = FeatureBlockBindings::new(blocks, BTreeSet::new()).unwrap();
        with_test_rules(rules, || {
            with_test_types(&types, || {
                let registry = StructureRegistry::new(
                    &BTreeMap::from([
                        ("testmod:tower".to_owned(), tower.clone()),
                        ("testmod:tower2".to_owned(), tower),
                    ]),
                    &sets,
                    BTreeMap::new(),
                    &|_| Ok(BTreeSet::from([BiomeId(0)])),
                    &types,
                )
                .unwrap();
                let possible: Vec<usize> = (0..registry.sets.len()).collect();
                super::super::start::create_starts(
                    &registry,
                    &resources,
                    &bindings,
                    &mut Flat,
                    &possible,
                    &BTreeMap::new(),
                    ChunkPos::new(3, 4),
                )
                .into_iter()
                .map(|start| {
                    registry
                        .sets
                        .iter()
                        .find(|set| set.structures.iter().any(|(s, _)| *s == start.structure))
                        .map_or_else(String::new, |set| set.name.clone())
                })
                .collect()
            })
        })
    }

    /// A random-spread-like mod type: a start at (3, 4) of every 8-chunk square, and
    /// its own potential chunk only in the square at the origin.
    struct Spaced;
    impl ModPlacementType for Spaced {
        fn prepare_config(&self, config: &serde_json::Value) -> Result<Arc<Tag>, String> {
            AtThreeFour.prepare_config(config)
        }
        fn is_placement_chunk(
            &self,
            _: i64,
            _: i32,
            _: &Arc<Tag>,
            c: ChunkPos,
            _: ChunkPos,
        ) -> bool {
            (c.x.rem_euclid(8), c.z.rem_euclid(8)) == (3, 4)
        }
        fn spacing(&self, _: i64, _: i32, _: &Arc<Tag>, _: ChunkPos) -> Option<i32> {
            Some(8)
        }
        fn potential_chunk(
            &self,
            _: i64,
            _: i32,
            _: &Arc<Tag>,
            c: ChunkPos,
            _: ChunkPos,
        ) -> Option<ChunkPos> {
            ((c.x.div_euclid(8), c.z.div_euclid(8)) == (0, 0)).then(|| ChunkPos::new(5, 5))
        }
    }

    /// `findNearestMapStructure` walks a mod type's squares as a random spread's: by
    /// its spacing, at its own potential chunk or else the square's placement chunk;
    /// a type with no spacing is left out, as vanilla leaves out other placements.
    #[test]
    fn a_mod_placement_with_a_spacing_is_searched_by_its_squares() {
        let mut rules = ModStructureRules::default();
        rules
            .placements
            .insert("testmod:spaced".into(), Arc::new(Spaced));
        rules
            .placements
            .insert("testmod:at_three_four".into(), Arc::new(AtThreeFour));
        let set = |ty: &str| {
            json!({"structures": [{"structure": "testmod:tower", "weight": 1}],
                "placement": {"type": ty, "salt": 3}})
            .to_string()
        };
        let tower = json!({"type": "testmod:boxed", "biomes": "minecraft:plains"}).to_string();
        let types: ModStructureTypes = BTreeMap::from([(
            "testmod:boxed".to_owned(),
            Arc::new(Boxed(vec![[0, 0, 0]])) as Arc<dyn ModStructureType>,
        )]);
        with_test_rules(&rules, || {
            with_test_types(&types, || {
                let registry = StructureRegistry::new(
                    &BTreeMap::from([("testmod:tower".to_owned(), tower)]),
                    &BTreeMap::from([
                        ("testmod:spaced".to_owned(), set("testmod:spaced")),
                        ("testmod:at".to_owned(), set("testmod:at_three_four")),
                    ]),
                    BTreeMap::new(),
                    &|_| Ok(BTreeSet::from([BiomeId(0)])),
                    &types,
                )
                .unwrap();
                let by = |name: &str| registry.sets.iter().find(|s| s.name == name).unwrap();
                let (spaced, at) = (by("testmod:spaced"), by("testmod:at"));
                assert_eq!(registry.search_spacing(spaced, 7), Some(8));
                assert_eq!(registry.search_spacing(at, 7), None);
                // The type's own answer in its square, the scan of (3, 4) elsewhere.
                assert_eq!(
                    registry.search_potential_chunk(spaced, 7, 2, 7),
                    Some(ChunkPos::new(5, 5))
                );
                assert_eq!(
                    registry.search_potential_chunk(spaced, 7, -1, 17),
                    Some(ChunkPos::new(-5, 20))
                );
            })
        });
    }

    /// A mod's placement type decides its set's start chunk, and a vanilla set a mod
    /// disabled starts nothing: it is not in the registry at all.
    #[test]
    fn a_mod_placement_places_and_a_disabled_vanilla_set_does_not_generate() {
        let mut rules = ModStructureRules::default();
        rules
            .placements
            .insert("testmod:at_three_four".into(), Arc::new(AtThreeFour));
        assert_eq!(
            starts_of(&rules),
            ["minecraft:mineshafts", "testmod:towers"],
            "both sets start in chunk (3, 4) before the mod disables one"
        );
        rules.disabled_sets.insert("minecraft:mineshafts".into());
        assert_eq!(starts_of(&rules), ["testmod:towers"]);
        // A mod's placement refuses every other chunk.
        let mut other = ModStructureRules::default();
        other
            .placements
            .insert("testmod:at_three_four".into(), Arc::new(AtThreeFour));
        assert!(!AtThreeFour.is_placement_chunk(
            7,
            9,
            &Arc::new(Tag::Byte(0)),
            ChunkPos::new(4, 3),
            ChunkPos::new(0, 0)
        ));
    }
}
