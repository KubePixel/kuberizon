//! Extra geometry in chunk section meshes, as a client mod registers it in `add_section_geometry`
//! (NeoForge's `AddSectionGeometryEvent` and its `AdditionalSectionGeometryRenderer`).
//!
//! A mod's renderer is held by the game and asked on the meshing workers each time a section
//! meshes, like a block tint source: it gets no `Host` and keeps no mutable state, since two
//! workers can mesh neighbouring sections at once. The quads it adds are part of the section's
//! mesh, so they are rebuilt with it, never added twice, and gone when the section unloads.
use super::BlockAndTintGetter;
use std::sync::Arc;

/// A mod's extra section geometry: NeoForge's `AdditionalSectionGeometryRenderer`.
pub trait SectionGeometry: Send + Sync + 'static {
    /// `render(context)`: adds the quads of the section whose lowest corner is block `origin` (a
    /// multiple of 16 on each axis) through `context`. Asked on a meshing worker every time that
    /// section meshes, also when it holds only air; a renderer with nothing for the section adds
    /// nothing. What it adds is taken whole or refused whole, logged once: see
    /// [`SectionGeometryContext::add`]. A renderer that panics is asked no more.
    fn add(&self, origin: [i32; 3], context: &mut dyn SectionGeometryContext);
}

/// One section a [`SectionGeometry`] adds quads to. The section's quads, its own blocks' and
/// every renderer's together, share one budget: 262144 quads and 32 MiB of mesh data. All
/// sections meshing at once share another, 128 MiB of added quads not yet in their meshes. A
/// quad is checked against them before it is kept.
pub trait SectionGeometryContext {
    /// Reads the section's chunk and its eight neighbours.
    fn level(&self) -> &dyn BlockAndTintGetter;
    /// Adds `quad`, drawn with the block atlas sprite `sprite` (`minecraft:block/stone`, a mod's
    /// `mymod:block/glow`). False when this renderer's quads for the section are refused, and
    /// then none of them are drawn and every later `add` is false too: a quad past a budget, a
    /// corner or UV out of range or not a number, or a sprite the atlas lacks refuses them all.
    fn add(&mut self, sprite: &str, quad: SectionQuad) -> bool;
    /// How many more quads the section takes before its budget refuses one.
    fn remaining(&self) -> u32;
    /// Draws `state`'s baked model at block `pos` of this section, over the block the level holds
    /// there (vanilla's `BlockRenderDispatcher.renderBatched` of another state during
    /// `SectionCompiler.compile`): the model variant for `pos`, its random offset, the light, ambient
    /// occlusion, shade and tint the mesher gives a block there, and a face with a cull side hidden
    /// when that side's neighbour shows a full face toward it. Its quads count against the section's
    /// budget and are refused with this renderer's other quads. False, with nothing drawn, for a
    /// `pos` outside the section, a state the game does not know, a refused batch, or a context
    /// that does not draw models (a [`BlockModelEmitter`]'s).
    fn add_block_model(&mut self, state: &crate::BlockState, pos: [i32; 3]) -> bool {
        let _ = (state, pos);
        false
    }
    /// [`add_block_model`](Self::add_block_model) with the model scaled by `scale` about the block's
    /// centre, as a pose stack scaled around `renderBatched` draws it: 1.0001 keeps a model drawn over
    /// the level's own block from fighting its faces for depth. Also false, with nothing drawn, for a
    /// `scale` that is not above 0 and at most 2.
    fn add_block_model_scaled(
        &mut self,
        state: &crate::BlockState,
        pos: [i32; 3],
        scale: f32,
    ) -> bool {
        let _ = (state, pos, scale);
        false
    }
}

