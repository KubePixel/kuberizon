//! Per-face neighbour hiding (docs/design/mod-api/model-data.md, slice 6): a rule or a native
//! hider removes exactly the seam face of the neighbour beside it, an opt-out keeps it, the ask
//! budget leaves faces showing, and with nothing registered nothing is asked.
use super::face_hiding::NativeHider;
use super::mod_tint_tests::{resources, tint_values};
use super::*;
use horizon_assets::resource_source::ResourceRoot;
use mod_api::{BlockAndTintGetter, BlockState as ModState, FaceHider, FaceHidingRule};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

struct World {
    assets: Assets,
    render: RenderAssets,
    tables: MeshTables,
    biomes: Biomes,
    visibility: FaceVisibility,
    stone: BlockStateId,
    glass: BlockStateId,
}

fn world(root: &std::path::Path) -> World {
    let assets = Assets::load(root).unwrap();
    let facts = BlockFacts::load(root, assets.registry).unwrap();
    let biomes = Biomes::load(&ResourceRoot::directory(root.to_owned())).unwrap();
    let render = assets
        .reload(&ResourceRoot::directory(root.to_owned()))
        .unwrap();
    let visibility = crate::models::load_visibility(root, assets.registry).unwrap();
    let tables = MeshTables::new(&assets, &render, &facts, visibility.clone(), None).unwrap();
    let state = |name| assets.registry.default_state(name).unwrap();
    let (stone, glass) = (state("minecraft:stone"), state("minecraft:glass"));
    World {
        assets,
        render,
        tables,
        biomes,
        visibility,
        stone,
        glass,
    }
}

impl World {
    fn rule(&mut self, rules: &[FaceHidingRule]) {
        self.tables
            .apply_face_hiding(self.assets.registry, rules, &BTreeMap::new());
    }

    fn native(&mut self, block: &str, hider: Arc<dyn FaceHider>) {
        // The hider reads the game-prepared states; the fixture's stand in for them.
        self.tables.mod_tints.values = Some(tint_values(self.assets.registry));
        let native = BTreeMap::from([(block.to_owned(), Arc::new(NativeHider::new(hider)))]);
        self.tables
            .apply_face_hiding(self.assets.registry, &[], &native);
    }

    /// How many vertices the section with `blocks` (section-local x, z at one height) meshes to.
    fn vertices(&self, blocks: &[([i32; 2], BlockStateId)], scratch: &mut MeshScratch) -> usize {
        let mesh = self.mesh(blocks, scratch);
        mesh.solid.len() + mesh.translucent.len()
    }

    fn mesh(&self, blocks: &[([i32; 2], BlockStateId)], scratch: &mut MeshScratch) -> SectionMesh {
        let mut chunk = Chunk::empty(0, 0);
        for ([x, z], id) in blocks {
            chunk.set(*x, MIN_Y + 5, *z, id.0);
        }
        let mut region = [[None; 3]; 3];
        region[1][1] = Some(&chunk);
        let mut mesher = Mesher {
            nether_shading: false,
            shader_pack_lighting: false,
            separate_ao: false,
            shader_pack: false,
            looks: false,
            assets: &self.assets,
            render: &self.render,
            tables: &self.tables,
            biomes: &self.biomes,
            visibility: self.visibility.clone(),
            zoom: BiomeZoom::new(0),
            blend_radius: 0,
            smooth_lighting: false,
            cutout_leaves: true,
            opaque_ice: false,
            translucent_layers: &[],
            leaf_culling: LeafCullingMode::Off,
            hidden_states: &[],
            part_tables: Default::default(),
        };
        mesher.mesh_reusing(&region, 0, SectionMesh::default(), scratch)
    }
}

fn glass_hides_stone(sides: u8, accepts_external: bool) -> Vec<FaceHidingRule> {
    vec![
        FaceHidingRule {
            block: "minecraft:glass".into(),
            hides: vec!["minecraft:stone".into()],
            sides,
            accepts_external: true,
        },
        FaceHidingRule {
            block: "minecraft:stone".into(),
            hides: vec![],
            sides: 0,
            accepts_external,
        },
    ]
}

