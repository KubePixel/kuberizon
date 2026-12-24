//! `StructureTemplate.placeInWorld`: a placed block's entity loads the template's whole data
//! (`BlockEntity.loadWithComponents`), the parts no inventory holds included.
use super::Game;
use horizon_client::chunk::Chunk;
use horizon_core::nbt::{Tag, parse_snbt};

fn say(game: &mut Game<'_>, command: &str) -> (bool, String) {
    game.chat_capture = Some(Vec::new());
    let ok = game.as_console(|game| game.run_command(command));
    let said = game.chat_capture.take().unwrap_or_default();
    (
        ok,
        said.iter().map(horizon_client::text::Text::plain).collect(),
    )
}

#[test]
#[ignore = "daily"]
fn a_placed_template_keeps_its_block_entity_data() {
    crate::game::native_entity_refs::tests::with_game(|game| {
        game.options.dedicated = Some(Vec::new());
        game.world_root =
            std::env::temp_dir().join(format!("horizon-place-data-{}", std::process::id()));
        let blocks = [
            (
                "dispenser",
                r#"{id:"minecraft:dispenser",CustomName:"Hello",lock:{items:"minecraft:stick"},
                LootTable:"minecraft:chests/simple_dungeon",LootTableSeed:5L}"#,
            ),
            (
                "decorated_pot",
                r#"{id:"minecraft:decorated_pot",LootTable:"minecraft:pots/trial_chambers/corridor",
                LootTableSeed:6L,sherds:{front:{id:"minecraft:arms_up_pottery_sherd"}}}"#,
            ),
            // The template's id says another type: the block makes its own.
            (
                "suspicious_sand",
                r#"{id:"minecraft:chest",LootTable:"minecraft:archaeology/desert_well",LootTableSeed:7L}"#,
            ),
            (
                "comparator",
                r#"{id:"minecraft:comparator",OutputSignal:9}"#,
            ),
        ];
        let palette: Vec<Tag> = (blocks.iter())
            .map(|(name, _)| {
                Tag::compound([(
                    "Name",
                    Tag::String(format!("minecraft:{name}").as_str().into()),
                )])
            })
            .collect();
        let placed: Vec<Tag> = (0..blocks.len())
            .map(|i| {
                Tag::compound([
                    ("state", Tag::Int(i as i32)),
                    ("pos", Tag::List([i as i32, 0, 0].map(Tag::Int).into())),
                    ("nbt", parse_snbt(blocks[i].1).unwrap().0),
                ])
            })
            .collect();
        let template = Tag::compound([
            ("DataVersion", Tag::Int(horizon_world::DATA_VERSION)),
            ("size", Tag::List([4, 1, 1].map(Tag::Int).into())),
            ("palette", Tag::List(palette)),
            ("blocks", Tag::List(placed)),
            ("entities", Tag::List(Vec::new())),
        ]);
        let saved = game.world_root.join("generated/test/structures/data.nbt");
        std::fs::create_dir_all(saved.parent().unwrap()).unwrap();
        horizon_client::save::write_dat(&saved, template).unwrap();
        game.build_registries();
        game.install_live_features();
        game.set_allow_commands(true);
        game.world
            .chunks
            .insert((0, 0), std::sync::Arc::new(Chunk::empty(0, 0)));

        // The comparator stands on a block.
        assert!(say(game, "setblock 4 63 1 stone").0);
        let (ok, said) = say(game, "place template test:data 1 64 1 none none 1.0 5");
        let _ = std::fs::remove_dir_all(&game.world_root);
        assert!(ok, "{said}");
        for (x, path, value) in [
            (1, "CustomName", r#""Hello""#),
            (1, "lock", r#"{items: "minecraft:stick"}"#),
            (1, "LootTable", r#""minecraft:chests/simple_dungeon""#),
            // `placeInWorld` seeds a `RandomizableContainer`: new Random(5).nextLong(), twice.
            (1, "LootTableSeed", "-4971030886054769832L"),
            (
                2,
                "LootTable",
                r#""minecraft:pots/trial_chambers/corridor""#,
            ),
            (2, "LootTableSeed", "1628080142987304160L"),
            (2, "sherds.front.id", r#""minecraft:arms_up_pottery_sherd""#),
            (3, "id", r#""minecraft:brushable_block""#),
            (3, "LootTable", r#""minecraft:archaeology/desert_well""#),
            (3, "LootTableSeed", "7L"),
            (4, "OutputSignal", "9"),
        ] {
            let (ok, said) = say(game, &format!("data get block {x} 64 1 {path}"));
            assert!(ok && said.ends_with(value), "{x} {path}: {said}");
        }
    });
}
