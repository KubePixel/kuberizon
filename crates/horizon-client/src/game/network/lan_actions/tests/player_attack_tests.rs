//! `player_attack`: a mod makes a real player strike, with vanilla's numbers.
use crate::game::{Game, creatures::SpawnSite, native_guest_turn_tests::with_guests};
use horizon_client::{first_person::Hand, items::ItemStack, motion::PlayerMotion};
use horizon_core::geometry::Vec3;
use mod_api::ActionRefused;

fn sword(item: &str, enchantments: &[(&str, u32)]) -> Option<ItemStack> {
    let mut stack = ItemStack::new(item, 1);
    let enchantments = enchantments.iter().map(|&(id, level)| (id.into(), level));
    stack.set_crafting_enchantments(enchantments.collect());
    Some(stack)
}

/// Guest `conn`, on the ground in survival, with a full charge and these stacks in hand.
fn arm(game: &mut Game<'_>, conn: u32, main: Option<ItemStack>, off: Option<ItemStack>) {
    let hub = &mut game.lan.as_mut().unwrap().hub;
    hub.update_guest(conn, |guest| {
        guest.inventory[guest.selected] = main;
        guest.offhand = off;
        guest.load_timeout = 0;
    })
    .unwrap();
    game.as_guest(conn, |g| {
        use horizon_client::command::args::GameMode;
        g.set_game_mode(GameMode::Creative);
        g.set_game_mode(GameMode::Survival);
        g.attack_ticks = 100;
    })
    .unwrap();
}

/// `count` pigs around the guests, who stand at 3, 64, 5: 10 health and no armor each.
fn pigs<const N: usize>(game: &mut Game<'_>) -> [u32; N] {
    std::array::from_fn(|i| {
        let at = [2.0 + i as f64, 64.0, 6.5];
        game.spawn_mob("minecraft:pig", at, true, SpawnSite::Raw)
            .unwrap()
    })
}

fn lost(game: &Game<'_>, id: u32) -> f32 {
    10.0 - game.mobs.iter().find(|m| m.id == id).unwrap().health
}

/// Runs `f` as guest 12's payload handler does: in their turn, with the handler's transaction
/// open.
fn handler<R>(game: &mut Game<'_>, f: impl FnOnce(&mut Game<'_>) -> R) -> R {
    game.as_guest_messaged(12, |g| {
        let seal = g.transaction_open();
        let result = f(g);
        assert_eq!(g.lan_acting, Some(12), "the turn is open again");
        g.transaction_close(&seal, true);
        result
    })
    .unwrap()
}

fn attack(game: &mut Game<'_>, target: u32, hand: Hand) -> Result<bool, ActionRefused> {
    let player = game.player(12).unwrap();
    // The players of this test have no body with their id, so their own turn finds none by it.
    let own = (target == 12).then(|| player.entity());
    let target = own.unwrap_or_else(|| game.entity(target).expect("a target"));
    game.player_attack(player, target, hand)
}

fn wear(game: &Game<'_>) -> (u32, u32) {
    let guest = game.lan.as_ref().unwrap().hub.guest(12).unwrap();
    let wear = |stack: &Option<ItemStack>| stack.as_ref().map_or(0, |s| s.damage as u32);
    (wear(&guest.inventory[guest.selected]), wear(&guest.offhand))
}

/// Several blows in one handler, each done when its call returns: an iron sword's 6, with
/// Sharpness V 9, 20% of the 6 right after a blow (`0.2 + scale² * 0.8`, the enchantment by the
/// scale), and 9 again while a transient +50% is on the 6.
#[test]
#[ignore = "daily"]
fn a_payload_handler_strikes_several_entities_in_a_row() {
    with_guests(|game| {
        let [first, second, third, fourth] = pigs(game);
        arm(
            game,
            12,
            sword("minecraft:iron_sword", &[("minecraft:sharpness", 5)]),
            None,
        );
        let blows = handler(game, |g| {
            let mut blows = Vec::new();
            assert_eq!(attack(g, first, Hand::Main), Ok(true));
            blows.push(lost(g, first));
            // `onAttack` reset the ticker: scale 0.5 / 12.5.
            assert_eq!(attack(g, second, Hand::Main), Ok(true));
            blows.push(lost(g, second));
            let selected = g.selected;
            g.inventory[selected] = sword("minecraft:iron_sword", &[]);
            g.attack_ticks = 100;
            let living = g.living(g.entity(12).unwrap()).unwrap();
            let combo = mod_api::Identifier::parse("test:combo").unwrap();
            let half = mod_api::AttributeModifier::new(
                combo.clone(),
                0.5,
                mod_api::AttributeOperation::AddMultipliedBase,
            );
            let transient = mod_api::ModifierLifetime::Transient;
            assert!(g.living_add_attribute_modifier(
                living,
                "minecraft:attack_damage",
                half,
                transient
            ));
            assert_eq!(attack(g, third, Hand::Main), Ok(true));
            blows.push(lost(g, third));
            g.living_remove_attribute_modifier(living, "minecraft:attack_damage", &combo);
            g.attack_ticks = 100;
            assert_eq!(attack(g, fourth, Hand::Main), Ok(true));
            blows.push(lost(g, fourth));
            blows
        });
        let late = 6.0 * (0.2 + 0.04 * 0.04 * 0.8) + 3.0 * 0.04;
        for (blow, java) in blows.iter().zip([9.0, late, 9.0, 6.0]) {
            assert!((blow - java).abs() < 1e-3, "{blows:?} is not {java}");
        }
        // The new sword struck twice; damage dealt is in tenths, each blow's rounded.
        assert_eq!(wear(game), (2, 0));
        let dealt = game
            .as_guest(12, |g| g.stats.get("custom", "minecraft:damage_dealt"))
            .unwrap();
        assert_eq!(dealt, 90 + (late * 10.0).round() as i32 + 90 + 60);
    });
}

