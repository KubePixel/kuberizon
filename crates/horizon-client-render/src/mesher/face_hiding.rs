//! Per-face neighbour hiding (`docs/design/mod-api/model-data.md`, slice 6): NeoForge's
//! `hidesNeighborFace` and `supportsExternalFaceHiding`. A block that hides the faces its
//! neighbours draw toward it is a *hider*. Two forms: a declarative rule (`register_face_hiding`),
//! kept as a sparse table the mesher reads (wasm mods have it too), and a native
//! [`FaceHider`] (`register_face_hiders`) asked on the mesh worker. Hiding only removes a face
//! after the mesher's own tests, so it composes with them and never shows what they hide.
//!
//! With nothing registered the table is empty and the mesher pays one bool test per section.
use super::{MeshTables, Tints, mod_tint::Region};
use crate::fast_hash::FxHashMap;
use horizon_core::geometry::Direction;
use horizon_world::registry::{BlockRegistry, BlockStateId};
use mod_api::{FaceHider, FaceHidingRule};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// Most asks of native hiders one section makes; past it the faces show.
pub const MAX_ASKS_PER_SECTION: u32 = 20_000;

/// A native hider with the flag that disables it after it panics.
pub struct NativeHider {
    hider: Arc<dyn FaceHider>,
    failed: AtomicBool,
}

impl NativeHider {
    /// Holds `hider`, enabled.
    pub fn new(hider: Arc<dyn FaceHider>) -> Self {
        Self {
            hider,
            failed: AtomicBool::new(false),
        }
    }

    /// The hider's answer; None once it panicked, which disables it.
    fn ask(&self, ask: impl FnOnce(&dyn FaceHider) -> bool) -> Option<bool> {
        if self.failed.load(Ordering::Relaxed) {
            return None;
        }
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ask(&*self.hider)))
            .inspect_err(|_| {
                self.failed.store(true, Ordering::Relaxed);
                log::error!("Horizon: a face hider panicked; it is disabled");
            })
            .ok()
    }

    /// `supports_external_face_hiding`; true from a hider that panics, which disables it.
    fn accepts(&self, state: &mod_api::BlockState) -> bool {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.hider.supports_external_face_hiding(state)
        }))
        .unwrap_or_else(|_| {
            self.failed.store(true, Ordering::Relaxed);
            true
        })
    }
}

type Registered = (Vec<FaceHidingRule>, BTreeMap<String, Arc<NativeHider>>);
static REGISTERED: OnceLock<Registered> = OnceLock::new();

/// A world's block tags by name (`minecraft:leaves`), members as block keys.
pub type BlockTags =
    std::collections::HashMap<String, std::collections::HashSet<mod_api::BlockKey>>;
static BLOCK_TAGS: std::sync::RwLock<Option<Arc<BlockTags>>> = std::sync::RwLock::new(None);

/// The block tags the mesh workers answer `BlockAndTintGetter::block_in_tag` from: the game
/// sets them each time a world's tags load (a data pack reload too).
pub fn install_block_tags(tags: Arc<BlockTags>) {
    *BLOCK_TAGS.write().unwrap_or_else(|e| e.into_inner()) = Some(tags);
}

/// Whether `block` is in `tag` (`#` and a missing `minecraft:` allowed), None before
/// [`install_block_tags`].
pub(super) fn block_in_tag(block: mod_api::BlockKey, tag: &str) -> Option<bool> {
    let tags = BLOCK_TAGS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()?;
    let tag = tag.strip_prefix('#').unwrap_or(tag);
    let set = if tag.contains(':') {
        tags.get(tag)
    } else {
        tags.get(&format!("minecraft:{tag}"))
    };
    Some(set.is_some_and(|set| set.contains(&block)))
}

/// Keeps the mods' face hiding for the process (`register_face_hiding`, `register_face_hiders`);
/// the first call wins. Every mesh table build binds it to its states.
pub fn install(rules: Vec<FaceHidingRule>, hiders: BTreeMap<String, Arc<dyn FaceHider>>) {
    let hiders = hiders
        .into_iter()
        .map(|(block, hider)| (block, Arc::new(NativeHider::new(hider))))
        .collect();
    let _ = REGISTERED.set((rules, hiders));
}

pub(super) fn registered() -> Option<&'static Registered> {
    REGISTERED
        .get()
        .filter(|(rules, hiders)| !rules.is_empty() || !hiders.is_empty())
}

/// The declarative rules [`install`] kept (empty before it).
pub fn installed_rules() -> Vec<FaceHidingRule> {
    REGISTERED
        .get()
        .map(|(rules, _)| rules.clone())
        .unwrap_or_default()
}

/// Whether a native hider is registered: the tables then need the game-prepared block states.
pub fn has_native_hiders() -> bool {
    REGISTERED
        .get()
        .is_some_and(|(_, hiders)| !hiders.is_empty())
}

enum Hider {
    /// A rule: the sides that hide (bit per direction) and, as a bitset over state ids, the
    /// states whose face toward the block it hides.
    Rule {
        sides: u8,
        hidden: Arc<[u64]>,
    },
    Native(Arc<NativeHider>),
}

