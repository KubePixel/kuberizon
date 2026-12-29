//! Dynamic tint values (docs/design/mod-api/model-data.md, slice 8): a source's
//! `collect_dynamic_tint_values` colours a face by tint index from the position's model data, a
//! changed answer shows after the remesh, and a source that does not use it is never asked.
use super::mod_tint_tests::{resources, tint_values};
use super::*;
use crate::model_data::{ModelDataRegion, ModelDataStore, install_properties};
use horizon_assets::resource_source::ResourceRoot;
use mod_api::{
    BlockAndTintGetter, BlockMetadata, BlockState as ModState, BlockTintSource, ModelEntry,
    ModelProperty, ModelPropertyRegistry, ModelPropertyType, ModelValue, TintLayer,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Colours index 0 from the position's model data; a position without data gives no value, so
/// `color_in_world` (a fixed grey) answers.
struct Dynamic {
    uses: bool,
    asked: AtomicUsize,
}
impl BlockTintSource for Dynamic {
    fn color(&self, _: &ModState, _: &dyn BlockMetadata) -> u32 {
        0xFF_FFFF
    }
    fn color_in_world(
        &self,
        _: &ModState,
        _: &dyn BlockMetadata,
        _: &dyn BlockAndTintGetter,
        _: [i32; 3],
    ) -> u32 {
        0x01_0101
    }
    fn uses_dynamic_tint_values(&self) -> bool {
        self.uses
    }
    fn collect_dynamic_tint_values(
        &self,
        _: &ModState,
        _: &dyn BlockMetadata,
        level: &dyn BlockAndTintGetter,
        pos: [i32; 3],
        values: &mut Vec<u32>,
    ) {
        self.asked.fetch_add(1, Ordering::Relaxed);
        if let Some(ModelEntry {
            value: ModelValue::Bits(bits),
            ..
        }) = level.model_data(pos).first()
        {
            values.push(0x20_0000 | (bits & 0xFFFF));
        }
    }
}

#[test]
fn dynamic_tint_values_colour_the_face_and_follow_the_data() {
    let Some(root) = resources() else {
        return;
    };
    let mut registry = ModelPropertyRegistry::default();
    registry
        .register(ModelProperty {
            id: "test:sides".into(),
            ty: ModelPropertyType::Bits,
            neighbour_visible: true,
        })
        .unwrap();
    let bits = |value: u32| {
        registry
            .build(vec![ModelEntry {
                property: "test:sides".into(),
                value: ModelValue::Bits(value),
            }])
            .unwrap()
    };
    install_properties(registry.clone());

    let assets = Assets::load(&root).unwrap();
    let facts = BlockFacts::load(&root, assets.registry).unwrap();
    let biomes = Biomes::load(&ResourceRoot::directory(root.clone())).unwrap();
    let render = assets
        .reload(&ResourceRoot::directory(root.clone()))
        .unwrap();
    let visibility = crate::models::load_visibility(&root, assets.registry).unwrap();
    let mut chunk = Chunk::empty(0, 0);
    let oak = assets
        .registry
        .default_state("minecraft:oak_leaves")
        .unwrap();
    for (x, z) in [(2, 2), (8, 8)] {
        chunk.set(x, MIN_Y + 5, z, oak.0);
    }
    let mut region = [[None; 3]; 3];
    region[1][1] = Some(&chunk);

    let colours = |source: Arc<dyn BlockTintSource>, data: ModelDataRegion| {
        let mut tables =
            MeshTables::new(&assets, &render, &facts, visibility.clone(), None).unwrap();
        let layers = BTreeMap::from([(
            "minecraft:oak_leaves".to_string(),
            Arc::from([TintLayer::Source(source)]),
        )]);
        tables
            .apply_tint_layers(assets.registry, &layers, Some(tint_values(assets.registry)))
            .unwrap();
        let mut mesher = Mesher {
            nether_shading: false,
            shader_pack_lighting: false,
            separate_ao: false,
            shader_pack: false,
            looks: false,
            assets: &assets,
            render: &render,
            tables: &tables,
            biomes: &biomes,
            visibility: visibility.clone(),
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
        let mut scratch = MeshScratch::default();
        scratch.set_model_data(data);
        let mesh = mesher.mesh_reusing(&region, 0, SectionMesh::default(), &mut scratch);
        mesh.solid
            .iter()
            .chain(&mesh.translucent)
            .map(|v| v.color)
            .collect::<Vec<u32>>()
    };
    let has = |colours: &[u32], tint: u32| {
        colours.contains(&pack_rgb([tint >> 16 & 255, tint >> 8 & 255, tint & 255]))
    };

    let mut store = ModelDataStore::default();
    store.set(2, MIN_Y + 5, 2, MIN_Y, Some(bits(0x1234)));
    let source = Arc::new(Dynamic {
        uses: true,
        asked: AtomicUsize::new(0),
    });
    let seen = colours(source.clone(), store.capture((0, 0, 0), MIN_Y));
    assert!(
        has(&seen, 0x20_1234),
        "the leaf with data takes its dynamic value"
    );
    assert!(
        has(&seen, 0x01_0101),
        "a leaf whose list is empty keeps the source's own colour"
    );
    // The data changes: the next job's capture, the remeshed section, shows the new value.
    store.set(2, MIN_Y + 5, 2, MIN_Y, Some(bits(0x4321)));
    let after = colours(source.clone(), store.capture((0, 0, 0), MIN_Y));
    assert!(has(&after, 0x20_4321) && !has(&after, 0x20_1234));
    // A source that does not use the list is never asked for it.
    let quiet = Arc::new(Dynamic {
        uses: false,
        asked: AtomicUsize::new(0),
    });
    let seen = colours(quiet.clone(), store.capture((0, 0, 0), MIN_Y));
    assert_eq!(quiet.asked.load(Ordering::Relaxed), 0);
    assert!(!has(&seen, 0x20_4321) && has(&seen, 0x01_0101));
}

/// The client thread's per-position tint values (`block_dynamic_tint_values`) reach the face as the
/// worker callback's do, win over it for the index they cover, and a position without them keeps
/// the source's own answer.
#[test]
fn client_thread_tint_values_colour_the_face_like_the_worker_callback() {
    let Some(root) = resources() else {
        return;
    };
    let assets = Assets::load(&root).unwrap();
    let facts = BlockFacts::load(&root, assets.registry).unwrap();
    let biomes = Biomes::load(&ResourceRoot::directory(root.clone())).unwrap();
    let render = assets
        .reload(&ResourceRoot::directory(root.clone()))
        .unwrap();
    let visibility = crate::models::load_visibility(&root, assets.registry).unwrap();
    let mut chunk = Chunk::empty(0, 0);
    let oak = assets
        .registry
        .default_state("minecraft:oak_leaves")
        .unwrap();
    for (x, z) in [(2, 2), (8, 8)] {
        chunk.set(x, MIN_Y + 5, z, oak.0);
    }
    let mut region = [[None; 3]; 3];
    region[1][1] = Some(&chunk);
    let colours = |layer: TintLayer, data: ModelDataRegion| {
        let mut tables =
            MeshTables::new(&assets, &render, &facts, visibility.clone(), None).unwrap();
        let layers = BTreeMap::from([("minecraft:oak_leaves".to_string(), Arc::from([layer]))]);
        tables
            .apply_tint_layers(assets.registry, &layers, Some(tint_values(assets.registry)))
            .unwrap();
        let mut mesher = Mesher {
            nether_shading: false,
            shader_pack_lighting: false,
            separate_ao: false,
            shader_pack: false,
            looks: false,
            assets: &assets,
            render: &render,
            tables: &tables,
            biomes: &biomes,
            visibility: visibility.clone(),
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
        let mut scratch = MeshScratch::default();
        scratch.set_model_data(data);
        let mesh = mesher.mesh_reusing(&region, 0, SectionMesh::default(), &mut scratch);
        mesh.solid
            .iter()
            .chain(&mesh.translucent)
            .map(|v| v.color)
            .collect::<Vec<u32>>()
    };
    let has = |colours: &[u32], tint: u32| {
        colours.contains(&pack_rgb([tint >> 16 & 255, tint >> 8 & 255, tint & 255]))
    };
    let source = Arc::new(Dynamic {
        uses: false,
        asked: AtomicUsize::new(0),
    });
    let mut store = ModelDataStore::default();
    assert!(store.set_tint_values((2, MIN_Y + 5, 2), MIN_Y, &[0x20_1234]));
    let seen = colours(source.clone().into(), store.capture((0, 0, 0), MIN_Y));
    assert!(
        has(&seen, 0x20_1234),
        "the leaf with a client-thread list takes its value"
    );
    assert!(
        has(&seen, 0x01_0101),
        "the other leaf keeps the source's own colour"
    );
    assert_eq!(
        source.asked.load(Ordering::Relaxed),
        0,
        "no worker callback was needed"
    );
    // A changed list is the next capture's, and it wins over the worker callback's for its index.
    assert!(store.set_tint_values((2, MIN_Y + 5, 2), MIN_Y, &[0x20_4321]));
    let native = Arc::new(Dynamic {
        uses: true,
        asked: AtomicUsize::new(0),
    });
    let after = colours(native.clone().into(), store.capture((0, 0, 0), MIN_Y));
    assert!(has(&after, 0x20_4321) && !has(&after, 0x20_1234));
    // A vanilla source gives way to the list as a mod's own does.
    let vanilla = mod_api::VanillaTint::Constant(0xFF30_3030);
    let after = colours(vanilla.into(), store.capture((0, 0, 0), MIN_Y));
    assert!(has(&after, 0x20_4321) && has(&after, 0x30_3030));
    // Cleared, the leaf is the source's again.
    assert!(store.set_tint_values((2, MIN_Y + 5, 2), MIN_Y, &[]));
    let cleared = colours(source.into(), store.capture((0, 0, 0), MIN_Y));
    assert!(!has(&cleared, 0x20_4321) && has(&cleared, 0x01_0101));
}

/// `FabricBlockGetter.getBiomeFabric`: a tint source reads the biome at its block, and none
/// outside the meshed region.
#[test]
fn a_tint_source_reads_the_biome_at_its_block() {
    struct ByBiome;
    impl BlockTintSource for ByBiome {
        fn color(&self, _: &ModState, _: &dyn BlockMetadata) -> u32 {
            0xFF_FFFF
        }
        fn color_in_world(
            &self,
            _: &ModState,
            _: &dyn BlockMetadata,
            level: &dyn BlockAndTintGetter,
            pos: [i32; 3],
        ) -> u32 {
            let far = level.biome([pos[0] + 1000, pos[1], pos[2]]);
            match (level.biome(pos).as_deref(), far) {
                (Some("minecraft:desert"), None) => 0x0A_0B0C,
                _ => 0x01_0101,
            }
        }
    }
    let Some(root) = resources() else {
        return;
    };
    let assets = Assets::load(&root).unwrap();
    let facts = BlockFacts::load(&root, assets.registry).unwrap();
    let biomes = Biomes::load(&ResourceRoot::directory(root.clone())).unwrap();
    let render = assets
        .reload(&ResourceRoot::directory(root.clone()))
        .unwrap();
    let visibility = crate::models::load_visibility(&root, assets.registry).unwrap();
    let mut chunk = Chunk::empty(0, 0);
    let oak = assets.registry.default_state("minecraft:oak_leaves").unwrap();
    chunk.set(2, MIN_Y + 5, 2, oak.0);
    chunk.set(9, MIN_Y + 5, 9, oak.0);
    // Only the first leaf's 4x4x4 cell is desert.
    chunk.set_biome_cell(0, 1, 0, biomes.index["minecraft:desert"]);
    let mut region = [[None; 3]; 3];
    region[1][1] = Some(&chunk);
    let mut tables = MeshTables::new(&assets, &render, &facts, visibility.clone(), None).unwrap();
    let layers = BTreeMap::from([(
        "minecraft:oak_leaves".to_string(),
        Arc::from([TintLayer::Source(Arc::new(ByBiome) as Arc<dyn BlockTintSource>)]),
    )]);
    tables
        .apply_tint_layers(assets.registry, &layers, Some(tint_values(assets.registry)))
        .unwrap();
    let mut mesher = Mesher {
        nether_shading: false,
        shader_pack_lighting: false,
        separate_ao: false,
        shader_pack: false,
        looks: false,
        assets: &assets,
        render: &render,
        tables: &tables,
        biomes: &biomes,
        visibility,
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
    let mesh = mesher.mesh_reusing(&region, 0, SectionMesh::default(), &mut MeshScratch::default());
    let colours: Vec<u32> = mesh.solid.iter().chain(&mesh.translucent).map(|v| v.color).collect();
    let has = |tint: u32| colours.contains(&pack_rgb([tint >> 16 & 255, tint >> 8 & 255, tint & 255]));
    assert!(has(0x0A_0B0C), "the desert leaf reads its biome");
    assert!(has(0x01_0101), "the other leaf reads another biome");
}
