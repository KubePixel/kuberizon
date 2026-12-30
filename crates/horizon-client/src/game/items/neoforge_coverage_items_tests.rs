#![cfg(test)]
//! Behaviour tests for the item, station and crafting hooks that had none (the package
//! `docs/design/mod-api/test-packages/items.md`): a test mod listens through the real route, the
//! engine runs its own code path, and each test asserts what the engine did with the answer.
use super::Game;
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::{
    brewing::BrewingStand,
    chunk::Chunk,
    containers::{BlockEntity, Crafter, Furnace, FurnaceKind},
    items::ItemStack,
};
use mod_api::{Flow, Hooks, ServerHost};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// What the probe heard, one line per call.
type Heard = Arc<Mutex<Vec<String>>>;

/// Runs `test` in a game whose only mod is `hooks`.
fn with_probe(hooks: impl Hooks + 'static, test: impl FnOnce(&mut Game<'_>)) {
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("coverage", Box::new(hooks))].into();
    mod_platform::testing::with_mods(mods, || with_game(test));
}

fn empty_chunk(game: &mut Game<'_>) {
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
}

fn put_block(game: &mut Game<'_>, pos: (i32, i32, i32), state: &str) {
    let id = game.pack.assets.registry.default_state(state).unwrap();
    game.world.set(pos.0, pos.1, pos.2, id).unwrap();
}

