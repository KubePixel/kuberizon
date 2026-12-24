//! The real refresh path updates both the active world and worlds parked by dimension.
use super::{Dim, native_entity_refs::tests::with_game};
use horizon_core::LevelKey;
use horizon_world::dimension_type::DimensionFacts;
use std::sync::Arc;

struct RestoreFacts(Vec<(LevelKey, DimensionFacts)>);
impl Drop for RestoreFacts {
    fn drop(&mut self) {
        DimensionFacts::set_levels(std::mem::take(&mut self.0));
    }
}

#[test]
#[ignore = "daily"]
fn infiniburn_refresh_updates_active_and_parked_worlds() {
    with_game(|game| {
        let scratch = tempfile::tempdir().unwrap();
        game.world_root = scratch.path().to_owned();
        let _restore = RestoreFacts(
            Dim::all()
                .into_iter()
                .map(|dim| {
                    let key = LevelKey::parse(dim.id()).unwrap();
                    (key, DimensionFacts::of_level(key).clone())
                })
                .collect(),
        );
        let mut active = DimensionFacts::overworld().clone();
        active.id = "mymod:active_type".into();
        active.infiniburn = "#mymod:eternal_flame".into();
        let mut parked = DimensionFacts::vanilla("minecraft:the_nether")
            .unwrap()
            .clone();
        parked.id = "mymod:parked_type".into();
        parked.infiniburn = "#mymod:eternal_flame".into();
        DimensionFacts::set_levels(vec![
            (LevelKey::OVERWORLD, active),
            (LevelKey::NETHER, parked),
        ]);
        game.enter_level(Dim::Nether).unwrap();
        game.enter_level(Dim::Overworld).unwrap();
        assert_eq!(game.dimension_type().id, "mymod:active_type");
        assert_eq!(game.dimension_type_of(Dim::Nether).id, "mymod:parked_type");

        game.server_items = Some(Arc::new(game.items().clone()));
        let netherrack = game
            .res
            .behaviours()
            .table
            .block_by_name("minecraft:netherrack")
            .unwrap();
        let stone = game
            .res
            .behaviours()
            .table
            .block_by_name("minecraft:stone")
            .unwrap();
        for (member, has_netherrack, has_stone) in [
            ("minecraft:netherrack", true, false),
            ("minecraft:stone", false, true),
        ] {
            Arc::make_mut(game.server_items.as_mut().unwrap())
                .block_tags
                .insert(
                    "mymod:eternal_flame".into(),
                    [member.to_owned()].into_iter().collect(),
                );
            game.refresh_infiniburn();
            let parked_world = &game.levels.parked.get(&Dim::Nether).unwrap().world;
            for world in [&game.world, parked_world] {
                let set = world.infiniburn.as_deref().expect("resolved level tag");
                assert_eq!(
                    set.contains(netherrack),
                    has_netherrack,
                    "tag holding {member}"
                );
                assert_eq!(set.contains(stone), has_stone, "tag holding {member}");
            }
        }
    });
}

/// A pack's `data/minecraft/tags/block` file reaches the shared behaviour tables, and leaves
/// them with the world.
#[test]
#[ignore = "daily"]
fn a_world_packs_addition_to_a_vanilla_block_tag_reaches_the_block_behaviours() {
    with_game(|game| {
        let blocks = &game.res.behaviours().table;
        let base = &game.res.items().block_tags;
        // The two loaders agree before any pack, so installing the base changes nothing.
        for (tag, members) in base {
            let Some(set) = game.res.behaviours().tag(tag) else {
                continue;
            };
            for id in 0..blocks.block_count() {
                let block = horizon_world::level::BlockId(id as _);
                assert_eq!(
                    set.contains(block),
                    members.contains(&*blocks.info(block).name),
                    "{tag} {}",
                    blocks.info(block).name
                );
            }
        }

        let scratch = tempfile::tempdir().unwrap();
        let world = scratch.path();
        let tags = world.join("datapacks/soil/data/minecraft/tags/block");
        std::fs::create_dir_all(&tags).unwrap();
        std::fs::write(
            world.join("datapacks/soil/pack.mcmeta"),
            r#"{"pack":{"description":"fixture"}}"#,
        )
        .unwrap();
        std::fs::write(
            tags.join("supports_vegetation.json"),
            r#"{"values":["minecraft:sponge"]}"#,
        )
        .unwrap();
        std::fs::write(
            world.join("datapacks.json"),
            r#"{"enabled":["file/soil"],"disabled":[]}"#,
        )
        .unwrap();
        game.world_root = world.to_owned();
        let root = game.options.resources.clone();
        let stack = super::functions::pack_stack(
            world,
            &root,
            &horizon_assets::resource_source::ResourceSource::directory(root.clone()),
            &Default::default(),
            false,
            &[],
            &[],
        );
        let holds = |game: &super::Game<'_>, block: &str| {
            let behaviours = game.res.behaviours();
            let block = behaviours.table.block_by_name(block).unwrap();
            behaviours.tags.supports_vegetation.contains(block)
        };
        assert!(!holds(game, "minecraft:sponge"));
        game.open_world_tables(&stack, &root).unwrap();
        game.enter_opened_dim(Dim::Overworld);
        let with_pack = ["minecraft:sponge", "minecraft:grass_block"].map(|b| holds(game, b));
        game.world_tables = None;
        game.refresh_infiniburn();
        assert_eq!(with_pack, [true, true]);
        assert!(
            !holds(game, "minecraft:sponge"),
            "the next world has no pack"
        );
        assert!(holds(game, "minecraft:grass_block"));
    });
}
