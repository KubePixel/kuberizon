//! `entity_load_data`: a mod reads and rewrites an entity's saved record before it loads.
#![cfg(test)]
use crate::game::native_entity_refs::tests::with_game;
use horizon_core::nbt::Tag;
use mod_api::{EntityLoadDataEvent, Hooks, ModEntry, ServerHost};

/// Takes the key an older build of the mod saved in the record and makes it the orb's value.
struct Migrate;
#[mod_api::__subscriptions]
impl Hooks for Migrate {
    fn entity_load_data(&self, _: &mut dyn ServerHost, event: &mut EntityLoadDataEvent<'_>) {
        assert_eq!(event.dimension, "minecraft:overworld");
        if event.kind != "minecraft:experience_orb" {
            return;
        }
        if let Some(mod_api::Tag::Int(points)) = event.nbt.remove(&"oldmod_points".into()) {
            event
                .nbt
                .insert("Value".into(), mod_api::Tag::Short(points as i16));
        }
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_rewrites_an_entitys_saved_record_before_it_loads() {
    let mods = vec![ModEntry::new("migrate", Box::new(Migrate))].into();
    mod_platform::testing::with_mods(mods, || {
        with_game(|game| {
            let tag = Tag::compound([
                ("id", Tag::String("minecraft:experience_orb".into())),
                (
                    "Pos",
                    Tag::List(
                        [0.5f64, 64.0, 0.5]
                            .map(|v| Tag::Double(v.to_bits()))
                            .to_vec(),
                    ),
                ),
                ("UUID", Tag::IntArray(vec![1, 2, 3, 4])),
                ("Health", Tag::Short(5)),
                ("Value", Tag::Short(3)),
                ("Count", Tag::Int(1)),
                ("oldmod_points", Tag::Int(77)),
            ]);
            game.orbs.clear();
            game.spawn_loaded_entity((0, 0), tag, None);
            assert_eq!(game.orbs.last().map(|o| o.value), Some(77));
            // The record kept for the next save lost the key too.
            let kept = game
                .persist_anon("minecraft:experience_orb", game.orbs[0].position)
                .expect("the loaded orb's record");
            assert_eq!(kept.get("Value"), Some(&Tag::Short(77)));
            assert!(kept.get("oldmod_points").is_none());
        })
    });
}
