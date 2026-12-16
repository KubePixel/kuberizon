//! Typed identities and declarations of block entity types.
use crate::BlockEntityTypeKey;
use std::{fmt, sync::Arc};

/// The mirror followed by rotation applied during structure placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct StructureTransform {
    /// Rotation after mirroring.
    pub rotation: crate::StructureRotation,
    /// Mirror before rotation.
    pub mirror: crate::StructureMirror,
}

impl StructureTransform {
    /// Apply `mirror` first and then `rotation`, as template placement does.
    pub fn new(rotation: crate::StructureRotation, mirror: crate::StructureMirror) -> Self {
        Self { rotation, mirror }
    }
    /// Where `pos`, relative to a template, lands relative to the placement's origin
    /// (`StructureTemplate.transform(pos, mirror, rotation, pivot)`): mirrored, then turned about
    /// `pivot`.
    pub fn apply(&self, pos: [i32; 3], pivot: [i32; 3]) -> [i32; 3] {
        let [mut x, y, mut z] = pos;
        match self.mirror {
            crate::StructureMirror::LeftRight => z = -z,
            crate::StructureMirror::FrontBack => x = -x,
            crate::StructureMirror::None => {}
        }
        let [px, _, pz] = pivot;
        match self.rotation {
            crate::StructureRotation::Counterclockwise90 => [px - pz + z, y, px + pz - x],
            crate::StructureRotation::Clockwise90 => [px + pz - z, y, pz - px + x],
            crate::StructureRotation::Clockwise180 => [px + px - x, y, pz + pz - z],
            crate::StructureRotation::None => [x, y, z],
        }
    }
}

/// A deterministic transform declined the saved data. Placement keeps the original.
#[derive(Clone, Debug, PartialEq, Eq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct TransformRefusal {
    /// Diagnostic explaining why the original data must be kept.
    pub reason: String,
}

impl TransformRefusal {
    /// Decline a transform with a diagnostic.
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}
impl fmt::Display for TransformRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.reason.fmt(f)
    }
}
impl std::error::Error for TransformRefusal {}
impl From<(crate::Identifier, String)> for TransformRefusal {
    fn from((id, reason): (crate::Identifier, String)) -> Self {
        Self::new(format!("{id}: {reason}"))
    }
}

/// Saved-data transform, shared by native and wasm declarations.
/// Runs on the server during structure placement, possibly on worldgen worker threads.
/// Its only inputs are saved data, rotation and mirror. Determinism is the mod's
/// obligation, not enforced: any matching `Send + Sync` closure is accepted.
/// The engine preserves the original `id` and any original `x`, `y`, `z` fields.
/// Return a refusal to keep the original data. Output must fit standard NBT limits
/// (64 MiB, one million nodes, depth 512); invalid output keeps the original.
/// Do not panic: native unwinds are caught, and wasm traps refuse the call.
pub trait BlockEntityTransform: Send + Sync + 'static {
    /// Transform saved data; no Host or world handle is supplied.
    fn transform(
        &self,
        data: &crate::Compound,
        transform: StructureTransform,
    ) -> Result<crate::Compound, TransformRefusal>;
}
impl<F> BlockEntityTransform for F
where
    F: Fn(&crate::Compound, StructureTransform) -> Result<crate::Compound, TransformRefusal>
        + Send
        + Sync
        + 'static,
{
    fn transform(
        &self,
        data: &crate::Compound,
        transform: StructureTransform,
    ) -> Result<crate::Compound, TransformRefusal> {
        self(data, transform)
    }
}

/// A native Part cannot be attached to this type during registration.
#[derive(horizon_mod_api_macros::Wire)]
#[wire(internal_field_layouts)]
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BlockEntityPartError {
    /// Vanilla entities do not expose a native Part's payload.
    VanillaType {
        /// The block entity type that was refused.
        kind: BlockEntityTypeKey,
    },
    /// This Part type is already attached to the entity type.
    Duplicate {
        /// The block entity type that was refused.
        kind: BlockEntityTypeKey,
        /// The Part type that is already attached.
        part: &'static str,
    },
}