/// The states' hiders and opt-outs, by state id; both empty when no mod registered any.
#[derive(Default)]
pub(super) struct FaceHiding {
    hiders: Vec<Option<Arc<Hider>>>,
    /// By state: `supportsExternalFaceHiding` is false.
    no_external: Vec<bool>,
    /// Hiders of a block tag's members (`register(["#..."], _)`), looked up as a section is
    /// meshed: the tags are the world's and change without a table build.
    tagged: Vec<(String, Arc<Hider>)>,
}

/// What the tagged hiders say of a state: the one that hides for it, and whether it accepts
/// external hiding.
type Tagged = (Option<Arc<Hider>>, bool);

/// The answers of native hiders for the section being meshed, and how many were asked.
pub struct FaceMemo {
    answers: FxHashMap<(u32, u32, u8), bool>,
    tagged: FxHashMap<u32, Tagged>,
    asks: u32,
    /// Most asks a section makes: [`MAX_ASKS_PER_SECTION`], lowered by tests.
    pub limit: u32,
}

impl Default for FaceMemo {
    fn default() -> Self {
        Self {
            answers: FxHashMap::default(),
            tagged: FxHashMap::default(),
            asks: 0,
            limit: MAX_ASKS_PER_SECTION,
        }
    }
}

impl FaceMemo {
    /// Forgets everything: a memo lives for one section.
    pub fn clear(&mut self) {
        self.answers.clear();
        self.tagged.clear();
        self.asks = 0;
    }
}

impl FaceHiding {
    pub(super) fn is_empty(&self) -> bool {
        self.hiders.is_empty() && self.tagged.is_empty()
    }

    /// The tagged hider of state `id`, none for a block registered by its id. Members are tested
    /// once per state and section.
    fn tagged(&self, tables: &MeshTables, memo: &mut FaceMemo, id: u32) -> Tagged {
        let none = (None, true);
        if self.tagged.is_empty() || matches!(self.hiders.get(id as usize), Some(Some(_))) {
            return none;
        }
        if let Some(found) = memo.tagged.get(&id) {
            return found.clone();
        }
        let state = (tables.mod_tints.values.as_ref()).and_then(|v| v.states.get(id as usize));
        let found = state
            .and_then(|state| {
                let (_, hider) = (self.tagged.iter())
                    .find(|(tag, _)| block_in_tag(state.block(), tag) == Some(true))?;
                let Hider::Native(native) = &**hider else {
                    return None;
                };
                Some((Some(hider.clone()), native.accepts(state)))
            })
            .unwrap_or(none);
        memo.tagged.insert(id, found.clone());
        found
    }

    /// Binds `rules` and `native` to `registry`'s states. A native hider needs `states`, the
    /// game-prepared values of every state (to ask `supports_external_face_hiding` and later
    /// `hides_neighbor_face`); without them it is logged and left out. An unknown block is logged.
    pub(super) fn build(
        registry: &BlockRegistry,
        rules: &[FaceHidingRule],
        native: &BTreeMap<String, Arc<NativeHider>>,
        states: Option<&[mod_api::BlockState]>,
    ) -> Self {
        let len = registry.len();
        let mut by_name: FxHashMap<&str, Vec<u32>> = FxHashMap::default();
        for i in 0..len {
            if let Some(state) = registry.state(BlockStateId(i as u32)) {
                by_name
                    .entry(state.name.as_str())
                    .or_default()
                    .push(i as u32);
            }
        }
        let mut out = Self::default();
        let known = |block: &str| {
            let states = by_name.get(block);
            if states.is_none() {
                log::warn!("Horizon: face hiding names {block}, which no block is");
            }
            states
        };
        for rule in rules {
            let Some(own) = known(&rule.block) else {
                continue;
            };
            if !rule.accepts_external {
                out.no_external.resize(len, false);
                for &id in own {
                    out.no_external[id as usize] = true;
                }
            }
            if rule.hides.is_empty() || rule.sides & 0x3F == 0 {
                continue;
            }
            let mut hidden = vec![0u64; len.div_ceil(64)];
            for name in &rule.hides {
                for &id in known(name).into_iter().flatten() {
                    hidden[id as usize / 64] |= 1 << (id % 64);
                }
            }
            let hider = Arc::new(Hider::Rule {
                sides: rule.sides & 0x3F,
                hidden: hidden.into(),
            });
            out.hiders.resize(len, None);
            for &id in own {
                out.hiders[id as usize] = Some(hider.clone());
            }
        }
        for (block, hider) in native {
            let tag = block.strip_prefix('#');
            let own = match tag {
                Some(_) => None,
                None => match known(block) {
                    Some(own) => Some(own),
                    None => continue,
                },
            };
            let Some(states) = states else {
                log::warn!(
                    "Horizon: the face hider of {block} needs game-prepared block states; left out"
                );
                continue;
            };
            let entry = Arc::new(Hider::Native(hider.clone()));
            let Some(own) = own else {
                out.tagged.push((block.clone(), entry));
                continue;
            };
            out.hiders.resize(len, None);
            for &id in own {
                out.hiders[id as usize] = Some(entry.clone());
                if !hider.accepts(&states[id as usize]) {
                    out.no_external.resize(len, false);
                    out.no_external[id as usize] = true;
                }
            }
        }
        if !out.hiders.iter().any(Option::is_some) {
            out.hiders = Vec::new();
        }
        if !out.no_external.contains(&true) {
            out.no_external = Vec::new();
        }
        // An opt-out alone still needs the mesher to ask, so keep the (all-`None`) hider list
        // non-empty: `is_empty` is what the mesher tests.
        if out.hiders.is_empty() && !out.no_external.is_empty() {
            out.hiders = vec![None; len];
        }
        out
    }