/// Lines for the station hooks of this package.
struct StationProbe {
    heard: Heard,
    /// Cancels `hopper_pickup_item` for this item.
    refuse: Option<&'static str>,
}
impl StationProbe {
    fn new(heard: &Heard) -> Self {
        Self {
            heard: heard.clone(),
            refuse: None,
        }
    }
    fn say(&self, line: String) {
        self.heard.lock().unwrap().push(line);
    }
}
#[mod_api::__subscriptions]
impl Hooks for StationProbe {
    fn brewing_start(&self, _: &mut dyn ServerHost, event: &mut mod_api::BrewingStartEvent<'_>) {
        self.say(format!(
            "brewing_start {:?} {}",
            event.pos, event.ingredient
        ));
    }
    fn brewing_fuel(&self, _: &mut dyn ServerHost, event: &mut mod_api::BrewingFuelEvent<'_>) {
        self.say(format!("brewing_fuel {:?} {}", event.pos, event.fuel));
    }
    fn brewing_complete(&self, _: &mut dyn ServerHost, event: &mut mod_api::BrewingCompleteEvent) {
        self.say(format!("brewing_complete {:?}", event.pos));
    }
    fn compost_item(&self, _: &mut dyn ServerHost, event: &mut mod_api::CompostItemEvent<'_>) {
        self.say(format!("compost_item {:?} {}", event.pos, event.item));
    }
    fn composter_fill(&self, _: &mut dyn ServerHost, event: &mut mod_api::ComposterFillEvent<'_>) {
        let level = event.level.dimension_id();
        self.say(format!(
            "composter_fill {level} {:?} {}",
            event.pos, event.item
        ));
    }
    fn crafter_craft(&self, _: &mut dyn ServerHost, event: &mut mod_api::CrafterCraftEvent<'_>) {
        self.say(format!("crafter_craft {:?} {}", event.pos, event.recipe));
    }
    fn furnace_start_smelt(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::FurnaceStartSmeltEvent<'_>,
    ) {
        self.say(format!(
            "furnace_start_smelt {:?} {}",
            event.pos, event.item
        ));
    }
    fn furnace_smelt(&self, _: &mut dyn ServerHost, event: &mut mod_api::FurnaceSmeltEvent<'_>) {
        self.say(format!(
            "furnace_smelt {:?} {} {}",
            event.pos, event.item, event.result
        ));
    }
    fn hopper_pickup_item(
        &self,
        _: &dyn mod_api::LevelHost,
        event: &mut mod_api::HopperPickupItemEvent<'_>,
    ) -> Flow {
        self.say(format!(
            "hopper_pickup_item {} {} {}",
            event.pos.x, event.item, event.count
        ));
        if self.refuse == Some(event.item) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

// ------------------------------------------------------------------ brewing_start, brewing_fuel, brewing_complete

const STAND: (i32, i32, i32) = (8, 64, 8);

/// A stand at `STAND` with `items` (three bottles, ingredient, fuel) and `fuel` uses left.
fn brewing_stand(game: &mut Game<'_>, items: [Option<ItemStack>; 5], fuel: i32, brew_time: i32) {
    let ingredient = items[3]
        .as_ref()
        .filter(|_| brew_time > 0)
        .map(|s| s.item.clone());
    empty_chunk(game);
    put_block(game, STAND, "minecraft:brewing_stand");
    game.world.block_entities.insert(
        STAND,
        BlockEntity::Brewing(Box::new(BrewingStand {
            items,
            brew_time,
            total_brew_time: 400,
            fuel,
            total_fuel: 20,
            speed: 1.0,
            ingredient,
            last_bottles: Some([true, false, false]),
        })),
    );
}

fn stand(game: &Game<'_>) -> BrewingStand {
    let Some(BlockEntity::Brewing(b)) = game.world.block_entities.get(&STAND) else {
        panic!("no stand");
    };
    (**b).clone()
}

fn water_bottle() -> ItemStack {
    ItemStack::new("minecraft:potion", 1).with_potion("minecraft:water")
}

/// A stand with no fuel burns its blaze powder when an ingredient is waiting and starts the
/// brew right after: the start hook hears the ingredient, the stand holds a full timer and one
/// fuel use less than the powder gave, and the powder is spent.
#[test]
#[ignore = "daily"]
fn a_stand_beginning_a_brew_tells_a_listener_the_ingredient() {
    let heard: Heard = Default::default();
    let mut brewing = None;
    with_probe(StationProbe::new(&heard), |game| {
        brewing_stand(
            game,
            [
                Some(water_bottle()),
                None,
                None,
                Some(ItemStack::new("minecraft:nether_wart", 1)),
                Some(ItemStack::new("minecraft:blaze_powder", 1)),
            ],
            0,
            0,
        );
        game.tick_brewing_stand(STAND).unwrap();
        brewing = Some(stand(game));
    });
    let b = brewing.unwrap();
    assert_eq!((b.brew_time, b.fuel), (400, 19));
    assert_eq!(b.ingredient.as_deref(), Some("minecraft:nether_wart"));
    assert!(b.items[4].is_none(), "the powder was burnt");
    assert_eq!(
        *heard.lock().unwrap(),
        [
            "brewing_fuel [8, 64, 8] minecraft:blaze_powder",
            "brewing_start [8, 64, 8] minecraft:nether_wart"
        ]
    );
}

/// With nothing to brew the stand still burns its powder (the fuel hook), but no brew starts:
/// the start hook stays silent and the timer stays at zero.
#[test]
#[ignore = "daily"]
fn a_stand_burning_powder_with_nothing_to_brew_reports_the_fuel_only() {
    let heard: Heard = Default::default();
    let mut brewing = None;
    with_probe(StationProbe::new(&heard), |game| {
        brewing_stand(
            game,
            [
                Some(water_bottle()),
                None,
                None,
                None,
                Some(ItemStack::new("minecraft:blaze_powder", 2)),
            ],
            0,
            0,
        );
        game.tick_brewing_stand(STAND).unwrap();
        brewing = Some(stand(game));
    });
    let b = brewing.unwrap();
    assert_eq!((b.brew_time, b.fuel), (0, 20));
    assert_eq!(b.items[4].as_ref().map(|s| s.count), Some(1));
    assert_eq!(
        *heard.lock().unwrap(),
        ["brewing_fuel [8, 64, 8] minecraft:blaze_powder"]
    );
}

/// The tick that finishes a brew turns the awkward potion into a splash one and tells the
/// listener once; a tick that only advances the timer tells it nothing.
#[test]
#[ignore = "daily"]
fn a_stand_finishing_a_brew_is_reported_once_with_the_bottles_changed() {
    let heard: Heard = Default::default();
    let mut result = String::new();
    with_probe(StationProbe::new(&heard), |game| {
        brewing_stand(
            game,
            [
                Some(ItemStack::new("minecraft:potion", 1).with_potion("minecraft:awkward")),
                None,
                None,
                Some(ItemStack::new("minecraft:gunpowder", 1)),
                None,
            ],
            5,
            3,
        );
        game.tick_brewing_stand(STAND).unwrap();
        assert!(heard.lock().unwrap().is_empty(), "two ticks still to go");
        game.tick_brewing_stand(STAND).unwrap();
        game.tick_brewing_stand(STAND).unwrap();
        result = stand(game).items[0].as_ref().unwrap().item.to_string();
    });
    assert_eq!(result, "minecraft:splash_potion");
    assert_eq!(
        *heard.lock().unwrap(),
        ["brewing_complete [8, 64, 8]"],
        "once, at the tick that brewed"
    );
}

// ------------------------------------------------------------------ furnace_start_smelt, furnace_smelt

const FURNACE: (i32, i32, i32) = (8, 64, 8);

fn furnace(game: &mut Game<'_>, items: [Option<ItemStack>; 3], lit: i32, timer: i32) {
    empty_chunk(game);
    put_block(game, FURNACE, "minecraft:furnace");
    game.world.block_entities.insert(
        FURNACE,
        BlockEntity::Furnace(Furnace {
            kind: FurnaceKind::Furnace,
            items,
            lit_remaining: lit,
            lit_total: 1600,
            cooking_timer: timer,
            cooking_total: 200,
            speed: 1.0,
            recipes_used: HashMap::new(),
        }),
    );
}

fn furnace_of(game: &Game<'_>) -> Furnace {
    let Some(BlockEntity::Furnace(f)) = game.world.block_entities.get(&FURNACE) else {
        panic!("no furnace");
    };
    f.clone()
}

/// A lit furnace with smeltable input starts its cooking timer on the first tick: the start hook
/// hears the input and the timer is running; an input with no recipe starts nothing and says
/// nothing.
#[test]
#[ignore = "daily"]
fn a_furnace_starting_to_cook_tells_a_listener_the_input() {
    let heard: Heard = Default::default();
    let mut timers = (0, 0);
    with_probe(StationProbe::new(&heard), |game| {
        furnace(
            game,
            [
                Some(ItemStack::new("minecraft:raw_iron", 1)),
                Some(ItemStack::new("minecraft:coal", 1)),
                None,
            ],
            0,
            0,
        );
        game.tick_furnace(FURNACE).unwrap();
        timers.0 = furnace_of(game).cooking_timer;
        // Dirt cannot be smelted: the coal burns, nothing cooks.
        furnace(
            game,
            [
                Some(ItemStack::new("minecraft:dirt", 1)),
                Some(ItemStack::new("minecraft:coal", 1)),
                None,
            ],
            5,
            0,
        );
        game.tick_furnace(FURNACE).unwrap();
        timers.1 = furnace_of(game).cooking_timer;
    });
    assert_eq!(timers, (1, 0));
    assert_eq!(
        *heard.lock().unwrap(),
        ["furnace_start_smelt [8, 64, 8] minecraft:raw_iron"]
    );
}

/// The tick that finishes a smelt puts the result in the output and the listener hears the item
/// and the result the engine made.
#[test]
#[ignore = "daily"]
fn a_furnace_finishing_a_smelt_tells_a_listener_the_input_and_the_result() {
    let heard: Heard = Default::default();
    let mut after = None;
    with_probe(StationProbe::new(&heard), |game| {
        furnace(
            game,
            [
                Some(ItemStack::new("minecraft:raw_iron", 1)),
                Some(ItemStack::new("minecraft:coal", 1)),
                None,
            ],
            5,
            199,
        );
        game.tick_furnace(FURNACE).unwrap();
        after = Some(furnace_of(game));
    });
    let f = after.unwrap();
    assert_eq!(
        f.items[2].as_ref().map(|s| (&*s.item, s.count)),
        Some(("minecraft:iron_ingot", 1))
    );
    assert!(f.items[0].is_none(), "the input was used up");
    assert_eq!(
        *heard.lock().unwrap(),
        ["furnace_smelt [8, 64, 8] minecraft:raw_iron minecraft:iron_ingot"]
    );
}

// ------------------------------------------------------------------ compost_item

/// A player putting a compostable item into a composter: the listener hears the item, the hand
/// gave one up. An item the composter does not take reaches no listener and stays in the hand.
#[test]
#[ignore = "daily"]
fn adding_an_item_to_a_composter_is_reported_and_spends_it() {
    let heard: Heard = Default::default();
    let mut counts = (0, 0);
    let mut taken = (false, false);
    with_probe(StationProbe::new(&heard), |game| {
        empty_chunk(game);
        put_block(game, (5, 64, 5), "minecraft:composter");
        *game.held_mut() = Some(ItemStack::new("minecraft:wheat_seeds", 3));
        let held = game.held().cloned();
        taken.0 = game.use_composter([5, 64, 5], held.as_ref());
        counts.0 = game.held().map_or(0, |s| s.count);
        *game.held_mut() = Some(ItemStack::new("minecraft:stick", 3));
        let held = game.held().cloned();
        taken.1 = game.use_composter([5, 64, 5], held.as_ref());
        counts.1 = game.held().map_or(0, |s| s.count);
    });
    assert_eq!(taken, (true, false));
    assert_eq!(counts, (2, 3));
    assert_eq!(
        *heard.lock().unwrap(),
        [
            "composter_fill minecraft:overworld [5, 64, 5] minecraft:wheat_seeds",
            "compost_item [5, 64, 5] minecraft:wheat_seeds"
        ]
    );
}

/// A composter filled by a hopper above it, by a machine through its item port and by a farmer:
/// each item is told, and a farmer keeps ten of a kind.
#[test]
#[ignore = "daily"]
fn every_item_put_into_a_composter_is_told_whoever_puts_it() {
    use horizon_client::mobs::{Mob, villager};
    let heard: Heard = Default::default();
    with_probe(StationProbe::new(&heard), |game| {
        empty_chunk(game);
        let told = |item: &str| format!("composter_fill minecraft:overworld [5, 64, 5] {item}");
        let filled = |game: &mut Game<'_>, put: &dyn Fn(&mut Game<'_>)| {
            put_block(game, (5, 64, 5), "minecraft:composter");
            put(game);
            std::mem::take(&mut *heard.lock().unwrap())
        };
        let kelp = ItemStack::new("minecraft:kelp", 2);
        let hopper = filled(game, &|game| {
            let left = game.composter_container_insert([5, 64, 5], kelp.clone(), true);
            assert_eq!(left.map(|s| s.count), Some(1));
            // From the side nothing goes in.
            let left = game.composter_container_insert([5, 64, 5], kelp.clone(), false);
            assert_eq!(left.map(|s| s.count), Some(2));
        });
        assert_eq!(hopper, [told("minecraft:kelp")]);
        let port = filled(game, &|game| {
            assert!(game.composter_capability_insert([5, 64, 5], &kelp));
        });
        assert_eq!(port, [told("minecraft:kelp")]);
        let kind = game.res.mob_types()["minecraft:villager"].clone();
        let at = horizon_core::geometry::Vec3::new(5.5, 64.0, 4.5);
        let mut farmer = Mob::new(77, kind, at, 0.0);
        villager::ext_mut(&mut farmer).inventory =
            vec![ItemStack::new("minecraft:beetroot_seeds", 12)];
        game.mobs.push(farmer);
        let mob = game.mobs.len() - 1;
        let worked = filled(game, &|game| game.villager_compost_items(mob, [5, 64, 5]));
        assert_eq!(worked, vec![told("minecraft:beetroot_seeds"); 2]);
        assert_eq!(
            villager::ext(&game.mobs[mob]).unwrap().inventory[0].count,
            10
        );
    });
}

// ------------------------------------------------------------------ crafter_craft

/// A crafter fed a stick recipe: the listener hears the recipe, the sticks came out of the
/// front and one of each input was used. A grid that matches nothing tells no one.
#[test]
#[ignore = "daily"]
fn a_crafter_completing_a_recipe_tells_a_listener_which() {
    let heard: Heard = Default::default();
    let mut result = None;
    with_probe(StationProbe::new(&heard), |game| {
        empty_chunk(game);
        let pos = (8, 64, 8);
        let state = game
            .block_state_id("minecraft:crafter[orientation=north_up]")
            .unwrap();
        game.world.set(pos.0, pos.1, pos.2, state).unwrap();
        let mut crafter = Crafter::default();
        crafter.items[0] = Some(ItemStack::new("minecraft:oak_planks", 2));
        crafter.items[3] = Some(ItemStack::new("minecraft:oak_planks", 2));
        game.world
            .block_entities
            .insert(pos, BlockEntity::Crafter(crafter));
        game.dropped.clear();
        game.dispense_from(horizon_core::position::BlockPos::new(8, 64, 8), state)
            .unwrap();
        let out: Vec<_> = game
            .dropped
            .iter()
            .map(|e| (e.stack.item.to_string(), e.stack.count))
            .collect();
        let Some(BlockEntity::Crafter(c)) = game.world.block_entities.get(&pos) else {
            panic!("no crafter");
        };
        result = Some((
            out,
            c.items[0].as_ref().map(|s| s.count),
            c.items[3].as_ref().map(|s| s.count),
        ));
        // A lone dirt fits no recipe.
        let mut crafter = Crafter::default();
        crafter.items[0] = Some(ItemStack::new("minecraft:dirt", 1));
        game.world
            .block_entities
            .insert(pos, BlockEntity::Crafter(crafter));
        game.dropped.clear();
        game.dispense_from(horizon_core::position::BlockPos::new(8, 64, 8), state)
            .unwrap();
        assert!(game.dropped.is_empty());
    });
    assert_eq!(
        result,
        Some((vec![("minecraft:stick".to_string(), 4)], Some(1), Some(1)))
    );
    assert_eq!(
        *heard.lock().unwrap(),
        ["crafter_craft [8, 64, 8] minecraft:stick"]
    );
}

// ------------------------------------------------------------------ hopper_pickup_item

/// A hopper's pickup is asked of the mods: a listener that cancels for one item leaves it on the
/// ground (the hopper stays empty); the other item is taken, and the listener heard both with
/// their counts.
#[test]
#[ignore = "daily"]
fn a_hopper_leaves_an_item_a_mod_refuses_to_let_it_pick_up() {
    let heard: Heard = Default::default();
    let mut result = None;
    let probe = StationProbe {
        heard: heard.clone(),
        refuse: Some("minecraft:stone"),
    };
    with_probe(probe, |game| {
        empty_chunk(game);
        let pos = (8, 64, 8);
        put_block(game, pos, "minecraft:hopper");
        put_block(game, (8, 65, 8), "minecraft:air");
        game.hoppers
            .insert(pos, crate::game::machines::HopperState::default());
        game.world
            .block_entities
            .insert(pos, BlockEntity::Chest(vec![None; 5]));
        for (item, count) in [("minecraft:stone", 3), ("minecraft:diamond", 2)] {
            game.spawn_item(ItemStack::new(item, count), [8.5, 64.9, 8.5], [0.0; 3], 0);
        }
        game.tick_hopper(pos);
        let Some(BlockEntity::Chest(slots)) = game.world.block_entities.get(&pos) else {
            panic!("no hopper");
        };
        let held: Vec<_> = slots
            .iter()
            .flatten()
            .map(|s| (s.item.to_string(), s.count))
            .collect();
        let left: Vec<_> = game
            .dropped
            .iter()
            .map(|e| (e.stack.item.to_string(), e.stack.count))
            .collect();
        result = Some((held, left));
    });
    let (held, left) = result.unwrap();
    assert_eq!(held, [("minecraft:diamond".to_string(), 2)]);
    assert_eq!(left, [("minecraft:stone".to_string(), 3)]);
    let heard = heard.lock().unwrap();
    assert!(heard.contains(&"hopper_pickup_item 8 minecraft:stone 3".to_string()));
    assert!(heard.contains(&"hopper_pickup_item 8 minecraft:diamond 2".to_string()));
}

// ------------------------------------------------------------------ item_crafted, item_smelted

use crate::game::native_guest_turn_tests::with_guests;
use horizon_protocol::packets::play::{self, Serverbound as S};

fn with_guest_probe(hooks: impl Hooks + 'static, test: impl FnOnce(&mut Game<'_>)) {
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("coverage", Box::new(hooks))].into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        with_guests(test);
    });
}

