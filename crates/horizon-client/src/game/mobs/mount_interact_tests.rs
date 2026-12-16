//! `mount_interact` (the shared `AbstractHorse.mobInteract`, HEAD): a mod's answer replaces the
//! seat a tamed horse gives an empty hand; the type's own feeding comes first and is not told.
use crate::game::Game;
use crate::items::ItemStack;
use horizon_client::chunk::Chunk;
use horizon_client::motion::PlayerMotion;
use horizon_core::geometry::Vec3;
use mod_api::{InteractionResult, ModEntry};
use std::sync::{Arc, Mutex};

type Seen = Arc<Mutex<Vec<(String, Option<String>)>>>;

struct Ride {
    answer: Option<InteractionResult>,
    seen: Seen,
}

#[mod_api::__subscriptions]
impl mod_api::Hooks for Ride {
    fn mount_interact(
        &self,
        host: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::MountInteractEvent<'_>,
    ) -> Option<InteractionResult> {
        let host: &dyn mod_api::Host = &*host;
        assert!(event.entity.position(host).is_some(), "the horse reads");
        let stack = event
            .stack
            .and_then(|stack| mod_api::__private::item_key_id(stack.item()))
            .map(|id| id.to_string());
        self.seen
            .lock()
            .unwrap()
            .push((event.kind.to_owned(), stack));
        self.answer
    }
}

/// A tamed horse at 8.5 64 8.5 right-clicked with wheat, then with an empty hand: whether each
/// click was used and whether the player rides it after the second.
fn click_a_tamed_horse(game: &mut Game<'_>) -> (bool, bool, bool) {
    game.options.dedicated = None;
    game.build_registries();
    game.set_allow_commands(true);
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 64.0, 10.5)).unwrap());
    assert!(game.run_command("summon minecraft:horse 8.5 64 8.5 {Tame:1b,NoAI:1b}"));
    let index = game.mobs.len() - 1;
    let id = game.mobs[index].id;
    game.inventory[game.selected] = Some(ItemStack::new("minecraft:wheat", 1));
    let fed = game.interact_mount(index, "minecraft:wheat");
    game.inventory[game.selected] = None;
    let used = game.interact_mount(index, "minecraft:air");
    (fed, used, game.riding == Some(id))
}

fn run(answer: Option<InteractionResult>) -> ((bool, bool, bool), Vec<(String, Option<String>)>) {
    let seen = Seen::default();
    let ride = Ride {
        answer,
        seen: seen.clone(),
    };
    let mut result = (false, false, false);
    let mods = vec![ModEntry::new("ride", Box::new(ride))].into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_game(|game| {
            result = click_a_tamed_horse(game);
        })
    });
    let seen = seen.lock().unwrap().clone();
    (result, seen)
}

/// No answer: vanilla seats the player. A passing answer leaves the click unused and the player
/// on foot; a consuming one uses it, still on foot. The wheat is the horse's own feeding
/// (`Horse.mobInteract` returns `fedFood`: `PASS` for a healthy tamed adult), before the shared
/// part: never told.
#[test]
#[ignore = "daily"]
fn a_mod_answers_the_click_on_a_horse() {
    let told = vec![("minecraft:horse".to_owned(), None)];
    let (vanilla, seen) = run(None);
    assert_eq!(vanilla, (false, true, true));
    assert_eq!(seen, told);
    let (passed, seen) = run(Some(InteractionResult::Pass));
    assert_eq!(passed, (false, false, false));
    assert_eq!(seen, told);
    let (consumed, seen) = run(Some(InteractionResult::Consume));
    assert_eq!(consumed, (false, true, false));
    assert_eq!(seen, told);
}