/// Stone at x 5, glass at x 6: the stone's east face looks at the glass, which does not occlude.
fn pair(w: &World) -> [([i32; 2], BlockStateId); 2] {
    [([5, 5], w.stone), ([6, 5], w.glass)]
}

/// A glass block that hides the faces of stone toward it removes exactly the seam quad; the sides
/// mask picks which side of the glass hides, and a stone that opts out of external hiding keeps it.
#[test]
fn a_rule_hides_exactly_the_seam_face_and_an_opt_out_keeps_it() {
    let Some(root) = resources() else {
        return;
    };
    let mut w = world(&root);
    let mut scratch = MeshScratch::default();
    let blocks = pair(&w);
    let plain = w.vertices(&blocks, &mut scratch);
    let one_stone = w.vertices(&[([5, 5], w.stone)], &mut scratch);
    assert_eq!(one_stone % 6, 0, "a stone cube is six equal quads");
    let quad = one_stone / 6;

    let west = 1 << horizon_core::geometry::Direction::West as u8;
    let east = 1 << horizon_core::geometry::Direction::East as u8;
    w.rule(&glass_hides_stone(0x3F, true));
    assert_eq!(
        w.vertices(&blocks, &mut scratch),
        plain - quad,
        "the face toward the glass is gone, nothing else"
    );
    // The stone is west of the glass: the glass's west side touches it.
    w.rule(&glass_hides_stone(west, true));
    assert_eq!(w.vertices(&blocks, &mut scratch), plain - quad);
    w.rule(&glass_hides_stone(east, true));
    assert_eq!(
        w.vertices(&blocks, &mut scratch),
        plain,
        "the glass's east side is not the one that touches the stone"
    );
    w.rule(&glass_hides_stone(0x3F, false));
    assert_eq!(
        w.vertices(&blocks, &mut scratch),
        plain,
        "supportsExternalFaceHiding false keeps the face"
    );
    // Without rules the table is empty and the mesh is the plain one.
    w.rule(&[]);
    assert!(w.tables.mod_tints.face_hiding.is_empty());
    assert_eq!(w.vertices(&blocks, &mut scratch), plain);
}

/// Hides every stone face toward the block it serves, counting its asks.
struct Counting {
    asked: AtomicUsize,
    pure: bool,
    panic: bool,
}
impl FaceHider for Counting {
    fn hides_neighbor_face(
        &self,
        _: &dyn BlockAndTintGetter,
        _: [i32; 3],
        _: &ModState,
        _: &ModState,
        _: horizon_core::geometry::Direction,
    ) -> bool {
        self.asked.fetch_add(1, Ordering::Relaxed);
        if self.panic {
            panic!("a broken hider");
        }
        true
    }
    fn pure_by_state(&self) -> bool {
        self.pure
    }
}

/// A checkerboard of stone and glass: every stone has glass on four sides.
fn checkerboard(w: &World) -> Vec<([i32; 2], BlockStateId)> {
    (0..16)
        .flat_map(|x| (0..16).map(move |z| [x, z]))
        .map(|c| {
            (
                c,
                if (c[0] + c[1]) % 2 == 0 {
                    w.stone
                } else {
                    w.glass
                },
            )
        })
        .collect()
}

