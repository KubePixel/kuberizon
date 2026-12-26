use crate::game::native_entity_refs::tests::with_game;

#[test]
#[ignore = "daily"]
fn biome_tag_forwarder_distinguishes_unknown_tags_from_unknown_biomes() {
    with_game(|game| {
        game.install_live_features();
        let level = game.level(game.dim.id()).unwrap();
        assert_eq!(
            game.level_biome_in_tag(level, "minecraft:plains", "carry:undefined"),
            Some(false)
        );
        assert_eq!(
            game.level_biome_in_tag(level, "carry:undefined", "carry:undefined"),
            None
        );
        assert_eq!(
            game.level_biome_in_tag(level, "minecraft:forest", "minecraft:is_forest"),
            Some(true)
        );
        assert_eq!(
            game.level_biome_in_tag(level, "minecraft:forest", "#minecraft:is_forest"),
            Some(true)
        );
        // Every tag, each of which says it holds the biome.
        let tags = game.level_biome_tags(level, "minecraft:forest").unwrap();
        assert!(tags.contains(&"minecraft:is_forest".to_owned()), "{tags:?}");
        assert!(!tags.contains(&"minecraft:is_ocean".to_owned()), "{tags:?}");
        assert!(tags.is_sorted());
        assert!(
            tags.iter()
                .all(|tag| game.level_biome_in_tag(level, "minecraft:forest", tag) == Some(true))
        );
        assert_eq!(game.level_biome_tags(level, "carry:undefined"), None);
    });
}
