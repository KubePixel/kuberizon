#![cfg(test)]
//! What a data pack in the world's `datapacks` folder adds to registries the game reads through
//! its own tables: features for `/place`, painting variants and timelines.
use super::native_entity_refs::tests::with_game;
use horizon_client::chunk::Chunk;
use std::sync::Arc;

const FILES: [(&str, &str); 14] = [
    (
        "data/test/tags/block/open.json",
        r#"{"values":["minecraft:air"]}"#,
    ),
    (
        "data/test/worldgen/feature/column.json",
        r#"{"type":"minecraft:block_column","direction":"down","prioritize_tip":true,
            "allowed_placement":{"type":"minecraft:matching_block_tag","tag":"test:open","offset":[0,1,0]},
            "layers":[{"height":10,"provider":{"id":"minecraft:gold_block"}}]}"#,
    ),
    (
        "data/test/worldgen/placed_feature/column.json",
        r#"{"feature":"test:column","placement":[]}"#,
    ),
    (
        "data/test/worldgen/template_pool/column.json",
        r#"{"fallback":"minecraft:empty","elements":[{"weight":1,"element":{
            "element_type":"minecraft:feature_pool_element","feature":"test:column","projection":"rigid"}}]}"#,
    ),
    (
        "data/test/worldgen/structure/column.json",
        r#"{"type":"minecraft:jigsaw","biomes":[],"step":"surface_structures","spawn_overrides":{},
            "start_pool":"test:column","size":1,"start_height":{"absolute":150},
            "max_distance_from_center":80,"use_expansion_hack":false}"#,
    ),
    (
        "pack.mcmeta",
        r#"{"pack":{"description":"","min_format":[121,0],"max_format":[121,0]}}"#,
    ),
    (
        "data/test/worldgen/feature/gold.json",
        r#"{"type":"minecraft:simple_block","to_place":{"id":"minecraft:gold_block"}}"#,
    ),
    (
        "data/test/worldgen/placed_feature/gold.json",
        r#"{"feature":"test:gold","placement":[]}"#,
    ),
    (
        "data/test/worldgen/template_pool/gold.json",
        r#"{"fallback":"minecraft:empty","elements":[{"weight":1,"element":{
            "element_type":"minecraft:feature_pool_element","feature":"test:gold","projection":"rigid"}}]}"#,
    ),
    (
        "data/test/worldgen/structure/gold.json",
        r#"{"type":"minecraft:jigsaw","biomes":[],"step":"surface_structures","spawn_overrides":{},
            "start_pool":"test:gold","size":1,"start_height":{"absolute":150},
            "max_distance_from_center":80,"use_expansion_hack":false}"#,
    ),
    (
        "data/test/painting_variant/wide.json",
        r#"{"asset_id":"test:wide","width":5,"height":1}"#,
    ),
    (
        "data/minecraft/tags/painting_variant/placeable.json",
        r#"{"values":["test:wide"]}"#,
    ),
    (
        "data/test/timeline/end_light.json",
        r#"{"clock":"minecraft:the_end","tracks":{"minecraft:visual/sky_light_factor":{
            "keyframes":[{"ticks":0,"value":0.75}]}}}"#,
    ),
    (
        "data/minecraft/tags/timeline/in_end.json",
        r#"{"values":["test:end_light"]}"#,
    ),
];

#[test]
#[ignore = "daily"]
fn a_world_packs_features_paintings_and_timelines_are_the_worlds() {
    let _publication = horizon_client::datapack_net::isolate_server_publication();
    let scratch = tempfile::tempdir().unwrap();
    for (name, text) in FILES {
        let file = scratch.path().join("datapacks/test").join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    with_game(|game| {
        let mut request = super::world_loading::WorldRequest::new(
            "world pack",
            Some("world pack"),
            Some(1),
            true,
            None,
            Arc::new(horizon_client::gamerules::RuleRegistry::vanilla()),
        )
        .unwrap();
        request.save_root = scratch.path().to_owned();
        game.load_world(request).unwrap();
        game.options.dedicated = Some(Vec::new());
        for cx in -1..=1 {
            for cz in -1..=1 {
                game.world
                    .chunks
                    .insert((cx, cz), Arc::new(Chunk::empty(cx, cz)));
                let _ = game
                    .block_ticks
                    .add_empty_chunk(horizon_core::position::ChunkPos::new(cx, cz));
            }
        }
        let mut run = |command: &str| {
            game.chat_capture = Some(Vec::new());
            let ok = game.as_console(|game| game.run_command(command));
            let said = game.chat_capture.take().unwrap_or_default();
            let said: Vec<_> = said.iter().map(horizon_client::text::Text::plain).collect();
            assert!(ok, "{command}: {said:?}");
        };
        run("place feature test:gold 3 200 3");
        run("execute if block 3 200 3 minecraft:gold_block");
        // Its pool's only element is the feature, whose piece stands one block below the start
        // height (`StructurePoolElement.getGroundLevelDelta`).
        run("place structure test:gold 0 0 0");
        run("execute if block 0 149 0 minecraft:gold_block");
        // A feature that tests its pack's own block tag.
        run("place feature test:column 5 100 5");
        run("execute if block 5 91 5 minecraft:gold_block");
        run("place structure test:column 16 0 16");
        run("execute if block 16 140 16 minecraft:gold_block");

        assert_eq!(game.painting_variants.get("test:wide").unwrap().width, 5);
        let sync = super::lan::sync::sync_data(
            &game.options.resources,
            &game.res.core.item_data,
            &game.pack_files(),
        )
        .unwrap();
        for (registry, tag, own, vanilla) in [
            (
                "painting_variant",
                "placeable",
                "test:wide",
                "minecraft:kebab",
            ),
            (
                "timeline",
                "in_end",
                "test:end_light",
                "minecraft:villager_schedule",
            ),
        ] {
            let registry = format!("minecraft:{registry}");
            let names = &sync.dynamic.registries[&registry];
            let tags = sync.tags.registries.iter().find(|r| r.registry == registry);
            let tag = format!("minecraft:{tag}");
            let ids = &tags
                .unwrap()
                .tags
                .iter()
                .find(|t| t.name == tag)
                .unwrap()
                .ids;
            // A tag with an entry its registry lacks is sent empty.
            for id in [own, vanilla] {
                assert!(
                    ids.iter().any(|n| names[*n as usize].0 == id),
                    "{id} in {tag}: {ids:?}"
                );
            }
        }
    });
}