fn guest_click(game: &mut Game<'_>, window: i32, slot: i16) {
    game.lan_guest_packet(
        12,
        S::ContainerClick(play::ContainerClick {
            container: window,
            state: 0,
            slot,
            button: 0,
            input: 0,
            changed: Vec::new(),
            carried: None,
        }),
    );
}

fn guest_state<R>(game: &Game<'_>, f: impl FnOnce(&horizon_client::lan::guest::Guest) -> R) -> R {
    f(game
        .lan
        .as_ref()
        .unwrap()
        .hub
        .guests
        .iter()
        .find(|g| g.conn == 12)
        .unwrap())
}

struct CraftProbe(Heard);
#[mod_api::__subscriptions]
impl Hooks for CraftProbe {
    fn item_crafted(&self, _: &mut dyn ServerHost, event: &mut mod_api::ItemCraftedEvent<'_>) {
        let item = mod_api::__private::item_key_id(event.stack.item()).unwrap();
        let inputs: Vec<_> = event
            .inputs
            .iter()
            .map(|s| {
                s.as_ref().map(|s| {
                    mod_api::__private::item_key_id(s.item())
                        .unwrap()
                        .to_string()
                })
            })
            .collect();
        self.0.lock().unwrap().push(format!(
            "item_crafted {} {} {} x{} {:?}",
            event.player,
            event.recipe,
            item,
            event.stack.count(),
            inputs
        ));
    }
}

