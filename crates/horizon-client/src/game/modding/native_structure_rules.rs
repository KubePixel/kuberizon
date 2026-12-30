//! The engine side of the structure rules a mod registers: its processor types and
//! placement types as the worldgen workers call them, the structure sets it disabled,
//! and the callbacks of `structure_start_check`, `structure_template_placing`,
//! `structure_template_placed` and `jigsaw_pool_expanded`. `mod_api` keeps only the
//! API's traits.
use super::native_worldgen::WorkerResources;
use horizon_core::{
    nbt::Tag,
    position::ChunkPos as EngineChunk,
    random::{LegacyRandom, position_seed},
};
use horizon_world::native_worldgen_hooks::{
    PoolPieceInfo, StartCheck, StructureHooks, TemplatePlacement,
};
use horizon_world::worldgen::{
    placement::PlacementQueryError,
    structure::{
        BlockInfo, Mirror, Rotation,
        mod_rules::{
            EntityPlacement, ModPlacementType, ModProcessorType, ModProcessorWorld,
            ModStructureRules, ProcessorSite,
        },
        processor::{PlaceSettings, ProcessorRandom},
    },
};
use mod_api::{
    BlockKey, BlockMetadata, BlockState, ChunkPos, HeightmapType, HookId, JigsawPieceInfo,
    ProcessSettings, ProcessedBlock, ProcessedEntity, ProcessorLevel, StructurePlacementContext,
    StructurePlacementType, StructureProcessor, StructureRandom,
};
use std::sync::Arc;

impl super::Game<'_> {
    /// `Host::set_jigsaw_pools_distinct`: one setting for the process, whose worldgen threads read it.
    pub(in crate::game) fn set_jigsaw_pools_distinct(&self, distinct: bool) {
        horizon_world::worldgen::structure::jigsaw::set_pools_distinct(distinct);
    }
    /// `Host::set_jigsaws_shuffled_by_priority`: as above.
    pub(in crate::game) fn set_jigsaws_shuffled_by_priority(&self, by_priority: bool) {
        horizon_world::worldgen::structure::jigsaw::set_shuffled_by_priority(by_priority);
    }
    /// `Host::set_blocked_jigsaws_skipped`: as above.
    pub(in crate::game) fn set_blocked_jigsaws_skipped(&self, skipped: bool) {
        horizon_world::worldgen::structure::jigsaw::set_blocked_skipped(skipped);
    }
}

fn api_rotation(rotation: Rotation) -> mod_api::StructureRotation {
    match rotation {
        Rotation::None => mod_api::StructureRotation::None,
        Rotation::Clockwise90 => mod_api::StructureRotation::Clockwise90,
        Rotation::Clockwise180 => mod_api::StructureRotation::Clockwise180,
        Rotation::Counterclockwise90 => mod_api::StructureRotation::Counterclockwise90,
    }
}

fn api_mirror(mirror: Mirror) -> mod_api::StructureMirror {
    match mirror {
        Mirror::None => mod_api::StructureMirror::None,
        Mirror::LeftRight => mod_api::StructureMirror::LeftRight,
        Mirror::FrontBack => mod_api::StructureMirror::FrontBack,
    }
}

pub(super) fn engine_heightmap(kind: HeightmapType) -> horizon_world::heightmap::HeightmapType {
    use horizon_world::heightmap::HeightmapType as Engine;
    match kind {
        HeightmapType::WorldSurfaceWg => Engine::WorldSurfaceWg,
        HeightmapType::WorldSurface => Engine::WorldSurface,
        HeightmapType::OceanFloorWg => Engine::OceanFloorWg,
        HeightmapType::OceanFloor => Engine::OceanFloor,
        HeightmapType::MotionBlocking => Engine::MotionBlocking,
        HeightmapType::MotionBlockingNoLeaves => Engine::MotionBlockingNoLeaves,
        _ => Engine::WorldSurfaceWg,
    }
}