/// One quad a [`SectionGeometry`] adds. Its corners go counter-clockwise seen from the side it
/// faces; a solid quad is culled from behind, as a block's faces are, so a quad seen from both
/// sides is two quads.
#[derive(Clone, Copy, Debug, PartialEq, horizon_mod_api_macros::Wire)]
// exhaustive: mods build quads with struct literals
pub struct SectionQuad {
    /// The corners, in blocks from the section's lowest corner, each 0 to 16: a quad stays inside
    /// its section.
    pub positions: [[f32; 3]; 4],
    /// Each corner's texture coordinate within the sprite, 0 to 1.
    pub uvs: [[f32; 2]; 4],
    /// ARGB the sprite's texels are multiplied by; `0xFFFFFFFF` leaves them as they are.
    pub color: u32,
    /// Sky and block light, 0 to 15 each (`BlockAndTintGetter::brightness` reads the world's).
    pub light: [u8; 2],
    /// Drawn in the translucent pass (sorted, blended) rather than the solid one (alpha cutout).
    pub translucent: bool,
}

/// The renderer registry `add_section_geometry` hands out.
pub trait SectionGeometryRenderers {
    /// `addRenderer(renderer)`: `renderer` adds its quads to every section the client meshes, in
    /// registration order after the section's own blocks.
    fn register(&mut self, renderer: Arc<dyn SectionGeometry>);
}

/// The game's [`SectionGeometryRenderers`]: the renderers in registration order.
#[derive(Default)]
// exhaustive: its field is private; the game builds it
// no wire: process-local renderer storage; renderers run on the meshing workers, not serialized.
pub struct SectionGeometryRegistry {
    renderers: Vec<Arc<dyn SectionGeometry>>,
}

impl SectionGeometryRenderers for SectionGeometryRegistry {
    fn register(&mut self, renderer: Arc<dyn SectionGeometry>) {
        self.renderers.push(renderer);
    }
}

impl SectionGeometryRegistry {
    /// The renderers, in registration order.
    pub fn into_renderers(self) -> Vec<Arc<dyn SectionGeometry>> {
        self.renderers
    }
}

/// A native mod's quads for the blocks it is registered for, made while the chunk meshes: Fabric's
/// `FabricBlockStateModelPart.emitQuads` and `FabricBlockStateModel.emitQuads` with a
/// `QuadEmitter`. Held by the game and asked on the meshing workers, so it keeps no mutable state
/// and gets no `Host`.
pub trait BlockModelEmitter: Send + Sync + 'static {
    /// Adds the quads of `state`, the block at `pos`, through `quads`, whose `level()` reads the
    /// block's chunk and its eight neighbours. A quad's corners here are in blocks from the
    /// block's own lowest corner (0 to 1 spans the block) and must stay inside its section; its
    /// sprite, UVs, colour and light are as [`SectionGeometryContext::add`] takes them. Answers
    /// whether the block's baked model quads are drawn too: false replaces them. Asked each time
    /// the block's section meshes, unless opaque neighbours hide the block on all six sides.
    /// Quads it adds are taken whole or refused whole, logged once; refused, or after it
    /// panics (then it is asked no more), the block draws its baked quads only.
    fn emit(
        &self,
        level_and_quads: &mut dyn SectionGeometryContext,
        pos: [i32; 3],
        state: &crate::BlockState,
    ) -> bool;
}

/// The registry `register_block_model_emitters` hands out.
pub trait BlockModelEmitters {
    /// Asks `emitter` for the quads of the blocks `blocks` (ids) while they mesh. A later
    /// registration for a block replaces the earlier one.
    fn register(&mut self, blocks: Vec<String>, emitter: Arc<dyn BlockModelEmitter>);
}

/// The game's [`BlockModelEmitters`]: the registrations in order.
#[derive(Default)]
// exhaustive: its field is private; the game builds it
// no wire: process-local callback storage.
pub struct BlockModelEmitterRegistry {
    registrations: Vec<(Vec<String>, Arc<dyn BlockModelEmitter>)>,
}

impl BlockModelEmitters for BlockModelEmitterRegistry {
    fn register(&mut self, blocks: Vec<String>, emitter: Arc<dyn BlockModelEmitter>) {
        self.registrations.push((blocks, emitter));
    }
}

impl BlockModelEmitterRegistry {
    /// Each block's emitter, the last registration for a block winning.
    pub fn into_emitters(self) -> std::collections::BTreeMap<String, Arc<dyn BlockModelEmitter>> {
        let mut by_block = std::collections::BTreeMap::new();
        for (blocks, emitter) in self.registrations {
            for block in blocks {
                by_block.insert(block, emitter.clone());
            }
        }
        by_block
    }
}