struct SmeltProbe(Heard);
#[mod_api::__subscriptions]
impl Hooks for SmeltProbe {
    fn item_smelted(&self, _: &mut dyn ServerHost, event: &mut mod_api::ItemSmeltedEvent<'_>) {
        let stack = event.stack.map(|s| {
            (
                mod_api::__private::item_key_id(s.item())
                    .unwrap()
                    .to_string(),
                s.count(),
            )
        });
        self.0.lock().unwrap().push(format!(
            "item_smelted {} {} {:?} {}",
            event.player, event.player_entity_id, stack, event.amount_removed
        ));
    }
}

/// A guest taking a furnace's result with a click: the output reaches the cursor and the
/// furnace's slot empties, and the listener hears the guest (UUID and network id), the stack
/// that was taken and how many.
#[test]
#[ignore = "daily"]
fn taking_a_furnace_result_tells_a_listener_the_stack_and_count_taken() {
    let heard: Heard = Default::default();
    let mut after = None;
    with_guest_probe(SmeltProbe(heard.clone()), |game| {
        empty_chunk(game);
        let pos = (3, 63, 5);
        put_block(game, pos, "minecraft:furnace");
        game.world.block_entities.insert(
            pos,
            BlockEntity::Furnace(Furnace {
                kind: FurnaceKind::Furnace,
                items: [None, None, Some(ItemStack::new("minecraft:iron_ingot", 3))],
                lit_remaining: 0,
                lit_total: 0,
                cooking_timer: 0,
                cooking_total: 200,
                speed: 1.0,
                recipes_used: HashMap::new(),
            }),
        );
        game.lan_guest_packet(
            12,
            S::UseItemOn(play::UseItemOn {
                hand: 0,
                pos: [3, 63, 5],
                face: 1,
                cursor: [0.5, 1.0, 0.5],
                inside: false,
                world_border: false,
                sequence: 1,
            }),
        );
        let window = guest_state(game, |g| g.menu.as_ref().map(|m| m.window))
            .expect("the furnace window opened");
        guest_click(game, window, 2);
        let left = furnace_of_at(game, pos).items[2].clone();
        after = Some((
            guest_state(game, |g| (g.carried.clone(), g.entity_id)),
            left,
        ));
    });
    let ((carried, entity_id), left) = after.unwrap();
    assert_eq!(carried, Some(ItemStack::new("minecraft:iron_ingot", 3)));
    assert!(left.is_none());
    assert_eq!(
        *heard.lock().unwrap(),
        [format!(
            "item_smelted 12 {entity_id} Some((\"minecraft:iron_ingot\", 3)) 3"
        )]
    );
}