pub(super) fn convert_config(id: &str, config: &serde_json::Value) -> Result<Arc<Tag>, String> {
    crate::json_nbt::json_to_tag(config)
        .map(Arc::new)
        .map_err(|error| format!("{id}: {error}"))
}

/// The engine's placement, as a [`ProcessorLevel`].
struct Level<'a, 'b> {
    world: &'a mut dyn ModProcessorWorld,
    worker: &'a WorkerResources,
    registry: &'static horizon_world::registry::BlockRegistry,
    settings: &'a mut PlaceSettings<'b>,
    /// The position-seeded random used while the placement has none of its own.
    seeded: LegacyRandom,
}

impl ProcessorLevel for Level<'_, '_> {
    fn metadata(&self) -> &dyn BlockMetadata {
        self.worker.metadata
    }
    fn state(&self, block: BlockKey) -> BlockState {
        self.worker.state(block)
    }
    fn state_with(&self, block: BlockKey, properties: &[(&str, &str)]) -> BlockState {
        self.worker.state_with(self.registry, block, properties)
    }
    fn is_air(&self, state: BlockState) -> bool {
        self.worker.is_air(state)
    }
    fn block(&mut self, pos: [i32; 3]) -> Option<BlockState> {
        let state = self.world.block_state(pos).ok()?;
        self.worker.index.to_api(state).ok()
    }
    fn fluid_is_empty(&mut self, pos: [i32; 3]) -> bool {
        self.world.fluid_is_empty(pos).unwrap_or(false)
    }
    fn height(&mut self, kind: HeightmapType, x: i32, z: i32) -> Option<i32> {
        self.world.height(engine_heightmap(kind), x, z).ok()
    }
    fn set_chunk_block(&mut self, pos: [i32; 3], state: BlockState) -> bool {
        let Ok(state) = self.worker.index.to_engine(state) else {
            return false;
        };
        self.world.set_chunk_block(pos, state).is_ok()
    }
    fn random(&mut self, pos: [i32; 3]) -> &mut dyn StructureRandom {
        // `StructurePlaceSettings.getRandom(pos)`: the shared random, else one seeded by `pos`.
        if self.settings.random.is_none() {
            self.seeded = LegacyRandom::new(position_seed(horizon_core::position::BlockPos::new(
                pos[0], pos[1], pos[2],
            )));
        }
        self
    }
}
impl Level<'_, '_> {
    fn draw<T>(&mut self, draw: impl FnOnce(&mut dyn ProcessorRandom) -> T) -> T {
        match self.settings.random.as_deref_mut() {
            Some(random) => draw(random),
            None => draw(&mut self.seeded),
        }
    }
}
impl StructureRandom for Level<'_, '_> {
    fn next_int_bound(&mut self, bound: i32) -> i32 {
        self.draw(|r| r.int(bound))
    }
    fn next_long(&mut self) -> i64 {
        self.draw(|r| r.long())
    }
    fn next_float(&mut self) -> f32 {
        self.draw(|r| r.float())
    }
    fn next_double(&mut self) -> f64 {
        self.draw(|r| r.double())
    }
    fn next_boolean(&mut self) -> bool {
        self.draw(|r| r.boolean())
    }
}

fn process_settings(
    site: ProcessorSite,
    settings: &PlaceSettings<'_>,
    config: &Arc<Tag>,
) -> ProcessSettings {
    ProcessSettings::new(
        api_mirror(settings.mirror),
        api_rotation(settings.rotation),
        settings.pivot,
        settings.bounding_box,
        site.origin,
        site.reference,
        site.relative,
        config.clone(),
    )
}

/// A mod's processor, as a processor list runs it.
struct ProcessorAdapter {
    id: String,
    inner: Arc<dyn StructureProcessor>,
}