    /// Whether the face of a block of state `a` toward its neighbour of state `b` in direction `d`
    /// (the neighbour at `pos_b`) is hidden by `b`: `a` accepts external hiding and `b` hides its
    /// side toward `a`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn hides(
        &self,
        tables: &MeshTables,
        memo: &mut FaceMemo,
        tints: &mut Tints,
        nether: bool,
        a: u32,
        b: u32,
        d: Direction,
        pos_b: [i32; 3],
    ) -> bool {
        if self.no_external.get(a as usize).copied().unwrap_or(false) {
            return false;
        }
        let tagged;
        let hider = match self.hiders.get(b as usize) {
            Some(Some(hider)) => hider,
            _ => {
                tagged = self.tagged(tables, memo, b).0;
                let Some(hider) = &tagged else {
                    return false;
                };
                hider
            }
        };
        if !self.tagged(tables, memo, a).1 {
            return false;
        }
        let toward = d.opposite();
        match &**hider {
            Hider::Rule { sides, hidden } => {
                sides >> toward as u8 & 1 != 0
                    && hidden
                        .get(a as usize / 64)
                        .is_some_and(|word| word >> (a % 64) & 1 != 0)
            }
            Hider::Native(native) => {
                if native.failed.load(Ordering::Relaxed) {
                    return false;
                }
                let pure = native.hider.pure_by_state();
                let key = (a, b, toward as u8);
                if pure && let Some(&answer) = memo.answers.get(&key) {
                    return answer;
                }
                static WARNED: AtomicBool = AtomicBool::new(false);
                if memo.asks >= memo.limit {
                    if !WARNED.swap(true, Ordering::Relaxed) {
                        log::warn!(
                            "Horizon: a section asked face hiders {MAX_ASKS_PER_SECTION} times; \
                             the rest of its faces show"
                        );
                    }
                    return false;
                }
                let Some(values) = tables.mod_tints.values.as_ref() else {
                    return false;
                };
                memo.asks += 1;
                let region = Region {
                    tables,
                    tints: RefCell::new(&mut *tints),
                    nether,
                };
                let asked = native.ask(|hider| {
                    let (own, other) = (&values.states[b as usize], &values.states[a as usize]);
                    hider.hides_neighbor_face(&region, pos_b, own, other, toward)
                });
                if pure && let Some(answer) = asked {
                    memo.answers.insert(key, answer);
                }
                asked.unwrap_or(false)
            }
        }
    }

    /// Whether the block of state `id` at `pos` draws in the solid layer there
    /// (`FaceHider::draws_solid`): false without a native hider.
    pub(super) fn draws_solid(
        &self,
        tables: &MeshTables,
        memo: &mut FaceMemo,
        tints: &mut Tints,
        nether: bool,
        id: u32,
        pos: [i32; 3],
    ) -> bool {
        let hider = match self.hiders.get(id as usize) {
            Some(Some(hider)) => Some(hider.clone()),
            _ => self.tagged(tables, memo, id).0,
        };
        let (Some(Hider::Native(native)), Some(values)) =
            (hider.as_deref(), tables.mod_tints.values.as_ref())
        else {
            return false;
        };
        let region = Region {
            tables,
            tints: RefCell::new(tints),
            nether,
        };
        let state = &values.states[id as usize];
        let asked = native.ask(|hider| hider.draws_solid(&region, pos, state));
        asked.unwrap_or(false)
    }
}

impl MeshTables {
    /// Binds the mods' face hiding to this table's states: `rules` (declarative) and `native`
    /// (a native hider for a block replaces its rule's hiding; an opt-out in the rule stays).
    /// Call it after [`MeshTables::apply_tint_layers`], which a native hider needs the states of.
    pub fn apply_face_hiding(
        &mut self,
        registry: &BlockRegistry,
        rules: &[FaceHidingRule],
        native: &BTreeMap<String, Arc<NativeHider>>,
    ) {
        let states = self.mod_tints.values.as_ref().map(|v| &*v.states);
        self.mod_tints.face_hiding = FaceHiding::build(registry, rules, native, states);
    }

    /// Binds what [`install`] kept, if anything.
    pub(super) fn apply_registered_face_hiding(&mut self, registry: &BlockRegistry) {
        if let Some((rules, native)) = registered() {
            self.apply_face_hiding(registry, rules, native);
        }
    }
}
