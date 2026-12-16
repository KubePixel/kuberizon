//! Structure rules a mod registers in code: the processor types a processor list
//! names, the placement types a structure set names, the structure sets a mod
//! switches off, and the structure hooks that fire while starts are chosen and
//! templates place. Handed over once at startup by
//! [`Registrar::register_structure_processor`](crate::Registrar::register_structure_processor),
//! [`Registrar::register_structure_placement_type`](crate::Registrar::register_structure_placement_type)
//! and [`Registrar::disable_structure_set`](crate::Registrar::disable_structure_set).
//!
//! As for [`StructureType`](crate::StructureType), there is no `Host`: processors
//! run while a template places, placement types while a set picks its start
//! chunks, both on the worldgen worker threads, so a type is `Send + Sync`, keeps
//! no mutable state and is deterministic for the seed.
use crate::{
    BlockKey, BlockMetadata, BlockState, ChunkPos, HeightmapType, StructureMirror,
    StructureRandom, StructureRotation,
};
use horizon_core::{
    bounding_box::BoundingBox,
    nbt::{Compound, Tag},
};
use std::sync::Arc;

/// A block as a template places it: `StructureTemplate.StructureBlockInfo`,
/// already moved and turned to its place in the world.
// exhaustive: mods build it as process_block's answer
#[derive(Clone, Debug, PartialEq, horizon_mod_api_macros::Wire)]
pub struct ProcessedBlock {
    /// Where the block goes, in world blocks.
    pub pos: [i32; 3],
    /// The state to place, before the placement's own mirror and rotation of states.
    pub state: BlockState,
    /// The block entity's saved data, without its position.
    pub nbt: Option<Compound>,
}

/// An entity a template saved, as `StructureProcessor.processEntity` sees it:
/// moved and turned with the template; its NBT is still the saved one.
// exhaustive: mods build it as process_entity's answer
#[derive(Clone, Debug, PartialEq, horizon_mod_api_macros::Wire)]
pub struct ProcessedEntity {
    /// Where the entity stands.
    pub pos: [f64; 3],
    /// The block it hangs on or stands in.
    pub block_pos: [i32; 3],
    /// Its saved NBT: `id` and fields.
    pub nbt: Compound,
}

/// The placement a processor runs in: vanilla's `StructurePlaceSettings` and the
/// positions `processBlock` gets beside the block.
#[derive(Clone, Debug, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct ProcessSettings {
    /// The template's mirror.
    pub mirror: StructureMirror,
    /// The template's rotation.
    pub rotation: StructureRotation,
    /// The pivot the template turns about.
    pub pivot: [i32; 3],
    /// The box writes are clipped to, when the placement has one (a chunk's).
    pub bounding_box: Option<BoundingBox>,
    /// The piece's position (`placeInWorld`'s `pos`; `processBlock`'s `offset`).
    pub origin: [i32; 3],
    /// The structure's pivot (`processBlock`'s `pos`).
    pub reference: [i32; 3],
    /// The block's position in the untransformed template.
    pub relative: [i32; 3],
    /// The processor definition's NBT config: the processor-list entry that named
    /// the type, converted once at load.
    pub config: Arc<Tag>,
}

/// The level a processor reads while a template places: the generating region,
/// vanilla's `LevelReader` and `ChunkAccess` as far as processors use them.
pub trait ProcessorLevel {
    /// Immutable block metadata for this worker's resource snapshot.
    fn metadata(&self) -> &dyn BlockMetadata;
    /// The block's default state.
    fn state(&self, block: BlockKey) -> BlockState;
    /// A block state with partial properties; missing properties keep defaults.
    fn state_with(&self, block: BlockKey, properties: &[(&str, &str)]) -> BlockState;
    /// `BlockState.isAir`.
    fn is_air(&self, state: BlockState) -> bool;
    /// `BlockGetter.getBlockState`, or `None` outside the region.
    fn block(&mut self, pos: [i32; 3]) -> Option<BlockState>;
    /// `FluidState.isEmpty` at `pos` (false when it cannot be read).
    fn fluid_is_empty(&mut self, pos: [i32; 3]) -> bool;
    /// `WorldGenLevel.getHeight` of the heightmap kind at (x, z).
    fn height(&mut self, kind: HeightmapType, x: i32, z: i32) -> Option<i32>;
    /// `ChunkAccess.setBlockState(pos, state, false)`: write past the template, as a
    /// pillar processor does. Answers whether it was written.
    fn set_chunk_block(&mut self, pos: [i32; 3], state: BlockState) -> bool;
    /// `StructurePlaceSettings.getRandom(pos)`: the placement's shared random, else one
    /// seeded from `pos`.
    fn random(&mut self, pos: [i32; 3]) -> &mut dyn StructureRandom;
}