impl ModProcessorType for ProcessorAdapter {
    fn prepare_config(&self, config: &serde_json::Value) -> Result<Arc<Tag>, String> {
        convert_config(&self.id, config)
    }
    fn process_block(
        &self,
        world: &mut dyn ModProcessorWorld,
        resources: &horizon_world::worldgen::structure::StructureResources,
        config: &Arc<Tag>,
        site: ProcessorSite,
        info: BlockInfo,
        settings: &mut PlaceSettings<'_>,
    ) -> Result<Option<BlockInfo>, PlacementQueryError> {
        let worker = WorkerResources::get(resources.registry)?;
        let state = worker
            .index
            .to_api(info.state)
            .map_err(|_| PlacementQueryError::Unavailable)?;
        let block = ProcessedBlock {
            pos: info.pos,
            state,
            nbt: info.nbt.map(|nbt| *nbt),
        };
        let api_settings = process_settings(site, settings, config);
        let mut level = Level {
            world,
            worker,
            registry: resources.registry,
            settings,
            seeded: LegacyRandom::new(0),
        };
        let Some(out) = self.inner.process_block(&mut level, block, &api_settings) else {
            return Ok(None);
        };
        let state = worker.index.to_engine(out.state).map_err(|_| {
            PlacementQueryError::Failed(format!("{}: a state the game lacks", self.id))
        })?;
        Ok(Some(BlockInfo {
            pos: out.pos,
            state,
            nbt: out.nbt.map(Box::new),
        }))
    }
    fn process_entity(
        &self,
        config: &Arc<Tag>,
        entity: EntityPlacement,
        settings: &PlaceSettings<'_>,
    ) -> Option<EntityPlacement> {
        let site = ProcessorSite {
            origin: [0; 3],
            reference: [0; 3],
            relative: [0; 3],
        };
        let out = self.inner.process_entity(
            ProcessedEntity {
                pos: entity.pos,
                block_pos: entity.block_pos,
                nbt: entity.nbt,
            },
            &process_settings(site, settings, config),
        )?;
        Some(EntityPlacement {
            pos: out.pos,
            block_pos: out.block_pos,
            nbt: out.nbt,
        })
    }
}

/// A mod's placement type, as a structure set asks it.
struct PlacementAdapter {
    id: String,
    inner: Arc<dyn StructurePlacementType>,
}

struct PlacementCall<'a> {
    seed: i64,
    salt: i32,
    origin: EngineChunk,
    config: &'a Arc<Tag>,
}
impl StructurePlacementContext for PlacementCall<'_> {
    fn seed(&self) -> i64 {
        self.seed
    }
    fn salt(&self) -> i32 {
        self.salt
    }
    fn origin(&self) -> ChunkPos {
        ChunkPos::new(self.origin.x, self.origin.z)
    }
    fn config(&self) -> Arc<Tag> {
        self.config.clone()
    }
}

impl ModPlacementType for PlacementAdapter {
    fn prepare_config(&self, config: &serde_json::Value) -> Result<Arc<Tag>, String> {
        convert_config(&self.id, config)
    }
    fn is_placement_chunk(
        &self,
        seed: i64,
        salt: i32,
        config: &Arc<Tag>,
        chunk: EngineChunk,
        origin: EngineChunk,
    ) -> bool {
        let mut call = PlacementCall {
            seed,
            salt,
            origin,
            config,
        };
        self.inner
            .is_placement_chunk(&mut call, ChunkPos::new(chunk.x, chunk.z))
    }
    fn spacing(&self, seed: i64, salt: i32, config: &Arc<Tag>, origin: EngineChunk) -> Option<i32> {
        let mut call = PlacementCall {
            seed,
            salt,
            origin,
            config,
        };
        self.inner.spacing(&mut call)
    }
    fn potential_chunk(
        &self,
        seed: i64,
        salt: i32,
        config: &Arc<Tag>,
        chunk: EngineChunk,
        origin: EngineChunk,
    ) -> Option<EngineChunk> {
        let mut call = PlacementCall {
            seed,
            salt,
            origin,
            config,
        };
        let chunk = self.inner.potential_chunk(&mut call, api_chunk(chunk))?;
        Some(EngineChunk::new(chunk.x, chunk.z))
    }
}

