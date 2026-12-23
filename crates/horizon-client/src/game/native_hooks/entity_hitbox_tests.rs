#![cfg(test)]
//! `entity_hitbox`: a mod recolours, fades and hides the F3 + B boxes, each by its entity.
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::{entities::ExperienceOrb, gizmos, mobs::Mob};
use horizon_core::geometry::Vec3;
use mod_api::{EntityHitboxEvent, Hooks, ModEntry};

struct Boxes;
#[mod_api::__subscriptions]
impl Hooks for Boxes {
    fn entity_hitbox(&self, _: &dyn mod_api::ClientHost, event: &mut EntityHitboxEvent) {
        assert_eq!(event.color, 0xFFFF_FFFF);
        match event.entity {
            71 => event.color = 0x8000_FF00,
            72 => event.hidden = true,
            74 => (event.color, event.box_only) = (0x4000_FF00, true),
            _ => {}
        }
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_recolours_and_hides_hitboxes_by_entity() {
    let lines = |mods: Vec<ModEntry>| {
        let mut lines = Vec::new();
        mod_platform::testing::with_mods(mods.into(), || {
            with_client_game(|game| {
                let cow = game.res.mob_types().get("minecraft:cow").unwrap().clone();
                for (id, x) in [(71, 0.5), (72, 4.5), (74, 12.5)] {
                    let at = Vec3::new(x, 64.0, 0.5);
                    game.mobs.push(Mob::new(id, cow.clone(), at, 0.0));
                }
                let orb = ExperienceOrb::new(73, Vec3::new(8.5, 64.0, 0.5), Vec3::ZERO, 1);
                game.orbs.push(orb);
                // The default ones, which no file keeps.
                game.debug_entries = Default::default();
                assert!(
                    game.debug_gizmos(1.0, [0.0; 3]).lines.is_empty(),
                    "F3 + B off"
                );
                assert!(game.debug_entries.toggle_status("entity_hitboxes", false));
                lines = game.debug_gizmos(1.0, [0.0; 3]).lines;
            });
        });
        lines
    };
    let near = |lines: &[gizmos::Line], x: f64| -> Vec<u32> {
        let near = |l: &&gizmos::Line| (l.start[0] - x).abs() < 1.5;
        lines.iter().filter(near).map(|l| l.color).collect()
    };
    let vanilla = lines(Vec::new());
    let styled = lines(vec![ModEntry::new("boxes", Box::new(Boxes))]);
    // The box in the mod's colour; the eye line and the arrow keep theirs, as see-through as it.
    let faded = |color| match color {
        gizmos::WHITE => 0x8000_FF00,
        gizmos::RED => 0x80FF_0000,
        gizmos::BLUE => 0x8000_00FF,
        other => panic!("{other:x}"),
    };
    let expected: Vec<u32> = near(&vanilla, 0.5).into_iter().map(faded).collect();
    assert!(expected.len() > 24);
    assert_eq!(near(&styled, 0.5), expected);
    assert!(!near(&vanilla, 4.5).is_empty());
    assert!(near(&styled, 4.5).is_empty());
    // The twelve edges of the box, without the cow's twelve of the eye line and the arrow.
    assert!(near(&vanilla, 12.5).len() > 24);
    assert_eq!(near(&styled, 12.5), [0x4000_FF00; 12]);
    assert_eq!(
        near(&styled, 8.5),
        near(&vanilla, 8.5),
        "an entity it says nothing of"
    );
}