/// A native hider is asked on the worker, hides the faces it answers for, is asked once per
/// distinct triple when pure, stops being asked at the budget (the faces then show), and a hider
/// that panics is disabled so its blocks draw as if it were not there.
#[test]
fn a_native_hider_is_memoised_budgeted_and_disabled_when_it_panics() {
    let Some(root) = resources() else {
        return;
    };
    let mut w = world(&root);
    let mut scratch = MeshScratch::default();
    let blocks = checkerboard(&w);
    let plain = w.vertices(&blocks, &mut scratch);

    let hider = Arc::new(Counting {
        asked: AtomicUsize::new(0),
        pure: true,
        panic: false,
    });
    w.native("minecraft:glass", hider.clone());
    let hidden = w.vertices(&blocks, &mut scratch);
    assert!(hidden < plain, "the glass hid the seam faces of the stones");
    // At most 4 sides times the two states a face can belong to: the memo answers the rest.
    assert!(
        hider.asked.load(Ordering::Relaxed) <= 8,
        "a pure hider is asked once per distinct state pair and direction, not per face (asked {})",
        hider.asked.load(Ordering::Relaxed)
    );

    let impure = Arc::new(Counting {
        asked: AtomicUsize::new(0),
        pure: false,
        panic: false,
    });
    w.native("minecraft:glass", impure.clone());
    assert_eq!(w.vertices(&blocks, &mut scratch), hidden);
    let asks = impure.asked.load(Ordering::Relaxed);
    assert!(
        asks > 100,
        "an impure hider is asked per face (asked {asks})"
    );
    // Past the budget the rest of the faces show.
    scratch.face_memo.limit = 10;
    impure.asked.store(0, Ordering::Relaxed);
    assert!(w.vertices(&blocks, &mut scratch) > hidden);
    assert_eq!(impure.asked.load(Ordering::Relaxed), 10);

    let broken = Arc::new(Counting {
        asked: AtomicUsize::new(0),
        pure: false,
        panic: true,
    });
    w.native("minecraft:glass", broken.clone());
    let mut scratch = MeshScratch::default();
    assert_eq!(
        w.vertices(&blocks, &mut scratch),
        plain,
        "a panic leaves the faces showing"
    );
    assert_eq!(w.vertices(&blocks, &mut scratch), plain);
    assert_eq!(
        broken.asked.load(Ordering::Relaxed),
        1,
        "and the hider is not asked again"
    );
}

/// With nothing registered no table exists and no hider is asked: the blocks mesh as before.
#[test]
fn with_no_hider_nothing_is_asked() {
    let Some(root) = resources() else {
        return;
    };
    let mut w = world(&root);
    let mut scratch = MeshScratch::default();
    let blocks = checkerboard(&w);
    let plain = w.vertices(&blocks, &mut scratch);
    let hider = Arc::new(Counting {
        asked: AtomicUsize::new(0),
        pure: false,
        panic: false,
    });
    // Registered for a block that is not in the section.
    w.native("minecraft:gold_block", hider.clone());
    assert_eq!(w.vertices(&blocks, &mut scratch), plain);
    assert_eq!(hider.asked.load(Ordering::Relaxed), 0);
}

/// Glass hides every face of a neighbour that accepts external hiding.
struct GlassHides;
impl FaceHider for GlassHides {
    fn hides_neighbor_face(
        &self,
        _: &dyn BlockAndTintGetter,
        _: [i32; 3],
        _: &ModState,
        _: &ModState,
        _: horizon_core::geometry::Direction,
    ) -> bool {
        true
    }
}

/// Stone with its own `supportsExternalFaceHiding` answer; it hides nothing itself.
struct StoneAccepts(bool);
impl FaceHider for StoneAccepts {
    fn hides_neighbor_face(
        &self,
        _: &dyn BlockAndTintGetter,
        _: [i32; 3],
        _: &ModState,
        _: &ModState,
        _: horizon_core::geometry::Direction,
    ) -> bool {
        false
    }
    fn supports_external_face_hiding(&self, _: &ModState) -> bool {
        self.0
    }
}

fn native_glass_and_stone(w: &mut World, stone_accepts: bool) {
    w.tables.mod_tints.values = Some(tint_values(w.assets.registry));
    let hiders = BTreeMap::from([
        (
            "minecraft:glass".to_owned(),
            Arc::new(NativeHider::new(Arc::new(GlassHides))),
        ),
        (
            "minecraft:stone".to_owned(),
            Arc::new(NativeHider::new(Arc::new(StoneAccepts(stone_accepts)))),
        ),
    ]);
    w.tables.apply_face_hiding(w.assets.registry, &[], &hiders);
}

