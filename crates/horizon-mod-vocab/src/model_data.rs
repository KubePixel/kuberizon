//! Per-position model data: the typed property bag a block entity hands the renderer
//! (NeoForge's `ModelData` and `ModelProperty`), see `docs/design/mod-api/model-data.md`.
//!
//! A mod registers its properties once at load in a [`ModelPropertyRegistry`] and builds a
//! [`ModelData`] through it, which checks every value against its property's declared type and the
//! size limits. There are no arbitrary objects: porters map NeoForge's typed properties onto the
//! seven [`ModelPropertyType`]s. A built value is canonical (entries sorted by property, `-0.0`
//! stored as `0.0`), so two equal bags compare and hash equal.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// Most properties one position's data holds.
pub const MAX_MODEL_DATA_PROPERTIES: usize = 16;
/// Most bytes one position's data encodes to (see [`ModelData::encoded_len`]).
pub const MAX_MODEL_DATA_BYTES: usize = 256;
/// Longest [`ModelValue::Str`], in bytes.
pub const MAX_MODEL_DATA_STRING: usize = 64;

/// The declared type of a property.
#[derive(Clone, Debug, PartialEq, Eq)]
// exhaustive: the seven types of the design, matched without a wildcard
#[derive(horizon_mod_api_macros::Wire)]
pub enum ModelPropertyType {
    /// A boolean.
    Bool,
    /// Any `i32`.
    Int,
    /// A finite `f32`.
    Float,
    /// An ordinal below the given count (at least 1).
    Enum(u32),
    /// Any `u32`, such as a bitmask of connected sides.
    Bits,
    /// Text of at most [`MAX_MODEL_DATA_STRING`] bytes.
    Str,
    /// A registry id (a facade block), resolved to a state id by [`ModelPropertyRegistry::resolve_refs`].
    Ref(String),
}

/// A property a mod declares: its id (`mymod:connections`) and type.
#[derive(Clone, Debug, PartialEq, Eq)]
// exhaustive: a mod builds it with a literal
#[derive(horizon_mod_api_macros::Wire)]
pub struct ModelProperty {
    /// `<namespace>:<path>`.
    pub id: String,
    /// The type every value of it must have.
    pub ty: ModelPropertyType,
    /// Whether a change also remeshes the neighbouring sections when the position is on a section
    /// border (the model of a neighbour may read it).
    pub neighbour_visible: bool,
}

/// The handle a registered property is addressed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
// no wire: handed out by the registry, meaningless outside it.
pub struct ModelPropertyId(pub u32);

/// A value of a property.
#[derive(Clone, Debug, PartialEq)]
// exhaustive: one variant per property type
#[derive(horizon_mod_api_macros::Wire)]
pub enum ModelValue {
    /// For [`ModelPropertyType::Bool`].
    Bool(bool),
    /// For [`ModelPropertyType::Int`].
    Int(i32),
    /// For [`ModelPropertyType::Float`].
    Float(f32),
    /// For [`ModelPropertyType::Enum`].
    Enum(u32),
    /// For [`ModelPropertyType::Bits`].
    Bits(u32),
    /// For [`ModelPropertyType::Str`].
    Str(String),
    /// For [`ModelPropertyType::Ref`]: the registry id the property was declared with.
    Ref(String),
}

/// One property, by its registered id, and its value: what a mod hands the game for a position.
#[derive(Clone, Debug, PartialEq)]
// exhaustive: a mod builds it with a literal
#[derive(horizon_mod_api_macros::Wire)]
pub struct ModelEntry {
    /// The property's id (`mymod:connections`).
    pub property: String,
    /// Its value, of the property's type.
    pub value: ModelValue,
}

/// When a [`DataPart`] is drawn, tested against the model data at the block.
#[derive(Clone, Debug, PartialEq)]
// exhaustive: the mesher evaluates each form without a wildcard
#[derive(horizon_mod_api_macros::Wire)]
pub enum DataCondition {
    /// Always (a core every position has). Needs data at the position, like the others.
    Always,
    /// The `Bits` property `property` has bit `bit` (0 to 31) set; false where it is not set.
    BitSet {
        /// The property's id.
        property: String,
        /// Which bit.
        bit: u32,
    },
    /// The property is set and equals `value`.
    Equals {
        /// The property's id.
        property: String,
        /// The value, of the property's type.
        value: ModelValue,
    },
}

