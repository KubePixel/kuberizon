#![cfg(test)]
//! `registry_tag_entries` (`Registry.getTagOrEmpty` in its order) and `registry_entry_json` (an
//! entry's fields as its codec encodes them) on a server and on a client: Cycle Paintings walks
//! `#minecraft:placeable` in its order and compares the variants' sizes.
use super::native_entity_refs::tests::{with_client_game, with_game};
use std::sync::Arc;

fn host<'a>(game: &'a super::Game<'_>) -> &'a dyn mod_api::Host {
    game
}
fn id(value: &str) -> mod_api::Identifier {
    mod_api::Identifier::parse(value).unwrap()
}

/// What both sides answer for vanilla's paintings.
fn paintings_read_as_vanilla(game: &super::Game<'_>) {
    let placeable = host(game)
        .registry_tag_entries("minecraft:painting_variant", "minecraft:placeable")
        .unwrap();
    // PaintingVariantTags.PLACEABLE in its own order, not the registry's alphabetical one
    // (which starts with alban), and without the four that are not placeable.
    assert_eq!(
        placeable[..5],
        ["kebab", "aztec", "alban", "aztec2", "bomb"].map(|p| id(&format!("minecraft:{p}")))
    );
    assert!(!placeable.contains(&id("minecraft:earth")));
    let tagged = |name: &str| {
        let entry = host(game)
            .registry_entry("minecraft:painting_variant", name)
            .unwrap();
        host(game).registry_entry_in_tag(&entry, "minecraft:placeable")
    };
    assert_eq!(tagged("minecraft:kebab"), Some(true));
    assert_eq!(tagged("minecraft:earth"), Some(false));
    assert_eq!(
        host(game).registry_tag_entries("minecraft:painting_variant", "minecraft:absent"),
        Some(Vec::new())
    );
    assert_eq!(
        host(game).registry_tag_entries("minecraft:nope", "minecraft:placeable"),
        None
    );
    let size = |name: &str| {
        let json = host(game)
            .registry_entry_json("minecraft:painting_variant", name)
            .unwrap();
        let json: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(json["asset_id"], name);
        (
            json["width"].as_i64().unwrap(),
            json["height"].as_i64().unwrap(),
        )
    };
    // PaintingVariants: kebab 1x1, pointer 4x4, the wither 2x2.
    assert_eq!(size("minecraft:kebab"), (1, 1));
    assert_eq!(size("minecraft:pointer"), (4, 4));
    assert_eq!(size("minecraft:wither"), (2, 2));
    assert_eq!(
        host(game).registry_entry_json("minecraft:painting_variant", "minecraft:nope"),
        None
    );
}

#[test]
#[ignore = "daily"]
fn a_server_reads_a_tag_in_order_and_an_entrys_fields() {
    let _publication = horizon_client::datapack_net::isolate_server_publication();
    let scratch = tempfile::tempdir().unwrap();
    with_game(|game| {
        let mut request = super::world_loading::WorldRequest::new(
            "tag order",
            Some("tag order"),
            Some(1),
            true,
            None,
            Arc::new(horizon_client::gamerules::RuleRegistry::vanilla()),
        )
        .unwrap();
        request.save_root = scratch.path().to_owned();
        game.load_world(request).unwrap();
        paintings_read_as_vanilla(game);
    });
}

#[test]
#[ignore = "daily"]
fn a_client_reads_the_synchronized_tag_in_order_and_its_own_data() {
    let _publication = horizon_client::datapack_net::isolate_server_publication();
    with_client_game(|game| {
        let (client, _server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(client, "Tag order").unwrap();
        let sync = super::lan::sync::sync_data(
            &game.options.resources,
            &game.res.core.item_data,
            &game.pack_files(),
        )
        .unwrap();
        let mut received = sync.dynamic.clone();
        received.add_tags(&sync.tags);
        game.remote.as_mut().unwrap().registries = Arc::new(received);
        paintings_read_as_vanilla(game);
    });
}