/// A mod's structure processor: vanilla's `StructureProcessor`, whose type a
/// processor list names as `"processor_type": "modid:thing"`. Implemented once,
/// kept by the game; deterministic and stateless.
pub trait StructureProcessor: Send + Sync + 'static {
    /// `StructureProcessor.processBlock`: the block that takes `block`'s place, or
    /// `None` to remove it. Called once per template block, in template order, after
    /// the processors listed before this one.
    fn process_block(
        &self,
        level: &mut dyn ProcessorLevel,
        block: ProcessedBlock,
        settings: &ProcessSettings,
    ) -> Option<ProcessedBlock>;
    /// `StructureProcessor.processEntity`: the entity that takes `entity`'s place, or
    /// `None` to drop it. Optional: most processors leave entities alone.
    fn process_entity(
        &self,
        entity: ProcessedEntity,
        settings: &ProcessSettings,
    ) -> Option<ProcessedEntity> {
        let _ = settings;
        Some(entity)
    }
}

/// What a placement type reads while a set asks it for a start chunk.
pub trait StructurePlacementContext {
    /// The generator's world seed.
    fn seed(&self) -> i64;
    /// The set's `salt`.
    fn salt(&self) -> i32;
    /// The generator's origin chunk (`ChunkGenerator.getOrigin`).
    fn origin(&self) -> ChunkPos;
    /// The set's `placement` object as NBT, converted once at load.
    fn config(&self) -> Arc<Tag>;
}

/// A mod's structure placement type: a `StructurePlacement` subclass, whose type a
/// structure set names as `"placement": {"type": "modid:thing"}`. Implemented once,
/// kept by the game; deterministic and stateless.
pub trait StructurePlacementType: Send + Sync + 'static {
    /// `StructurePlacement.isPlacementChunk`: whether the set may start a structure in
    /// `chunk`. The set's `frequency` and exclusion zone still apply after a `true`
    /// answer, as after vanilla's.
    fn is_placement_chunk(&self, context: &mut dyn StructurePlacementContext, chunk: ChunkPos) -> bool;
    /// `RandomSpreadStructurePlacement.spacing()`, for a type that extends the random
    /// spread: `/locate`, explorer maps and `findNearestMapStructure` then search the set
    /// in squares of this many chunks, as vanilla searches a random spread. `None` (the
    /// default): no search finds the set, as vanilla's search skips placement types that
    /// are neither a random spread nor concentric rings. Asked on the server's worldgen
    /// workers while a search runs.
    fn spacing(&self, context: &mut dyn StructurePlacementContext) -> Option<i32> {
        let _ = context;
        None
    }
    /// `RandomSpreadStructurePlacement.getPotentialStructureChunk`: the one chunk of the
    /// `spacing` square holding `chunk` where the set may start, before
    /// [`is_placement_chunk`](Self::is_placement_chunk) is asked. `None` (the default):
    /// the game takes the first chunk of that square, x then z, whose
    /// `is_placement_chunk` answers true. Only asked when [`spacing`](Self::spacing)
    /// answers.
    fn potential_chunk(
        &self,
        context: &mut dyn StructurePlacementContext,
        chunk: ChunkPos,
    ) -> Option<ChunkPos> {
        let _ = (context, chunk);
        None
    }
}

/// One piece of a jigsaw start, as `jigsaw_pool_expanded` shows it.
#[derive(Clone, Debug, PartialEq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct JigsawPieceInfo {
    /// `single`, `list`, `feature` or `empty`.
    pub kind: String,
    /// A single element's template id (`SinglePoolElement.template`); empty otherwise.
    pub template: String,
    /// A single element's `processors` as written, as JSON: a processor-list id (a JSON
    /// string) or an inline list.
    pub processors: String,
    /// A feature element's placed feature, by id (`FeaturePoolElement.feature`); empty
    /// otherwise. A mod's own feature runs through it once a placed feature names it.
    pub feature: String,
    /// `rigid` or `terrain_matching`.
    pub projection: String,
    /// The piece's position.
    pub position: [i32; 3],
    /// The piece's rotation.
    pub rotation: StructureRotation,
    /// The piece's box.
    pub bounds: BoundingBox,
}