fn furnace_of_at(game: &Game<'_>, pos: (i32, i32, i32)) -> Furnace {
    let Some(BlockEntity::Furnace(f)) = game.world.block_entities.get(&pos) else {
        panic!("no furnace");
    };
    f.clone()
}

/// A guest taking the result of their inventory crafting grid: the take reaches the cursor, the
/// grid pays one log, and the listener hears the guest, the recipe the grid matched, the stack
/// taken and the grid as it was before the take.
#[test]
#[ignore = "daily"]
fn taking_a_crafting_result_tells_a_listener_the_recipe_stack_and_inputs() {
    let heard: Heard = Default::default();
    let mut after = None;
    with_guest_probe(CraftProbe(heard.clone()), |game| {
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.craft_grid[0] = Some(ItemStack::new("minecraft:oak_log", 1))
            })
            .unwrap();
        guest_click(game, 0, 0);
        after = Some(guest_state(game, |g| {
            (g.carried.clone(), g.craft_grid[0].clone())
        }));
    });
    let (carried, grid) = after.unwrap();
    assert_eq!(carried, Some(ItemStack::new("minecraft:oak_planks", 4)));
    assert!(grid.is_none(), "the grid paid its log");
    assert_eq!(
        *heard.lock().unwrap(),
        [
            "item_crafted 12 minecraft:oak_planks minecraft:oak_planks x4 [Some(\"minecraft:oak_log\"), None, None, None]"
        ]
    );
}

// ------------------------------------------------------------------ crafting_recipe_choice