/// What the mods registered in code, for the engine's `StructureRegistry` and processors.
pub(in crate::game) fn installed_structure_rules() -> ModStructureRules {
    ModStructureRules {
        disabled_sets: mod_api::__private::disabled_structure_sets()
            .into_iter()
            .collect(),
        processors: mod_api::__private::structure_processor_declarations()
            .into_iter()
            .map(|(id, inner)| {
                let adapter: Arc<dyn ModProcessorType> = Arc::new(ProcessorAdapter {
                    id: id.clone(),
                    inner,
                });
                (id, adapter)
            })
            .collect(),
        placements: mod_api::__private::structure_placement_declarations()
            .into_iter()
            .map(|(id, inner)| {
                let adapter: Arc<dyn ModPlacementType> = Arc::new(PlacementAdapter {
                    id: id.clone(),
                    inner,
                });
                (id, adapter)
            })
            .collect(),
    }
}

fn api_chunk(chunk: EngineChunk) -> ChunkPos {
    ChunkPos::new(chunk.x, chunk.z)
}

/// `structure_start_check`: false when a mod vetoed the start. Nothing is built while no
/// mod listens.
pub(crate) fn start_allowed(check: &StartCheck<'_>) -> bool {
    if !mod_api::__private::listened(HookId::StructureStartCheck) {
        return true;
    }
    let mut cancel = false;
    super::native_worldgen_parts::with_host(|host| {
        mod_api::world::structure_rules::native_structure_start_check(
            host,
            check.structure,
            check.set,
            api_chunk(check.chunk),
            check.seed,
            &mut cancel,
        );
    });
    !cancel
}

/// `structure_template_placing`: false when a mod stopped the placement.
pub(crate) fn template_may_place(placement: &TemplatePlacement<'_>) -> bool {
    if !mod_api::__private::listened(HookId::StructureTemplatePlacing) {
        return true;
    }
    let mut cancel = false;
    super::native_worldgen_parts::with_host(|host| {
        mod_api::world::structure_rules::native_structure_template_placing(
            host,
            placement.template,
            placement.origin,
            api_rotation(placement.rotation),
            api_mirror(placement.mirror),
            placement.bounds,
            &mut cancel,
        );
    });
    !cancel
}

/// `structure_template_placed`.
pub(crate) fn template_placed(placement: &TemplatePlacement<'_>) {
    if !mod_api::__private::listened(HookId::StructureTemplatePlaced) {
        return;
    }
    super::native_worldgen_parts::with_host(|host| {
        mod_api::world::structure_rules::native_structure_template_placed(
            host,
            placement.template,
            placement.origin,
            api_rotation(placement.rotation),
            api_mirror(placement.mirror),
            placement.bounds,
        );
    });
}

