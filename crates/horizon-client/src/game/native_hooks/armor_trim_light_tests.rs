#![cfg(test)]
//! `armor_trim_light`: a mod lights the trims of what a player, a mob and an armour stand wear.
use horizon_client::{items::ItemStack, mobs::render::FULL_BRIGHT};
use mod_api::{ArmorTrimLightEvent, ClientHost, Hooks};

/// Lights a golden trim's piece by its item: a chestplate's full bright, leggings' as they are.
struct Lamps;
#[mod_api::__subscriptions]
impl Hooks for Lamps {
    fn armor_trim_light(&self, _: &dyn ClientHost, event: &mut ArmorTrimLightEvent<'_>) {
        assert_eq!(*event.light, None, "the wearer's");
        if event.stack.item() == mod_api::__private::item_key("minecraft:iron_chestplate").unwrap()
        {
            *event.light = Some(0xF0F0);
        }
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_lights_the_trims_of_a_player_and_a_mob() {
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("lamps", Box::new(Lamps))].into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_game(|game| {
            for kind in ["humanoid", "humanoid_leggings"] {
                // The slot `prepare_trims` gives a trim once something wears it.
                let sprite = format!(
                    "horizon/trim/minecraft:trims/entity/{kind}/coast/minecraft:trim/gold"
                );
                let rect = horizon_client::hud::Rect {
                    u0: 0.0,
                    v0: 0.0,
                    u1: 0.5,
                    v1: 0.5,
                    w: 64,
                    h: 32,
                };
                let own = format!("entity/equipment/{kind}/iron");
                // A stand without its own picture draws nothing.
                for name in [sprite, own, "entity/armorstand/armorstand".to_owned()] {
                    game.gui.atlas.sprites.insert(name.as_str().into(), rect);
                }
            }
            let trimmed = |item: &str| {
                let mut stack = ItemStack::new(item, 1);
                stack.data_mut().trim = Some(("minecraft:gold".into(), "minecraft:coast".into()));
                stack
            };
            let (chest, legs) = (
                trimmed("minecraft:iron_chestplate"),
                trimmed("minecraft:iron_leggings"),
            );
            // Head to feet: each piece's own layer, then its trim.
            let armor = [None, Some(chest.clone()), Some(legs.clone()), None];
            let lights: Vec<_> = game.stack_armor_layers(&armor).iter().map(|l| l.4).collect();
            assert_eq!(lights, [None, Some(FULL_BRIGHT), None, None]);

            let kind = game.res.mob_types().get("minecraft:zombie").unwrap().clone();
            let mut zombie = horizon_client::mobs::Mob::new(5, kind, Default::default(), 0.0);
            use horizon_items::equipment::{CHEST, HEAD, LEGS};
            zombie.extra.equipment.set(CHEST, Some(chest.clone()));
            zombie.extra.equipment.set(LEGS, Some(legs));
            zombie.extra.equipment.set(HEAD, Some(ItemStack::new("minecraft:iron_helmet", 1)));
            let worn = game.mob_armor_layers(&zombie);
            let lights = worn.armor.each_ref().map(|p| p.as_ref().and_then(|p| p.trim_light));
            assert_eq!(lights, [None, Some(FULL_BRIGHT), None, None]);

            // An armour stand's: with the trim lit, only its layer is full bright.
            let lit = |stack: ItemStack| {
                let mut out = Vec::new();
                game.dark_stand_wearing(stack, &mut out);
                out.iter().filter(|v| v.light == FULL_BRIGHT).count()
            };
            assert!(lit(chest) > 0);
            assert_eq!(lit(ItemStack::new("minecraft:iron_chestplate", 1)), 0);
        });
    });
}