struct ChoiceProbe {
    pick: u32,
    heard: Heard,
}
#[mod_api::__subscriptions]
impl Hooks for ChoiceProbe {
    fn crafting_recipe_choice(
        &self,
        _: &dyn mod_api::LoopContext,
        event: &mut mod_api::CraftingRecipeChoiceEvent<'_>,
    ) {
        self.heard.lock().unwrap().push(format!(
            "choice {:?} player {:?} width {} results {}",
            event.recipes,
            event.player,
            event.width,
            event.results.len()
        ));
        event.choice = self.pick;
    }
}

/// Two recipes that both take one oak log, `a:planks` first in file order.
fn conflicting(game: &Game<'_>) -> horizon_client::crafting::Recipes {
    let named = |name: &str, json: &str| {
        let file = Arc::new(serde_json::from_str::<serde_json::Value>(json).unwrap());
        horizon_client::crafting::ResolvedRecipe {
            name: name.into(),
            resolved: file.clone(),
            file,
        }
    };
    let mut sources = horizon_client::crafting::ResolvedSources::default();
    sources.recipes = vec![
        named(
            "a:planks",
            r#"{"type":"minecraft:crafting_shapeless","ingredients":["minecraft:oak_log"],
                    "result":{"id":"minecraft:oak_planks","count":4}}"#,
        ),
        named(
            "b:sticks",
            r#"{"type":"minecraft:crafting_shapeless","ingredients":["minecraft:oak_log"],
                    "result":{"id":"minecraft:stick","count":8}}"#,
        ),
    ];
    horizon_client::crafting::Recipes::from_resolved(
        &std::env::temp_dir(),
        game.items(),
        &horizon_world::loot::PackOverlay::NONE,
        &sources,
    )
    .unwrap()
}

/// A grid matching two recipes: a mod that answers 1 makes the second recipe, one that answers 0
/// (or none at all) the first, which is what `getRecipeFor` takes; the listener is told the
/// matching recipes in order, who crafts and the grid's width.
#[test]
#[ignore = "daily"]
fn a_mod_picks_which_of_two_matching_recipes_the_grid_makes() {
    crate::game::in_own_process(
        "game::neoforge_coverage_items_tests::a_mod_picks_which_of_two_matching_recipes_the_grid_makes",
        recipe_choice_cases,
    );
}

fn recipe_choice_cases() {
    crate::entry::install_client_hooks();
    for (pick, made) in [(1, "minecraft:stick"), (0, "minecraft:oak_planks")] {
        let heard: Heard = Default::default();
        let mut result = None;
        with_probe(
            ChoiceProbe {
                pick,
                heard: heard.clone(),
            },
            |game| {
                let recipes = conflicting(game);
                let grid = [
                    Some(ItemStack::new("minecraft:oak_log", 1)),
                    None,
                    None,
                    None,
                ];
                result = recipes
                    .find_for(
                        &game.loop_context,
                        horizon_client::crafting::Crafter::player(Some(12)),
                        &grid,
                        2,
                        &|_| None,
                    )
                    .map(|(id, out)| (id.to_owned(), out.item.to_string()));
            },
        );
        let (_, item) = result.unwrap();
        assert_eq!(item, made, "pick {pick}");
        assert_eq!(
            *heard.lock().unwrap(),
            ["choice [\"a:planks\", \"b:sticks\"] player Some(12) width 2 results 2"]
        );
    }
}

// ------------------------------------------------------------------ mouse_button_post