/// One part of a data-driven model: a standalone model drawn when `when` holds.
#[derive(Clone, Debug, PartialEq)]
// exhaustive: a mod builds it with a literal
#[derive(horizon_mod_api_macros::Wire)]
pub struct DataPart {
    /// A standalone model id (registered with `standalone_models`).
    pub model: String,
    /// When it is drawn.
    pub when: DataCondition,
}

/// A block whose model is picked from its position's model data (`register_data_models`).
#[derive(Clone, Debug, PartialEq)]
// exhaustive: a mod builds it with a literal
#[derive(horizon_mod_api_macros::Wire)]
pub struct DataModel {
    /// The block's id (`mymod:pipe`).
    pub block: String,
    /// The parts, in drawing order: the position draws those whose condition holds.
    pub parts: Vec<DataPart>,
}

/// A native mod's own pick of models from the model data, pure in its inputs: the same block and
/// data always answer the same models. Held by the game and asked on the meshing workers, so it
/// keeps no mutable state and gets no `Host`; the mesher remembers each answer per block and data.
pub trait ModelSelector: Send + Sync + 'static {
    /// The standalone model ids to draw for `block` (`mymod:pipe`) whose model data is `data`.
    /// An id that is not a registered standalone model draws nothing.
    fn select(&self, block: &str, data: &[ModelEntry]) -> Vec<String>;
}

/// The registry `register_model_selectors` hands out.
pub trait ModelSelectors {
    /// Uses `selector` for the blocks `blocks` (ids) at positions that have model data. A later
    /// registration for a block replaces the earlier one.
    fn register(&mut self, blocks: Vec<String>, selector: std::sync::Arc<dyn ModelSelector>);
}

// no wire: process-local callback storage.
/// The game's [`ModelSelectors`]: the registrations in order.
#[derive(Default)]
// exhaustive: its field is private; the game builds it
pub struct ModelSelectorRegistry {
    registrations: Vec<(Vec<String>, std::sync::Arc<dyn ModelSelector>)>,
}

impl ModelSelectors for ModelSelectorRegistry {
    fn register(&mut self, blocks: Vec<String>, selector: std::sync::Arc<dyn ModelSelector>) {
        self.registrations.push((blocks, selector));
    }
}

impl ModelSelectorRegistry {
    /// Each block's selector, the last registration for a block winning.
    pub fn into_selectors(
        self,
    ) -> std::collections::BTreeMap<String, std::sync::Arc<dyn ModelSelector>> {
        let mut by_block = std::collections::BTreeMap::new();
        for (blocks, selector) in self.registrations {
            for block in blocks {
                by_block.insert(block, selector.clone());
            }
        }
        by_block
    }
}

/// A block that hides faces of its neighbours, by block (`register_face_hiding`): the pure-by-state
/// form of `hidesNeighborFace` and `supportsExternalFaceHiding`, evaluated by the mesher from a
/// table, so wasm mods have it too.
#[derive(Clone, Debug, PartialEq)]
// exhaustive: a mod builds it with a literal
#[derive(horizon_mod_api_macros::Wire)]
pub struct FaceHidingRule {
    /// The block's id (`mymod:glass`).
    pub block: String,
    /// The ids of the blocks whose face toward this block it hides (`mymod:glass` itself, for
    /// connected glass). Empty: it hides none.
    pub hides: Vec<String>,
    /// Which of this block's sides hide: bit `n` is `Direction` number `n` (down 0, up 1, north 2,
    /// south 3, west 4, east 5), the side of this block that touches the neighbour. 0x3F: all.
    pub sides: u8,
    /// `supportsExternalFaceHiding`: false, and no neighbour hides this block's own faces.
    pub accepts_external: bool,
}