/// `jigsaw_pool_expanded`.
pub(crate) fn pool_expanded(structure: &str, chunk: EngineChunk, pieces: &[PoolPieceInfo<'_>]) {
    if !mod_api::__private::listened(HookId::JigsawPoolExpanded) {
        return;
    }
    let pieces: Vec<JigsawPieceInfo> = pieces
        .iter()
        .map(|piece| {
            JigsawPieceInfo::new(
                piece.kind.to_owned(),
                piece.template.to_owned(),
                piece.processors.clone(),
                piece.feature.to_owned(),
                piece.projection.to_owned(),
                piece.position,
                api_rotation(piece.rotation),
                piece.bounds,
            )
        })
        .collect();
    super::native_worldgen_parts::with_host(|host| {
        mod_api::world::structure_rules::native_jigsaw_pool_expanded(
            host,
            structure,
            api_chunk(chunk),
            &pieces,
        );
    });
}

/// The callbacks the engine installs once at startup.
pub(in crate::game) fn structure_hooks() -> StructureHooks {
    StructureHooks {
        structure_start_check: start_allowed,
        template_placing: template_may_place,
        template_placed,
        pool_expanded,
        feature_placing: super::native_feature_rules::feature_may_place,
    }
}

#[cfg(test)]
pub(in crate::game) mod tests {
    use super::*;
    use horizon_core::{bounding_box::BoundingBox, nbt::Compound};
    use horizon_world::native_load_context::{DataLoadOrigin, LoadContext, LoadInputs};
    use horizon_world::registry::BlockStateId;
    use mod_api::Flow;
    use mod_api::{
        Hooks, JigsawPoolExpandedEvent, ModEntry, StructureStartCheckEvent,
        StructureTemplatePlacedEvent, StructureTemplatePlacingEvent, WorldgenHost,
    };
    use mod_platform::testing;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    /// The server's context, published as a server's resource load does.
    pub(in crate::game) fn publish() {
        let registries = BTreeMap::from([("block".to_owned(), vec!["minecraft:stone".to_owned()])]);
        let root = std::env::temp_dir().join("horizon-structure-rules-no-settings");
        let load = LoadContext::new(
            DataLoadOrigin::ServerDataLoad,
            Arc::new(LoadInputs::new(registries, root)),
            [],
        );
        horizon_world::native_worldgen_hooks::publish_context(Arc::new(load.worldgen_context([])));
    }

    fn check(structure: &str) -> bool {
        publish();
        start_allowed(&StartCheck {
            structure,
            set: "minecraft:villages",
            chunk: EngineChunk::new(3, -4),
            seed: 99,
        })
    }

    /// Refuses `minecraft:village_desert` and records what it was asked.
    struct Veto(Arc<Mutex<Vec<String>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Veto {
        fn structure_start_check(
            &self,
            _: &dyn WorldgenHost,
            event: &mut StructureStartCheckEvent<'_>,
        ) -> Flow {
            self.0.lock().unwrap().push(format!(
                "{} {} {:?} {}",
                event.structure, event.structure_set, event.chunk, event.seed
            ));
            if event.structure == "minecraft:village_desert" {
                return Flow::Cancel;
            }
            Flow::Continue
        }
    }

    #[test]
    fn a_mod_vetoes_a_structure_start_and_sees_where() {
        testing::with_mods(Vec::<ModEntry>::new().into(), || {
            assert!(check("minecraft:village_desert"));
        });
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mods = vec![ModEntry::new("veto", Box::new(Veto(asked.clone())))];
        testing::with_mods(mods.into(), || {
            assert!(!check("minecraft:village_desert"));
            assert!(check("minecraft:village_plains"));
        });
        assert_eq!(asked.lock().unwrap().len(), 2);
        assert!(
            asked.lock().unwrap()[0].starts_with("minecraft:village_desert minecraft:villages")
        );
        assert!(asked.lock().unwrap()[0].ends_with(" 99"));
    }

    /// Records template placements and cancels the one named `test:blocked`.
    struct Templates(Arc<Mutex<Vec<String>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Templates {
        fn structure_template_placing(
            &self,
            _: &dyn WorldgenHost,
            event: &mut StructureTemplatePlacingEvent<'_>,
        ) -> Flow {
            self.0.lock().unwrap().push(format!(
                "placing {} {:?} {:?}",
                event.template, event.origin, event.bounds.max
            ));
            if event.template == "test:blocked" {
                Flow::Cancel
            } else {
                Flow::Continue
            }
        }
        fn structure_template_placed(
            &self,
            _: &dyn WorldgenHost,
            event: &mut StructureTemplatePlacedEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("placed {} {:?}", event.template, event.rotation));
        }
        fn jigsaw_pool_expanded(
            &self,
            _: &dyn WorldgenHost,
            event: &mut JigsawPoolExpandedEvent<'_>,
        ) {
            let piece = &event.pieces[0];
            self.0.lock().unwrap().push(format!(
                "pool {} {} {} {} {}",
                event.structure, piece.kind, piece.template, piece.processors, piece.projection
            ));
        }
    }

    fn placement<'a>(template: &'a str) -> TemplatePlacement<'a> {
        TemplatePlacement {
            template,
            origin: [10, 64, 20],
            rotation: Rotation::Clockwise90,
            mirror: Mirror::None,
            bounds: BoundingBox::new([10, 64, 20], [14, 70, 25]),
        }
    }

    #[test]
    fn mods_see_template_placements_and_may_stop_one() {
        publish();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let mods = vec![ModEntry::new(
            "templates",
            Box::new(Templates(seen.clone())),
        )];
        testing::with_mods(mods.into(), || {
            assert!(template_may_place(&placement("test:ok")));
            template_placed(&placement("test:ok"));
            assert!(!template_may_place(&placement("test:blocked")));
        });
        assert_eq!(
            *seen.lock().unwrap(),
            [
                "placing test:ok [10, 64, 20] [14, 70, 25]",
                "placed test:ok Clockwise90",
                "placing test:blocked [10, 64, 20] [14, 70, 25]",
            ]
        );
    }

    #[test]
    fn mods_read_the_template_and_processors_of_a_pool_element() {
        publish();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let mods = vec![ModEntry::new(
            "templates",
            Box::new(Templates(seen.clone())),
        )];
        testing::with_mods(mods.into(), || {
            pool_expanded(
                "minecraft:village_plains",
                EngineChunk::new(0, 0),
                &[PoolPieceInfo {
                    kind: "single",
                    template: "minecraft:village/plains/houses/plains_small_house_1",
                    processors: "\"minecraft:mossify_10_percent\"".into(),
                    feature: "",
                    projection: "rigid",
                    position: [0, 64, 0],
                    rotation: Rotation::None,
                    bounds: BoundingBox::new([0, 64, 0], [5, 70, 5]),
                }],
            );
        });
        assert_eq!(
            *seen.lock().unwrap(),
            [
                r#"pool minecraft:village_plains single minecraft:village/plains/houses/plains_small_house_1 "minecraft:mossify_10_percent" rigid"#
            ]
        );
    }

    fn test_resources() -> &'static horizon_world::worldgen::structure::StructureResources {
        mod_platform::__private::part_tests::install_parts_fixture(&[]).unwrap();
        let facts = serde_json::json!({
            "states": [
                ["air", true, false, "", {"id":"minecraft:air","properties":{}}],
                ["stone", false, false, "", {"id":"minecraft:stone","properties":{}}],
                ["dirt", false, false, "", {"id":"minecraft:dirt","properties":{}}]
            ],
            "defaults":{"minecraft:air":0,"minecraft:stone":1,"minecraft:dirt":2}
        });
        let registry =
            horizon_world::registry::BlockRegistry::from_facts_json(facts.to_string().as_bytes())
                .unwrap();
        crate::game::api_values::resolve_block_definitions(&registry).unwrap();
        Box::leak(Box::new(
            horizon_world::worldgen::structure::StructureResources::new(
                Box::leak(Box::new(registry)),
                horizon_world::worldgen::structure::StateTransforms::default(),
                std::path::Path::new("/nonexistent"),
                BTreeMap::new(),
                &BTreeMap::new(),
            ),
        ))
    }

    /// A level with dirt below y 64 and stone at (0, 64, 0), recording writes.
    struct Ground(Vec<([i32; 3], BlockStateId)>);
    impl ModProcessorWorld for Ground {
        fn block_state(&mut self, pos: [i32; 3]) -> Result<BlockStateId, PlacementQueryError> {
            Ok(BlockStateId(if pos[1] < 64 { 2 } else { 0 }))
        }
        fn fluid_is_empty(&mut self, _: [i32; 3]) -> Result<bool, PlacementQueryError> {
            Ok(true)
        }
        fn height(
            &mut self,
            _: horizon_world::heightmap::HeightmapType,
            _: i32,
            _: i32,
        ) -> Result<i32, PlacementQueryError> {
            Ok(64)
        }
        fn set_chunk_block(
            &mut self,
            pos: [i32; 3],
            state: BlockStateId,
        ) -> Result<(), PlacementQueryError> {
            self.0.push((pos, state));
            Ok(())
        }
    }

    /// A block takes the state of the block below it; a block at x 5 is removed;
    /// the block below gets the block's own state written; entities are lifted one block.
    struct Soil;
    impl StructureProcessor for Soil {
        fn process_block(
            &self,
            level: &mut dyn ProcessorLevel,
            block: ProcessedBlock,
            settings: &ProcessSettings,
        ) -> Option<ProcessedBlock> {
            if block.pos[0] == 5 {
                return None;
            }
            let below = level.block([block.pos[0], block.pos[1] - 1, block.pos[2]])?;
            assert_eq!(settings.rotation, mod_api::StructureRotation::Clockwise90);
            level.set_chunk_block([block.pos[0], block.pos[1] - 1, block.pos[2]], block.state);
            Some(ProcessedBlock {
                state: below,
                ..block
            })
        }
        fn process_entity(
            &self,
            mut entity: ProcessedEntity,
            _: &ProcessSettings,
        ) -> Option<ProcessedEntity> {
            entity.pos[1] += 1.0;
            Some(entity)
        }
    }

    #[test]
    fn a_registered_processor_rewrites_blocks_writes_the_level_and_moves_entities() {
        let resources = test_resources();
        let adapter = ProcessorAdapter {
            id: "test:soil".into(),
            inner: Arc::new(Soil),
        };
        let config = adapter
            .prepare_config(&serde_json::json!({"processor_type": "test:soil"}))
            .unwrap();
        let mut settings = PlaceSettings::new(Rotation::Clockwise90);
        let site = ProcessorSite {
            origin: [0, 64, 0],
            reference: [0, 64, 0],
            relative: [0, 0, 0],
        };
        let stone = resources.registry.default_state("minecraft:stone").unwrap();
        let info = |x| BlockInfo {
            pos: [x, 64, 0],
            state: stone,
            nbt: None,
        };
        let mut world = Ground(Vec::new());
        let out = adapter
            .process_block(&mut world, resources, &config, site, info(1), &mut settings)
            .unwrap()
            .expect("kept");
        assert_eq!(
            out.state,
            resources.registry.default_state("minecraft:dirt").unwrap()
        );
        assert_eq!(world.0, [([1, 63, 0], stone)]);
        assert!(
            adapter
                .process_block(&mut world, resources, &config, site, info(5), &mut settings)
                .unwrap()
                .is_none()
        );
        let moved = adapter
            .process_entity(
                &config,
                EntityPlacement {
                    pos: [1.0, 64.0, 1.0],
                    block_pos: [1, 64, 1],
                    nbt: Compound::new(),
                },
                &settings,
            )
            .unwrap();
        assert_eq!(moved.pos, [1.0, 65.0, 1.0]);
    }

    /// A placement that starts only where `x + z` is a multiple of the config's `step`.
    struct Diagonal;
    impl StructurePlacementType for Diagonal {
        fn is_placement_chunk(
            &self,
            context: &mut dyn StructurePlacementContext,
            chunk: ChunkPos,
        ) -> bool {
            let Tag::Compound(config) = &*context.config() else {
                return false;
            };
            let step = match config.get(&"step".into()) {
                Some(Tag::Byte(step)) => i32::from(*step),
                Some(Tag::Int(step)) => *step,
                Some(Tag::Long(step)) => *step as i32,
                _ => return false,
            };
            (chunk.x + chunk.z + context.salt()) % step == 0 && context.seed() == 5
        }
    }

    #[test]
    fn a_registered_placement_type_answers_for_its_chunks() {
        let adapter = PlacementAdapter {
            id: "test:diagonal".into(),
            inner: Arc::new(Diagonal),
        };
        let config = adapter
            .prepare_config(&serde_json::json!({"type": "test:diagonal", "step": 4}))
            .unwrap();
        let at = |x, z| {
            adapter.is_placement_chunk(
                5,
                0,
                &config,
                EngineChunk::new(x, z),
                EngineChunk::new(0, 0),
            )
        };
        assert!(at(3, 1));
        assert!(!at(3, 2));
        assert!(!adapter.is_placement_chunk(
            6,
            0,
            &config,
            EngineChunk::new(3, 1),
            EngineChunk::new(0, 0)
        ));
    }
}