/// A native block's `supportsExternalFaceHiding` answer decides whether a glass neighbour hides
/// its face: accepted, the seam quad goes; refused, the face stays, as with a rule's opt-out.
#[test]
fn a_native_block_that_refuses_external_hiding_keeps_its_face() {
    let Some(root) = resources() else {
        return;
    };
    let mut w = world(&root);
    let mut scratch = MeshScratch::default();
    let blocks = pair(&w);
    let plain = w.vertices(&blocks, &mut scratch);
    let one_stone = w.vertices(&[([5, 5], w.stone)], &mut scratch);
    let quad = one_stone / 6;
    native_glass_and_stone(&mut w, true);
    assert_eq!(
        w.vertices(&blocks, &mut scratch),
        plain - quad,
        "the glass hides the stone's face toward it"
    );
    native_glass_and_stone(&mut w, false);
    assert_eq!(
        w.vertices(&blocks, &mut scratch),
        plain,
        "stone refused external hiding: its face stays"
    );
}

/// A hider of a block tag (`#test:panes`) serves the tag's members as the world's tags stand when
/// a section is meshed; a member with a hider of its own id keeps that one, and a tagged hider's
/// `supports_external_face_hiding` counts for its members.
#[test]
fn a_hider_of_a_block_tag_serves_its_members() {
    let Some(root) = resources() else {
        return;
    };
    let mut w = world(&root);
    let mut scratch = MeshScratch::default();
    let blocks = pair(&w);
    let plain = w.vertices(&blocks, &mut scratch);
    let quad = w.vertices(&[([5, 5], w.stone)], &mut scratch) / 6;
    w.native("#test:panes", Arc::new(GlassHides));
    let states = w.tables.mod_tints.values.as_ref().unwrap().states.clone();
    let tag = |name: &str| {
        let member = w.assets.registry.default_state(name).unwrap();
        super::face_hiding::install_block_tags(Arc::new(
            [(
                "test:panes".to_owned(),
                [states[member.0 as usize].block()].into(),
            )]
            .into(),
        ));
    };
    // The fixture tells apart only air, stone and leaves: any other block is its air.
    tag("minecraft:oak_leaves");
    assert_eq!(w.vertices(&blocks, &mut scratch), plain);
    tag("minecraft:glass");
    assert_eq!(w.vertices(&blocks, &mut scratch), plain - quad);

    // The glass's own hider hides nothing.
    let hiders = |tagged: Arc<dyn FaceHider>, glass: Arc<dyn FaceHider>| {
        BTreeMap::from([
            ("#test:panes".to_owned(), Arc::new(NativeHider::new(tagged))),
            (
                "minecraft:glass".to_owned(),
                Arc::new(NativeHider::new(glass)),
            ),
        ])
    };
    let own = hiders(Arc::new(GlassHides), Arc::new(StoneAccepts(true)));
    w.tables.apply_face_hiding(w.assets.registry, &[], &own);
    assert_eq!(w.vertices(&blocks, &mut scratch), plain);

    // The stone, by its tag, refuses to be hidden.
    tag("minecraft:stone");
    let refuses = hiders(Arc::new(StoneAccepts(false)), Arc::new(GlassHides));
    w.tables.apply_face_hiding(w.assets.registry, &[], &refuses);
    assert_eq!(w.vertices(&blocks, &mut scratch), plain);
}

/// Draws the glass beside stone in the solid layer.
struct SolidBesideStone;
impl FaceHider for SolidBesideStone {
    fn hides_neighbor_face(
        &self,
        _: &dyn BlockAndTintGetter,
        _: [i32; 3],
        _: &ModState,
        _: &ModState,
        _: horizon_core::geometry::Direction,
    ) -> bool {
        false
    }
    fn draws_solid(&self, level: &dyn BlockAndTintGetter, pos: [i32; 3], _: &ModState) -> bool {
        horizon_core::geometry::Direction::ALL.iter().any(|d| {
            let [dx, dy, dz] = d.normal();
            level.is_solid_render([pos[0] + dx, pos[1] + dy, pos[2] + dz])
        })
    }
}