/// A native mod's own `hidesNeighborFace`, asked on the meshing workers while a section meshes
/// (see `docs/design/mod-api/model-data.md`). It keeps no mutable state and gets no `Host`; a
/// panic disables it, and the blocks it serves hide nothing.
pub trait FaceHider: Send + Sync + 'static {
    /// `hidesNeighborFace(level, pos, state, neighborState, dir)`: whether `state`, the block at
    /// `pos`, hides the face that `neighbor_state` (the block at `pos` moved by `direction`) draws
    /// toward it. Asked only when `neighbor_state` accepts external hiding.
    fn hides_neighbor_face(
        &self,
        level: &dyn crate::BlockAndTintGetter,
        pos: [i32; 3],
        state: &crate::BlockState,
        neighbor_state: &crate::BlockState,
        direction: crate::Direction,
    ) -> bool;
    /// `supportsExternalFaceHiding(state)`: whether other blocks may hide the faces of `state`.
    /// Asked once per state of the registered blocks when the mesh tables build.
    fn supports_external_face_hiding(&self, state: &crate::BlockState) -> bool {
        let _ = state;
        true
    }
    /// True when [`Self::hides_neighbor_face`] depends only on the two states and the direction
    /// (not on `level` or `pos`): the mesher then asks once per distinct triple and section.
    fn pure_by_state(&self) -> bool {
        false
    }
    /// Whether `state`, the registered block at `pos`, is drawn in the solid layer there, as
    /// `ItemBlockRenderTypes.getChunkRenderType` answering `ChunkSectionLayer.SOLID` for one
    /// position: leaves with leaves all around, whose see-through texels need not be tested. They
    /// are drawn opaque, in the texture's own colour. Asked once for each such block a section draws, whatever
    /// [`Self::pure_by_state`] says.
    fn draws_solid(
        &self,
        level: &dyn crate::BlockAndTintGetter,
        pos: [i32; 3],
        state: &crate::BlockState,
    ) -> bool {
        let _ = (level, pos, state);
        false
    }
}

/// The registry `register_face_hiders` hands out.
pub trait FaceHiders {
    /// Uses `hider` for the blocks `blocks`: ids, or block tags with a `#`
    /// (`#horizon:class/leaves`), whose members are the world's, other mods' blocks included. A
    /// later registration for an id or a tag replaces the earlier one; a block's own id wins over
    /// a tag that holds it, and of two such tags the first by name.
    fn register(&mut self, blocks: Vec<String>, hider: std::sync::Arc<dyn FaceHider>);
}

// no wire: process-local callback storage.
/// The game's [`FaceHiders`]: the registrations in order.
#[derive(Default)]
// exhaustive: its field is private; the game builds it
pub struct FaceHiderRegistry {
    registrations: Vec<(Vec<String>, std::sync::Arc<dyn FaceHider>)>,
}

impl FaceHiders for FaceHiderRegistry {
    fn register(&mut self, blocks: Vec<String>, hider: std::sync::Arc<dyn FaceHider>) {
        self.registrations.push((blocks, hider));
    }
}

impl FaceHiderRegistry {
    /// Each block's hider, the last registration for a block winning.
    pub fn into_hiders(self) -> std::collections::BTreeMap<String, std::sync::Arc<dyn FaceHider>> {
        let mut by_block = std::collections::BTreeMap::new();
        for (blocks, hider) in self.registrations {
            for block in blocks {
                by_block.insert(block, hider.clone());
            }
        }
        by_block
    }
}

/// Why a [`ModelData`] or a property was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
// no wire: a native-side refusal.
pub enum ModelDataError {
    /// The property id is already registered.
    DuplicateProperty(String),
    /// The property id is not `<namespace>:<path>`, or an `Enum` has no values.
    BadProperty(String),
    /// An entry names a property that was never registered.
    UnknownProperty(String),
    /// Two entries name the same property.
    DuplicateEntry(String),
    /// A value does not match its property's type or range.
    WrongValue(String),
    /// More than [`MAX_MODEL_DATA_PROPERTIES`] entries.
    TooManyProperties(usize),
    /// More than [`MAX_MODEL_DATA_BYTES`] encoded bytes.
    TooLarge(usize),
}

/// The properties a mod registered, in registration order.
#[derive(Clone, Debug, Default)]
// no wire: held by the game, built from a mod's registrations.
pub struct ModelPropertyRegistry {
    properties: Vec<ModelProperty>,
    /// `Ref` types resolved to a state id by `resolve_refs`, indexed like `properties`.
    refs: Vec<Option<u32>>,
    by_id: HashMap<String, ModelPropertyId>,
}