struct MouseProbe {
    heard: Heard,
    cancel_pre: bool,
}
#[mod_api::__subscriptions]
impl Hooks for MouseProbe {
    fn mouse_button_pre(
        &self,
        _: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::MouseButtonPreEvent,
    ) -> Flow {
        self.heard.lock().unwrap().push(format!(
            "pre {} {} {}",
            event.button, event.pressed, event.modifiers
        ));
        if self.cancel_pre {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
    fn mouse_button_post(
        &self,
        _: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::MouseButtonPostEvent,
    ) {
        self.heard.lock().unwrap().push(format!(
            "post {} {} {}",
            event.button, event.pressed, event.modifiers
        ));
    }
}

/// A step of an event loop that is never asked to stop.
struct NoEventLoop;
impl crate::game::event_loop::EventLoopCtl for NoEventLoop {
    fn exit(&self) {}
    fn set_control_flow(&self, _: winit::event_loop::ControlFlow) {}
}

/// The log of a right button press and release the window delivers, with the listener cancelling
/// `mouse_button_pre` or not.
fn clicks(cancel_pre: bool) -> Vec<String> {
    let heard: Heard = Default::default();
    let probe = MouseProbe {
        heard: heard.clone(),
        cancel_pre,
    };
    with_probe(probe, |game| {
        game.options.execution_role = crate::game::execution_role::ExecutionRole::Client;
        game.options.headless = true;
        for state in [
            winit::event::ElementState::Pressed,
            winit::event::ElementState::Released,
        ] {
            game.handle_window_event(
                &NoEventLoop,
                winit::window::WindowId::dummy(),
                winit::event::WindowEvent::MouseInput {
                    device_id: winit::event::DeviceId::dummy(),
                    state,
                    button: winit::event::MouseButton::Right,
                },
                crate::game::input_trace::InputOrigin::User,
            );
        }
    });
    heard.lock().unwrap().clone()
}

/// `InputEvent.MouseButton.Post`: a button the game accepted finishes dispatch and the listener
/// hears it after `mouse_button_pre`, with the same button, state and modifiers, for the press
/// and for the release; a press the pre listener cancelled never reaches the post one.
#[test]
#[ignore = "daily"]
fn a_mouse_button_the_game_handled_is_reported_after_dispatch_and_a_cancelled_one_is_not() {
    assert_eq!(
        clicks(false),
        [
            "pre 1 true 0",
            "post 1 true 0",
            "pre 1 false 0",
            "post 1 false 0"
        ]
    );
    assert_eq!(clicks(true), ["pre 1 true 0", "pre 1 false 0"]);
}

// ------------------------------------------------------------------ use_duration, item_bar

/// What `use_duration` arrived with for bread, and the duration it leaves.
struct Quick(Arc<Mutex<Vec<i32>>>);
#[mod_api::horizon_part]
impl mod_api::ItemPart for Quick {
    fn use_duration(&self, _: &dyn mod_api::Host, event: &mut mod_api::UseDurationEvent<'_>) {
        self.0.lock().unwrap().push(event.duration);
        event.duration = 8;
    }
}
/// Hides a sword's bar, turns a pickaxe's bar green and full.
struct Bars;
#[mod_api::horizon_part]
impl mod_api::ItemPart for Bars {
    fn item_bar(&self, _: &dyn mod_api::ClientHost, event: &mut mod_api::ItemBarEvent<'_>) {
        if mod_api::__private::item_key_id(event.stack.item()) == Some("minecraft:diamond_sword") {
            *event.bar = None;
        } else {
            *event.bar = Some((13, 0x0000_ff00));
        }
    }
}
struct PartsMod {
    seen: Arc<Mutex<Vec<i32>>>,
}
#[mod_api::__subscriptions]
impl Hooks for PartsMod {
    fn register(&self, r: &mut dyn mod_api::Registrar, _: &mod_api::RegistrationContext) {
        let bread = r.item_key("minecraft:bread");
        r.item_part(bread, Quick(self.seen.clone()));
        for item in ["minecraft:diamond_sword", "minecraft:diamond_pickaxe"] {
            let key = r.item_key(item);
            r.item_part(key, Bars);
        }
    }
}

fn with_parts(test: impl FnOnce(&mut Game<'_>, &Arc<Mutex<Vec<i32>>>), client: bool) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "coverage",
        Box::new(PartsMod { seen: seen.clone() }),
    )]
    .into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        let run = |game: &mut Game<'_>| test(game, &seen);
        if client {
            crate::game::native_entity_refs::tests::with_client_game(run);
        } else {
            with_game(run);
        }
    });
}

/// A part that shortens bread's use: the hook arrives with vanilla's thirty-two ticks, and the use
/// a right click starts lasts the part's eight; an apple (no part) keeps its own.
#[test]
#[ignore = "daily"]
fn a_part_shortens_the_use_an_item_starts() {
    crate::game::in_own_process(
        "game::neoforge_coverage_items_tests::a_part_shortens_the_use_an_item_starts",
        || {
            with_parts(
                |game, seen| {
                    *game.held_mut() = Some(ItemStack::new("minecraft:bread", 1));
                    assert!(game.start_using_item());
                    let started = game.use_duration;
                    game.using = None;
                    *game.held_mut() = Some(ItemStack::new("minecraft:apple", 1));
                    assert!(game.start_using_item());
                    assert_eq!((started, game.use_duration), (8, 32));
                    assert_eq!(seen.lock().unwrap()[0], 32);
                },
                false,
            );
        },
    );
}

/// The same read on a client game: the part's answer is the use's length there too.
#[test]
#[ignore = "daily"]
fn a_part_shortens_an_items_use_on_a_client_too() {
    crate::game::in_own_process(
        "game::neoforge_coverage_items_tests::a_part_shortens_an_items_use_on_a_client_too",
        || {
            with_parts(
                |game, seen| {
                    *game.held_mut() = Some(ItemStack::new("minecraft:bread", 1));
                    assert!(game.start_using_item());
                    assert_eq!(game.use_duration, 8);
                    assert_eq!(seen.lock().unwrap()[0], 32);
                },
                true,
            );
        },
    );
}

/// What the drawn decorations of a damaged `item` put in the batch: the vertex count and the
/// colours of its rectangles.
fn decorations(game: &Game<'_>, item: &str) -> (usize, Vec<u32>) {
    let mut stack = ItemStack::new(item, 1);
    stack.damage = 100;
    let mut batch = horizon_client::hud::HudBatch::scratch([320, 240]);
    game.paint_item_decorations(&mut batch, &stack, 10.0, 10.0, None);
    let mut colours: Vec<u32> = batch.vertices.iter().map(|v| v.color).collect();
    colours.sort_unstable();
    colours.dedup();
    (batch.vertices.len(), colours)
}