/// `ChunkSectionLayer.SOLID` for one position: the glass beside the stone draws opaque, the same
/// block elsewhere keeps its layer, and no quad is lost.
#[test]
fn a_mod_draws_one_position_of_a_block_in_the_solid_layer() {
    let Some(root) = resources() else {
        return;
    };
    let mut w = world(&root);
    let mut scratch = MeshScratch::default();
    let glass = pair(&w)[1].1;
    let mut blocks = pair(&w).to_vec();
    blocks.push(([9, 9], glass));
    let solid = |w: &World, blocks: &[_], scratch: &mut MeshScratch| {
        let mesh = w.mesh(blocks, scratch);
        let opaque = (mesh.solid.iter()).filter(|v| v.layer & super::OPAQUE_LAYER != 0);
        (opaque.count(), mesh.solid.len() + mesh.translucent.len())
    };
    let (plain, all) = solid(&w, &blocks, &mut scratch);
    w.native("minecraft:glass", Arc::new(SolidBesideStone));
    let (mod_solid, same) = solid(&w, &blocks, &mut scratch);
    assert_eq!(same, all);
    let one_glass = w.vertices(&[([9, 9], glass)], &mut scratch);
    assert!(
        mod_solid > plain && mod_solid - plain <= one_glass,
        "{plain} {mod_solid}"
    );
    let (alone, _) = solid(&w, &[([9, 9], glass)], &mut scratch);
    assert_eq!(alone, 0, "no stone beside it");
}

/// Records what glass reads of the stone beside it: `isSolidRender` and a block tag.
#[derive(Default)]
struct ReadsNeighbour(std::sync::Mutex<Vec<(bool, bool, Option<bool>, Option<bool>)>>);
impl FaceHider for ReadsNeighbour {
    fn hides_neighbor_face(
        &self,
        level: &dyn BlockAndTintGetter,
        pos: [i32; 3],
        _: &ModState,
        _: &ModState,
        direction: horizon_core::geometry::Direction,
    ) -> bool {
        let [dx, dy, dz] = direction.normal();
        let neighbour = [pos[0] + dx, pos[1] + dy, pos[2] + dz];
        self.0.lock().unwrap().push((
            level.is_solid_render(neighbour),
            level.is_solid_render(pos),
            level.block_in_tag(neighbour, "#minecraft:mineable/pickaxe"),
            level.block_in_tag(neighbour, "leaves"),
        ));
        level.is_solid_render(neighbour)
    }
}

/// Smart Leaf Culling's cover test (`LeafCulling.surroundedByLeaves`): a hider on the mesh
/// worker reads whether its neighbour is a solid render (stone is, glass is not) and in a tag.
#[test]
fn a_hider_reads_its_neighbours_solid_render_and_tags() {
    let Some(root) = resources() else {
        return;
    };
    let mut w = world(&root);
    let mut scratch = MeshScratch::default();
    let blocks = pair(&w);
    let plain = w.vertices(&blocks, &mut scratch);
    let quad = w.vertices(&[([5, 5], w.stone)], &mut scratch) / 6;
    let reads = Arc::new(ReadsNeighbour::default());
    w.native("minecraft:glass", reads.clone());
    let stone = mod_api::__private::block_key("minecraft:stone").unwrap();
    super::face_hiding::install_block_tags(Arc::new(
        [(
            "minecraft:mineable/pickaxe".to_owned(),
            [stone].into_iter().collect(),
        )]
        .into_iter()
        .collect(),
    ));
    assert_eq!(w.vertices(&blocks, &mut scratch), plain - quad);
    assert_eq!(
        reads.0.lock().unwrap().as_slice(),
        [(true, false, Some(true), Some(false))]
    );
}
