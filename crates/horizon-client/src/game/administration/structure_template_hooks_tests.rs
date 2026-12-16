//! `structure_template_capture` and `structure_template_place`: a mod keeps its own data in a
//! template a structure block captures, and places it back with the template's rotation
//! (Underlay's overlays, `StructureTemplateMixin`).
use crate::game::Game;
use horizon_client::chunk::Chunk;
use horizon_core::nbt::{Compound, Tag};
use horizon_core::position::BlockPos;
use horizon_world::worldgen::structure::{Mirror, Rotation};
use mod_api::ModEntry;
use std::sync::Arc;

/// Keeps one marker one block east of the captured box's corner, and sets a gold block where
/// that marker lands when the template is placed.
struct Overlays;

#[mod_api::__subscriptions]
impl mod_api::Hooks for Overlays {
    fn structure_template_capture(
        &self,
        _: &dyn mod_api::Host,
        event: &mut mod_api::StructureTemplateCaptureEvent<'_>,
    ) {
        assert_eq!((event.origin, event.size), ([8, 64, 8], [2, 1, 1]));
        let mut marker = Compound::new();
        marker.insert("x".into(), Tag::Int(1));
        marker.insert("y".into(), Tag::Int(0));
        marker.insert("z".into(), Tag::Int(0));
        event.data.insert(
            "underlay_overlays".into(),
            Tag::List(vec![Tag::Compound(marker)]),
        );
        // Vanilla's keys stay vanilla's.
        event.data.insert("size".into(), Tag::Int(99));
    }
    fn structure_template_place(
        &self,
        host: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::StructureTemplatePlaceEvent<'_>,
    ) {
        let Some(Tag::List(markers)) = event.template.get(&"underlay_overlays".into()) else {
            return;
        };
        let gold = host.block_state_id("minecraft:gold_block").unwrap();
        for marker in markers {
            let int = |key: &str| match marker.get(key) {
                Some(Tag::Int(v)) => *v,
                _ => 0,
            };
            let [x, y, z] = event
                .transform
                .apply([int("x"), int("y"), int("z")], [0; 3]);
            let at = [event.at[0] + x, event.at[1] + y, event.at[2] + z];
            let flags = mod_api::BlockUpdateFlags::CLIENTS;
            event.level.set_block(host, at, gold, flags).unwrap();
        }
    }
}

/// Captures 8..9 64 8 and places it at 20 64 8 turned clockwise: the captured template's root,
/// and whether 20 64 9 (the marker's `[1, 0, 0]` turned to `[0, 0, 1]`) is gold.
fn capture_and_place(game: &mut Game<'_>) -> (Compound, bool) {
    game.options.dedicated = Some(Vec::new());
    game.build_registries();
    crate::game::growth::install_live_features(
        &game.res,
        &game.pack,
        &game.options,
        &Default::default(),
    );
    game.set_allow_commands(true);
    for x in 0..2 {
        game.world
            .chunks
            .insert((x, 0), Arc::new(Chunk::empty(x, 0)));
    }
    assert!(game.run_command("fill 8 64 8 9 64 8 minecraft:stone"));
    assert!(game.save_structure_area(
        "test:overlays",
        [8, 64, 8],
        [2, 1, 1],
        true,
        "t",
        false,
        false
    ));
    let entry = game.template_entry("test:overlays").unwrap();
    let settings =
        super::structure_blocks::load_settings(Mirror::None, Rotation::Clockwise90, 1.0, 0, false);
    let at = BlockPos::new(20, 64, 8);
    assert!(game.place_template_entry(&entry, at, settings, Mirror::None, Rotation::Clockwise90));
    let gold = game
        .pack
        .assets
        .registry
        .default_state("minecraft:gold_block");
    let Tag::Compound(root) = entry.tag else {
        panic!("a compound template")
    };
    (root, Some(game.world.block(20, 64, 9)) == gold)
}

#[test]
#[ignore = "daily"]
fn a_mod_keeps_its_data_in_a_captured_template_and_places_it_back() {
    let mut vanilla = None;
    crate::game::native_entity_refs::tests::with_game(|game| {
        vanilla = Some(capture_and_place(game));
    });
    let (root, gold) = vanilla.unwrap();
    assert!(!root.contains_key(&"underlay_overlays".into()));
    assert!(!gold);

    let mut modded = None;
    let mods = vec![ModEntry::new("overlays", Box::new(Overlays))].into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_game(|game| {
            modded = Some(capture_and_place(game));
        })
    });
    let (root, gold) = modded.unwrap();
    assert!(matches!(root.get(&"underlay_overlays".into()), Some(Tag::List(l)) if l.len() == 1));
    assert!(
        matches!(root.get(&"size".into()), Some(Tag::List(_))),
        "vanilla's size is kept"
    );
    assert!(gold, "the marker lands where the clockwise turn takes it");
}