impl ModelPropertyRegistry {
    /// Registers `property`. A `Ref` stays unresolved until [`Self::resolve_refs`].
    pub fn register(&mut self, property: ModelProperty) -> Result<ModelPropertyId, ModelDataError> {
        let well_formed = matches!(property.id.split_once(':'),
            Some((ns, path)) if !ns.is_empty() && !path.is_empty());
        if !well_formed || property.ty == ModelPropertyType::Enum(0) {
            return Err(ModelDataError::BadProperty(property.id));
        }
        if self.by_id.contains_key(&property.id) {
            return Err(ModelDataError::DuplicateProperty(property.id));
        }
        let id = ModelPropertyId(self.properties.len() as u32);
        self.by_id.insert(property.id.clone(), id);
        self.properties.push(property);
        self.refs.push(None);
        Ok(id)
    }

    /// Resolves every `Ref` property to a state id with `resolve` (the game does it once its block
    /// registry exists, not at registration); returns the identifiers it does not know.
    pub fn resolve_refs(&mut self, resolve: impl Fn(&str) -> Option<u32>) -> Vec<String> {
        let mut unknown = Vec::new();
        for (property, state) in self.properties.iter().zip(&mut self.refs) {
            if let ModelPropertyType::Ref(name) = &property.ty {
                *state = resolve(name);
                if state.is_none() {
                    unknown.push(name.clone());
                }
            }
        }
        unknown
    }

    /// The handle of the property registered as `id`.
    pub fn id_of(&self, id: &str) -> Option<ModelPropertyId> {
        self.by_id.get(id).copied()
    }

    /// The property behind a handle.
    pub fn property(&self, id: ModelPropertyId) -> Option<&ModelProperty> {
        self.properties.get(id.0 as usize)
    }

    /// How many properties are registered; the game skips model data when this is zero.
    pub fn len(&self) -> usize {
        self.properties.len()
    }

    /// Whether no property is registered.
    pub fn is_empty(&self) -> bool {
        self.properties.is_empty()
    }

    /// The state id a `Ref` property resolved to in `resolve_refs`.
    pub fn resolved_ref(&self, id: ModelPropertyId) -> Option<u32> {
        self.refs.get(id.0 as usize).copied().flatten()
    }

    /// Checks `entries` against the registered types and the limits and returns the canonical
    /// bag: sorted by property, `-0.0` as `0.0`. An empty list is the empty bag.
    pub fn build(&self, entries: Vec<ModelEntry>) -> Result<ModelData, ModelDataError> {
        if entries.len() > MAX_MODEL_DATA_PROPERTIES {
            return Err(ModelDataError::TooManyProperties(entries.len()));
        }
        let mut out = Vec::with_capacity(entries.len());
        for ModelEntry {
            property: name,
            mut value,
        } in entries
        {
            let id = self
                .id_of(&name)
                .ok_or_else(|| ModelDataError::UnknownProperty(name.clone()))?;
            let ok = match (&self.properties[id.0 as usize].ty, &mut value) {
                (ModelPropertyType::Bool, ModelValue::Bool(_))
                | (ModelPropertyType::Int, ModelValue::Int(_))
                | (ModelPropertyType::Bits, ModelValue::Bits(_)) => true,
                (ModelPropertyType::Float, ModelValue::Float(f)) => {
                    if *f == 0.0 {
                        *f = 0.0; // -0.0 and 0.0 are one value
                    }
                    f.is_finite()
                }
                (ModelPropertyType::Enum(n), ModelValue::Enum(v)) => *v < *n,
                (ModelPropertyType::Str, ModelValue::Str(s)) => s.len() <= MAX_MODEL_DATA_STRING,
                (ModelPropertyType::Ref(declared), ModelValue::Ref(v)) => v == declared,
                _ => false,
            };
            if !ok {
                return Err(ModelDataError::WrongValue(name));
            }
            out.push((id, value));
        }
        out.sort_by_key(|(id, _)| *id);
        if let Some(pair) = out.windows(2).find(|p| p[0].0 == p[1].0) {
            let name = self.properties[pair[0].0.0 as usize].id.clone();
            return Err(ModelDataError::DuplicateEntry(name));
        }
        let data = ModelData { entries: out };
        match data.encoded_len() {
            n if n > MAX_MODEL_DATA_BYTES => Err(ModelDataError::TooLarge(n)),
            _ => Ok(data),
        }
    }
}

