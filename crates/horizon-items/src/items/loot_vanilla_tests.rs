//! Both loot engines against a vanilla 26.3 server: `loot_vanilla.json` holds
//! small tables of our own and what `/loot replace block … loot` left in a
//! barrel for three rolls of each in a row, with the world seed 4242.
use super::*;
use crate::random_sequences::RandomSequences;
use horizon_core::nbt::{Tag, parse_snbt};
use horizon_world::loot::{
    LootData, LootLevel, LootPlace, with_native_loot_place,
    world::{LootWorld, set_loot_world},
};

const SEED: i64 = 4242;

/// The stacks as the server lists them, the empty ones left out.
fn saved(stacks: Vec<ItemStack>, items: &Items) -> Vec<Tag> {
    let stacks = stacks.into_iter().filter(|stack| stack.count > 0);
    let saved = stacks.map(|mut stack| {
        crate::item_data::clean_stack(&mut stack, &items.component_defaults);
        let mut fields = vec![
            ("id", Tag::String((&*stack.item).into())),
            ("count", Tag::Int(stack.count as i32)),
        ];
        if let Some(components) = crate::item_data::encode_components(&stack) {
            fields.push(("components", components));
        }
        Tag::compound(fields)
    });
    saved.collect()
}

#[test]
#[ignore = "daily"]
fn both_engines_roll_what_vanilla_rolls() {
    let root = std::path::PathBuf::from(
        std::env::var_os("HORIZON_TEST_RESOURCES")
            .or_else(|| std::env::var_os("HORIZON_RESOURCES"))
            .expect("prepared resources"),
    );
    let fixture: Value = serde_json::from_str(include_str!("loot_vanilla.json")).unwrap();
    let files: Vec<(String, Vec<Vec<u8>>)> = (fixture["data"].as_object().unwrap().iter())
        .map(|(key, file)| (key.clone(), vec![file.to_string().into_bytes()]))
        .collect();
    let overlay = PackOverlay::new(&files);
    let defaults = horizon_world::item_defaults::read(&root).unwrap();
    let mut items = Items::catalog(&root, &overlay, &defaults).unwrap();
    let data = Arc::new(LootData::load(&root, &overlay, &defaults).unwrap());
    items.set_loot_data(data.clone());
    let score = HashMap::from([("#q9".to_owned(), 11)]);
    let storage = parse_snbt("{a:{n:7,f:0.25f},l:[5,6]}").unwrap().0;
    set_loot_world(LootWorld {
        scores: HashMap::from([("q9".to_owned(), score)]),
        storages: HashMap::from([("q9:s".to_owned(), storage)]),
        paths: Some(LOOT_PATHS),
        ..Default::default()
    });
    let place = LootPlace {
        level: Some(LootLevel {
            dimension: "minecraft:overworld".into(),
            day_time: 6000,
            ..Default::default()
        }),
        attributes: vec![(
            "minecraft:gameplay/water_evaporates".to_owned(),
            false.into(),
        )],
        ..Default::default()
    };
    let mut wrong = Vec::new();
    with_native_loot_place(place, || {
        let (mut chests, mut commands) = (RandomSequences::default(), RandomSequences::default());
        for (table, rolls) in fixture["rolls"].as_object().unwrap() {
            for (n, expected) in rolls.as_array().unwrap().iter().enumerate() {
                let Ok((Tag::List(expected), _)) = parse_snbt(expected.as_str().unwrap()) else {
                    panic!("{table} {n}: {expected}");
                };
                let random = chests.get(table, SEED);
                let chest = data.roll(table, random, 0., None, None);
                let chest = saved(chest.iter().map(stack_of).collect(), &items);
                let command = items.loot_table(table, false, None, commands.get(table, SEED));
                for (engine, got) in [("chests", chest), ("commands", saved(command, &items))] {
                    if got != expected {
                        let at = got.iter().zip(&expected).take_while(|(a, b)| a == b);
                        let at = at.count();
                        wrong.push(format!(
                            "{table} roll {n}, {engine}, stack {at} of {}/{}:\n  got  {}\n  want {}",
                            got.len(),
                            expected.len(),
                            got.get(at).map_or_else(String::new, crate::item_data::canon_tag),
                            expected.get(at).map_or_else(String::new, crate::item_data::canon_tag),
                        ));
                    }
                }
            }
        }
    });
    set_loot_world(LootWorld::default());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `set_random_potion` draws from the potions in registration order.
#[test]
fn the_loot_potions_are_the_registrys() {
    let ids: Vec<&str> = horizon_client_core::potions::POTIONS
        .iter()
        .map(|potion| potion.id)
        .collect();
    assert_eq!(functions::POTIONS.as_slice(), ids);
}