/// A registered processor type, for the game's startup adapter.
pub(crate) struct ProcessorTypeInfo {
    pub(crate) id: Box<str>,
    pub(crate) ty: Arc<dyn StructureProcessor>,
}

/// A registered placement type, for the game's startup adapter.
pub(crate) struct PlacementTypeInfo {
    pub(crate) id: Box<str>,
    pub(crate) ty: Arc<dyn StructurePlacementType>,
}

/// Registered processor types, for the hidden game integration boundary.
// hidden: the game's startup adapter reads the registered types; mods declare them through the registrar.
#[doc(hidden)]
pub fn structure_processor_declarations() -> Vec<(String, Arc<dyn StructureProcessor>)> {
    crate::parts::installed_structure_processor_list()
        .iter()
        .map(|info| (info.id.to_string(), info.ty.clone()))
        .collect()
}

/// Registered placement types, for the hidden game integration boundary.
// hidden: the game's startup adapter reads the registered types; mods declare them through the registrar.
#[doc(hidden)]
pub fn structure_placement_declarations() -> Vec<(String, Arc<dyn StructurePlacementType>)> {
    crate::parts::installed_structure_placement_list()
        .iter()
        .map(|info| (info.id.to_string(), info.ty.clone()))
        .collect()
}

/// The structure sets the mods switched off, for the hidden game integration boundary.
// hidden: the game's startup adapter reads the disabled sets; mods declare them through the registrar.
#[doc(hidden)]
pub fn disabled_structure_sets() -> Vec<String> {
    crate::parts::installed_disabled_structure_sets().to_vec()
}

/// A set is about to start `structure` in `chunk`: `cancel` refuses it, as a start
/// that could not be built there.
#[inline(never)]
pub fn native_structure_start_check(
    context: &crate::OwningWorldgen<'_>,
    structure: &str,
    structure_set: &str,
    chunk: ChunkPos,
    seed: i64,
    cancel: &mut bool,
) {
    crate::dispatch_structure_start_check(context, structure, structure_set, chunk, seed, cancel);
}

/// `StructureTemplate.placeInWorld` is about to place `template` at `origin`: `cancel`
/// stops it.
#[inline(never)]
pub fn native_structure_template_placing(
    context: &crate::OwningWorldgen<'_>,
    template: &str,
    origin: [i32; 3],
    rotation: StructureRotation,
    mirror: StructureMirror,
    bounds: BoundingBox,
    cancel: &mut bool,
) {
    crate::dispatch_structure_template_placing(
        context, template, origin, rotation, mirror, bounds, cancel,
    );
}

/// `StructureTemplate.placeInWorld` placed `template` at `origin`.
#[inline(never)]
pub fn native_structure_template_placed(
    context: &crate::OwningWorldgen<'_>,
    template: &str,
    origin: [i32; 3],
    rotation: StructureRotation,
    mirror: StructureMirror,
    bounds: BoundingBox,
) {
    crate::dispatch_structure_template_placed(context, template, origin, rotation, mirror, bounds);
}

/// A jigsaw start of `structure` in `chunk` has laid out `pieces`.
#[inline(never)]
pub fn native_jigsaw_pool_expanded(
    context: &crate::OwningWorldgen<'_>,
    structure: &str,
    chunk: ChunkPos,
    pieces: &[JigsawPieceInfo],
) {
    crate::dispatch_jigsaw_pool_expanded(context, structure, chunk, pieces);
}

impl ProcessSettings {
    /// Build the settings a processor runs under.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        mirror: StructureMirror,
        rotation: StructureRotation,
        pivot: [i32; 3],
        bounding_box: Option<BoundingBox>,
        origin: [i32; 3],
        reference: [i32; 3],
        relative: [i32; 3],
        config: Arc<Tag>,
    ) -> Self {
        Self {
            mirror,
            rotation,
            pivot,
            bounding_box,
            origin,
            reference,
            relative,
            config,
        }
    }
}

impl JigsawPieceInfo {
    /// Build one piece's description.
    pub fn new(
        kind: String,
        template: String,
        processors: String,
        feature: String,
        projection: String,
        position: [i32; 3],
        rotation: StructureRotation,
        bounds: BoundingBox,
    ) -> Self {
        Self {
            kind,
            template,
            processors,
            feature,
            projection,
            position,
            rotation,
            bounds,
        }
    }
}