/// One position's model data: canonical, immutable, cheap to compare.
#[derive(Clone, Debug, Default, PartialEq)]
// no wire: only the registry builds one, which keeps it canonical and within the limits.
pub struct ModelData {
    entries: Vec<(ModelPropertyId, ModelValue)>,
}

// Floats are finite and `-0.0` is normalised by `build`, so equality is reflexive.
impl Eq for ModelData {}

impl Hash for ModelData {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for (id, value) in &self.entries {
            id.hash(state);
            match value {
                ModelValue::Bool(v) => v.hash(state),
                ModelValue::Int(v) => v.hash(state),
                ModelValue::Float(v) => v.to_bits().hash(state),
                ModelValue::Enum(v) | ModelValue::Bits(v) => v.hash(state),
                ModelValue::Str(v) | ModelValue::Ref(v) => v.hash(state),
            }
        }
    }
}

impl ModelData {
    /// The empty bag.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries, sorted by property.
    pub fn entries(&self) -> &[(ModelPropertyId, ModelValue)] {
        &self.entries
    }

    /// The value of `property`, if set.
    pub fn get(&self, property: ModelPropertyId) -> Option<&ModelValue> {
        self.entries
            .binary_search_by_key(&property, |e| e.0)
            .ok()
            .map(|i| &self.entries[i].1)
    }

    /// The entries by property id, as a mod gave them to `build`: what a model reads.
    pub fn to_entries(&self, registry: &ModelPropertyRegistry) -> Vec<ModelEntry> {
        self.entries
            .iter()
            .filter_map(|(id, value)| {
                let property = registry.property(*id)?;
                Some(ModelEntry {
                    property: property.id.clone(),
                    value: value.clone(),
                })
            })
            .collect()
    }