/// A part answering `item_bar` changes the bar the game draws under a damaged item: `None` hides
/// it (the sword draws nothing), a replacement colours and sizes it (the pickaxe draws the green
/// one), and an item with no part (a shovel) keeps vanilla's.
#[test]
#[ignore = "daily"]
fn a_part_hides_or_replaces_the_bar_drawn_under_an_item() {
    crate::game::in_own_process(
        "game::neoforge_coverage_items_tests::a_part_hides_or_replaces_the_bar_drawn_under_an_item",
        || {
            with_parts(
                |game, _| {
                    let (hidden, _) = decorations(game, "minecraft:diamond_sword");
                    let (vanilla, vanilla_colours) = decorations(game, "minecraft:diamond_shovel");
                    let (replaced, colours) = decorations(game, "minecraft:diamond_pickaxe");
                    assert_eq!(hidden, 0, "the sword's bar is hidden");
                    assert!(vanilla > 0, "a damaged shovel draws vanilla's bar");
                    assert!(colours.iter().any(|c| c & 0x00ff_ffff == 0x0000_ff00));
                    assert!(
                        !vanilla_colours
                            .iter()
                            .any(|c| c & 0x00ff_ffff == 0x0000_ff00)
                    );
                    assert_eq!(replaced, vanilla, "same two rectangles, other colour");
                },
                true,
            );
        },
    );
}

// ------------------------------------------------------------------ get_enchantment_level_for, enchantment_supports

struct LevelProbe(Heard);
#[mod_api::__subscriptions]
impl Hooks for LevelProbe {
    fn get_enchantment_level_for(
        &self,
        _: &dyn mod_api::Host,
        event: &mut mod_api::GetEnchantmentLevelForEvent<'_>,
    ) {
        self.0.lock().unwrap().push(format!(
            "level_for owner {} slot {:?} target {:?}",
            event.owner.is_some(),
            event.mod_slot,
            event.target.map(|t| t.to_string())
        ));
        // A ring grants Sharpness V; nothing else changes.
        if event.mod_slot == Some("curios:ring") {
            event.enchantments.set(
                mod_api::Identifier::parse("minecraft:sharpness").unwrap(),
                5,
            );
        }
    }
}

fn sharpness() -> mod_api::Identifier {
    mod_api::Identifier::parse("minecraft:sharpness").unwrap()
}

fn mod_sword() -> mod_api::ItemStack {
    mod_api::ItemStack::new(
        mod_api::__private::item_key("minecraft:diamond_sword").unwrap(),
        1,
    )
    .unwrap()
}

/// A mod asking the wearer-aware read from its own equip moment: the listener gets the wearer and
/// the slot, and the enchantments the call hands back hold the level it added (an unrelated slot
/// gets none), through the server's host.
#[test]
#[ignore = "daily"]
fn a_wearer_aware_enchantment_read_returns_the_level_a_listener_added() {
    let heard: Heard = Default::default();
    let mut levels = (0, 0);
    with_guest_probe(LevelProbe(heard.clone()), |game| {
        let owner = game.player(12).unwrap().entity();
        let host: &mut dyn ServerHost = game;
        let sword = mod_sword();
        for (slot, out) in [(Some("curios:ring"), 0), (Some("curios:belt"), 1)] {
            let mut enchantments = mod_api::ItemEnchantments::default();
            host.enchantment_level_for(owner, slot, &sword, Some(&sharpness()), &mut enchantments);
            let level = enchantments.level(&sharpness());
            if out == 0 {
                levels.0 = level;
            } else {
                levels.1 = level;
            }
        }
    });
    assert_eq!(levels, (5, 0));
    assert_eq!(
        *heard.lock().unwrap(),
        [
            "level_for owner true slot Some(\"curios:ring\") target Some(\"minecraft:sharpness\")",
            "level_for owner true slot Some(\"curios:belt\") target Some(\"minecraft:sharpness\")"
        ]
    );
}

/// On a client game the same read still asks the listener (the hook is both-sided), with no wearer
/// when the caller names none.
#[test]
#[ignore = "daily"]
fn a_client_enchantment_read_without_a_wearer_reaches_the_listener_too() {
    let heard: Heard = Default::default();
    let mut level = 0;
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "coverage",
        Box::new(LevelProbe(heard.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            let stack = ItemStack::new("minecraft:diamond_sword", 1);
            let mut enchantments = mod_api::ItemEnchantments::default();
            game.native_get_enchantment_level_for(
                &stack,
                None,
                None,
                Some("curios:ring"),
                &mut enchantments,
            );
            level = enchantments.level(&sharpness());
        });
    });
    assert_eq!(level, 5);
    assert_eq!(
        *heard.lock().unwrap(),
        ["level_for owner false slot Some(\"curios:ring\") target None"]
    );
}

/// `Enchantment.isSupportedItem` through the host: sharpness goes on a sword and not a bow, and
/// an unknown enchantment goes on nothing.
#[test]
#[ignore = "daily"]
fn the_host_answers_which_items_an_enchantment_supports() {
    crate::game::native_entity_refs::tests::with_client_game(|game| {
        let host: &dyn mod_api::ClientHost = game;
        let key = |id: &str| mod_api::__private::item_key(id).unwrap();
        assert!(host.enchantment_supports("minecraft:sharpness", key("minecraft:diamond_sword")));
        assert!(!host.enchantment_supports("minecraft:sharpness", key("minecraft:bow")));
        assert!(host.enchantment_supports("minecraft:power", key("minecraft:bow")));
        assert!(!host.enchantment_supports("coverage:nothing", key("minecraft:diamond_sword")));
    });
}