/// `Hand::Off`: the off-hand sword's 6 damage and its wear, not the main sword's 7 and
/// Sharpness V; both stacks are back in their hands and the main sword's modifiers count again.
/// A falling player's blow is critical, 1.5 times.
#[test]
#[ignore = "daily"]
fn the_off_hand_strikes_with_its_own_stack() {
    with_guests(|game| {
        let [first, second, third] = pigs(game);
        let sharp = sword("minecraft:diamond_sword", &[("minecraft:sharpness", 5)]);
        arm(game, 12, sharp, sword("minecraft:iron_sword", &[]));
        let hub = &mut game.lan.as_mut().unwrap().hub;
        hub.update_guest(12, |guest| guest.on_ground = false)
            .unwrap();
        handler(game, |g| {
            assert_eq!(attack(g, first, Hand::Off), Ok(true));
            assert_eq!(lost(g, first), 6.0);
            let held = g.inventory[g.selected].as_ref().unwrap();
            assert_eq!(&*held.item, "minecraft:diamond_sword");
            g.attack_ticks = 100;
            g.player.as_mut().unwrap().fall_distance = 1.0;
            assert_eq!(attack(g, second, Hand::Off), Ok(true));
            assert_eq!(lost(g, second), 9.0);
        });
        assert_eq!(wear(game), (0, 2));
        game.as_guest(12, |g| {
            g.attack_ticks = 100;
            g.player.as_mut().unwrap().fall_distance = 0.0;
        })
        .unwrap();
        assert_eq!(attack(game, third, Hand::Main), Ok(true));
        assert_eq!(lost(game, third), 10.0);
        assert_eq!(wear(game), (1, 2));
    });
}

/// The attacker's turn is closed for the blow: a player victim's Thorns reaches them. A blow
/// that doesn't start says why, and the attacker is not kicked for it.
#[test]
#[ignore = "daily"]
fn a_player_victim_answers_and_a_refusal_says_why() {
    with_guests(|game| {
        arm(game, 12, sword("minecraft:iron_sword", &[]), None);
        arm(game, 13, None, None);
        let mut victim = PlayerMotion::new(game.motion, Vec3::new(3.0, 64.0, 5.0)).unwrap();
        victim.entity_id = 13;
        let hub = &mut game.lan.as_mut().unwrap().hub;
        hub.update_guest(13, |guest| {
            guest.motion = Some(Box::new(victim));
            guest.armor[1] = sword("minecraft:leather_chestplate", &[("minecraft:thorns", 255)]);
        })
        .unwrap();
        arm(game, 13, None, None);
        let health = |game: &Game<'_>, conn| {
            let guest = game.lan.as_ref().unwrap().hub.guest(conn).unwrap();
            guest.motion.as_ref().unwrap().health.health()
        };
        assert_eq!(handler(game, |g| attack(g, 13, Hand::Main)), Ok(true));
        assert!(health(game, 13) < 20.0, "the victim is hurt");
        assert!(health(game, 12) < 20.0, "the thorns prick the attacker");

        let far = game
            .spawn_mob("minecraft:pig", [20.0, 64.0, 5.0], true, SpawnSite::Raw)
            .unwrap();
        let dirt = ItemStack::new("minecraft:dirt", 1);
        let item = game
            .spawn_item(dirt, [3.0, 64.0, 6.0], [0.0; 3], 40)
            .unwrap();
        handler(game, |g| {
            use ActionRefused::{Busy, InvalidTarget, OutOfReach};
            assert_eq!(attack(g, far, Hand::Main), Err(OutOfReach));
            assert_eq!(attack(g, 12, Hand::Main), Err(InvalidTarget));
            assert_eq!(attack(g, item, Hand::Main), Err(InvalidTarget));
            let (other, far) = (g.player(13).unwrap(), g.entity(far).unwrap());
            assert_eq!(g.player_attack(other, far, Hand::Main), Err(Busy));
        });
        let guest = game.lan.as_ref().unwrap().hub.guest(12).unwrap();
        assert!(guest.left_reason.is_empty(), "not kicked");
    });
}

/// A dragon part's id hits that part, whatever part stands nearer: a wing takes a quarter of the
/// 6 and 1 more (`EnderDragon.hurt`), and the head right after the rest of its full 6.
#[test]
#[ignore = "daily"]
fn a_dragon_part_is_hit_as_that_part() {
    with_guests(|game| {
        arm(game, 12, sword("minecraft:iron_sword", &[]), None);
        game.dragon.discard();
        let dragon = game
            .spawn_dragon_spawned([3.0, 64.0, 5.0], SpawnSite::Plain)
            .unwrap();
        let full = game.dragon.as_ref().unwrap().health;
        let reach = |game: &mut Game<'_>, part: u32| {
            let (_, area) = game.dragon_part(part).unwrap();
            let at = area.min_position();
            let hub = &mut game.lan.as_mut().unwrap().hub;
            hub.update_guest(12, |guest| guest.position = [at.x, at.y, at.z])
                .unwrap();
        };
        let (head, wing) = (dragon + 1, dragon + 7);
        reach(game, wing);
        assert_eq!(handler(game, |g| attack(g, wing, Hand::Main)), Ok(true));
        assert_eq!(full - game.dragon.as_ref().unwrap().health, 2.5);
        reach(game, head);
        game.as_guest(12, |g| g.attack_ticks = 100).unwrap();
        assert_eq!(handler(game, |g| attack(g, head, Hand::Main)), Ok(true));
        assert_eq!(full - game.dragon.as_ref().unwrap().health, 6.0);
    });
}