    /// The bytes this bag encodes to: 2 per property id plus 1 (bool), 4 (int, float, enum, bits,
    /// ref) or 1 and the length (text) per value. Capped at [`MAX_MODEL_DATA_BYTES`].
    pub fn encoded_len(&self) -> usize {
        self.entries
            .iter()
            .map(|(_, value)| {
                2 + match value {
                    ModelValue::Bool(_) => 1,
                    ModelValue::Str(s) => 1 + s.len(),
                    _ => 4,
                }
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prop(id: &str, ty: ModelPropertyType) -> ModelProperty {
        ModelProperty {
            id: id.into(),
            ty,
            neighbour_visible: true,
        }
    }

    /// One property of each type, `t:p0` to `t:p6`.
    fn registry() -> ModelPropertyRegistry {
        let mut r = ModelPropertyRegistry::default();
        let types = [
            ModelPropertyType::Bool,
            ModelPropertyType::Int,
            ModelPropertyType::Float,
            ModelPropertyType::Enum(3),
            ModelPropertyType::Bits,
            ModelPropertyType::Str,
            ModelPropertyType::Ref("minecraft:stone".into()),
        ];
        for (i, t) in types.into_iter().enumerate() {
            r.register(prop(&format!("t:p{i}"), t)).unwrap();
        }
        let unknown = r.resolve_refs(|n| (n == "minecraft:stone").then_some(1));
        assert!(unknown.is_empty());
        r
    }

    fn entry(property: &str, value: ModelValue) -> ModelEntry {
        ModelEntry {
            property: property.into(),
            value,
        }
    }

    #[test]
    fn every_type_round_trips_sorted_and_canonical() {
        let r = registry();
        let data = r
            .build(vec![
                entry("t:p6", ModelValue::Ref("minecraft:stone".into())),
                entry("t:p2", ModelValue::Float(-0.0)),
                entry("t:p0", ModelValue::Bool(true)),
                entry("t:p1", ModelValue::Int(-7)),
                entry("t:p3", ModelValue::Enum(2)),
                entry("t:p4", ModelValue::Bits(0b101101)),
                entry("t:p5", ModelValue::Str("hi".into())),
            ])
            .unwrap();
        let id = |n: &str| r.id_of(n).unwrap();
        assert_eq!(data.get(id("t:p4")), Some(&ModelValue::Bits(0b101101)));
        assert_eq!(data.get(id("t:p1")), Some(&ModelValue::Int(-7)));
        let back = data.to_entries(&r);
        assert_eq!(back.len(), 7);
        assert_eq!(
            r.build(back).unwrap(),
            data,
            "entries round-trip through build"
        );
        let order: Vec<_> = data.entries().iter().map(|e| e.0.0).collect();
        assert_eq!(order, [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(r.resolved_ref(id("t:p6")), Some(1));
        let zero = r
            .build(vec![entry("t:p2", ModelValue::Float(0.0))])
            .unwrap();
        let neg = r
            .build(vec![entry("t:p2", ModelValue::Float(-0.0))])
            .unwrap();
        assert_eq!(zero, neg);
    }

    #[test]
    fn values_that_break_their_type_are_refused() {
        let r = registry();
        let bad = |e| r.build(vec![e]).unwrap_err();
        let wrong = |n: &str| ModelDataError::WrongValue(n.into());
        for v in [f32::NAN, f32::INFINITY] {
            assert_eq!(bad(entry("t:p2", ModelValue::Float(v))), wrong("t:p2"));
        }
        assert_eq!(bad(entry("t:p3", ModelValue::Enum(3))), wrong("t:p3"));
        assert_eq!(bad(entry("t:p0", ModelValue::Int(1))), wrong("t:p0"));
        let long = ModelValue::Str("x".repeat(65));
        assert_eq!(bad(entry("t:p5", long)), wrong("t:p5"));
        let dirt = ModelValue::Ref("minecraft:dirt".into());
        assert_eq!(bad(entry("t:p6", dirt)), wrong("t:p6"));
        let twice = vec![
            entry("t:p0", ModelValue::Bool(true)),
            entry("t:p0", ModelValue::Bool(false)),
        ];
        assert_eq!(
            r.build(twice).unwrap_err(),
            ModelDataError::DuplicateEntry("t:p0".into())
        );
        assert_eq!(
            bad(entry("t:nope", ModelValue::Bool(true))),
            ModelDataError::UnknownProperty("t:nope".into())
        );
    }

    #[test]
    fn size_limits_are_exact() {
        let mut r = ModelPropertyRegistry::default();
        for i in 0..17 {
            r.register(prop(&format!("t:b{i}"), ModelPropertyType::Bool))
                .unwrap();
        }
        let bools = |n: usize| -> Vec<ModelEntry> {
            (0..n)
                .map(|i| entry(&format!("t:b{i}"), ModelValue::Bool(true)))
                .collect()
        };
        assert!(r.build(bools(16)).is_ok());
        assert_eq!(
            r.build(bools(17)).unwrap_err(),
            ModelDataError::TooManyProperties(17)
        );

        for i in 0..4 {
            r.register(prop(&format!("t:s{i}"), ModelPropertyType::Str))
                .unwrap();
        }
        // Four 61-byte strings encode to exactly 256 bytes; one more byte is refused.
        let four = |last: usize| -> Vec<ModelEntry> {
            (0..4)
                .map(|i| {
                    let len = if i == 3 { last } else { 61 };
                    entry(&format!("t:s{i}"), ModelValue::Str("x".repeat(len)))
                })
                .collect()
        };
        assert_eq!(r.build(four(61)).unwrap().encoded_len(), 256);
        assert_eq!(
            r.build(four(62)).unwrap_err(),
            ModelDataError::TooLarge(257)
        );
    }

    #[test]
    fn registration_refuses_duplicates_and_bad_declarations() {
        let mut r = ModelPropertyRegistry::default();
        r.register(prop("t:a", ModelPropertyType::Bool)).unwrap();
        assert_eq!(
            r.register(prop("t:a", ModelPropertyType::Int)).unwrap_err(),
            ModelDataError::DuplicateProperty("t:a".into())
        );
        for bad in [
            prop("nocolon", ModelPropertyType::Bool),
            prop("t:e", ModelPropertyType::Enum(0)),
        ] {
            assert!(matches!(
                r.register(bad),
                Err(ModelDataError::BadProperty(_))
            ));
        }
        r.register(prop("t:r", ModelPropertyType::Ref("x:y".into())))
            .unwrap();
        assert_eq!(r.resolve_refs(|_| None), ["x:y"]);
        assert_eq!(r.len(), 2);
    }
}