impl fmt::Display for BlockEntityPartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VanillaType { kind } => write!(
                f,
                "cannot attach a native block entity Part to vanilla type {}",
                crate::content::registry_keys::block_entity_type_display_name(*kind)
            ),
            Self::Duplicate { kind, part } => {
                write!(
                    f,
                    "Part {part} is attached to type {} twice",
                    crate::content::registry_keys::block_entity_type_display_name(*kind)
                )
            }
        }
    }
}

impl std::error::Error for BlockEntityPartError {}

// no wire: borrowed host or registrar backend; access stays scoped to the owning call.
/// Builds one mod block entity type during registration on native and wasm.
// exhaustive: its fields are private, so mods cannot build or destructure it
pub struct BlockEntityTypeBuilder<'a> {
    pub(crate) registrar: &'a mut dyn crate::Registrar,
    pub(crate) id: String,
    pub(crate) blocks: Vec<String>,
    pub(crate) transform: Option<Arc<dyn BlockEntityTransform>>,
}

impl BlockEntityTypeBuilder<'_> {
    /// The blocks which may contain this type. A bare name is this mod's own, as the type's
    /// id is, so `.blocks(&["press"])` names `<mod id>:press`; the block may be declared later.
    /// `minecraft:water_cauldron` is the one vanilla block that can opt into a mod-owned
    /// holder. Its identity and levels stay vanilla; other vanilla factory claims are refused.
    pub fn blocks(mut self, blocks: &[&str]) -> Self {
        self.blocks = blocks.iter().map(|block| (*block).to_owned()).collect();
        self
    }

    /// Set the optional saved-data transform; the mod must ensure determinism.
    pub fn transform(mut self, step: impl BlockEntityTransform) -> Self {
        self.transform = Some(Arc::new(step));
        self
    }

    /// Register the type and return its typed key.
    pub fn build(self) -> BlockEntityTypeKey {
        let key = self
            .registrar
            .declare_block_entity_type(&self.id, self.blocks);
        if let Some(step) = self.transform {
            self.registrar.set_block_entity_transform(key, step);
        }
        key
    }
}

impl crate::BlockEntityTypeAddBlocksEvent<'_> {
    /// Add blocks to one registered type, leaving its factory unchanged.
    pub fn modify(&mut self, kind: BlockEntityTypeKey, blocks: &[crate::BlockKey]) {
        self.additions
            .extend(blocks.iter().map(|&block| (kind, block)));
    }

    /// Add blocks to every registered type accepted by `predicate`.
    pub fn modify_matching(
        &mut self,
        mut predicate: impl FnMut(BlockEntityTypeKey) -> bool,
        blocks: &[crate::BlockKey],
    ) {
        for &kind in self.types {
            if predicate(kind) {
                self.additions
                    .extend(blocks.iter().map(|&block| (kind, block)));
            }
        }
    }
}

#[cfg(test)]
mod structure_transform_tests {
    use super::StructureTransform;
    use crate::{StructureMirror as M, StructureRotation as R};

    /// `StructureTemplate.transform` of 2 1 3 about the origin and about 1 0 1.
    #[test]
    fn transform_matches_vanilla() {
        let at = |rotation, mirror, pivot| {
            StructureTransform::new(rotation, mirror).apply([2, 1, 3], pivot)
        };
        assert_eq!(at(R::None, M::None, [0; 3]), [2, 1, 3]);
        assert_eq!(at(R::Clockwise90, M::None, [0; 3]), [-3, 1, 2]);
        assert_eq!(at(R::Clockwise180, M::None, [0; 3]), [-2, 1, -3]);
        assert_eq!(at(R::Counterclockwise90, M::None, [0; 3]), [3, 1, -2]);
        assert_eq!(at(R::None, M::LeftRight, [0; 3]), [2, 1, -3]);
        assert_eq!(at(R::None, M::FrontBack, [0; 3]), [-2, 1, 3]);
        assert_eq!(at(R::Clockwise90, M::FrontBack, [0; 3]), [-3, 1, -2]);
        assert_eq!(at(R::Clockwise90, M::None, [1, 0, 1]), [-1, 1, 2]);
        assert_eq!(at(R::Counterclockwise90, M::None, [1, 0, 1]), [3, 1, 0]);
    }
}
