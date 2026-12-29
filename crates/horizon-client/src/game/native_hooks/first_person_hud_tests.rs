#![cfg(test)]
//! A mod shows the crosshair and the spyglass's scope to a camera behind the player.
use horizon_client::{hud::HudBatch, items::ItemStack};
use mod_api::{ClientHost, FirstPersonHudEvent, Hooks};

struct Aim;
#[mod_api::__subscriptions]
impl Hooks for Aim {
    fn first_person_hud(&self, _: &dyn ClientHost, event: &mut FirstPersonHudEvent) {
        event.crosshair = true;
        event.scope = true;
    }
}

/// The two answers from behind the player, and whether the scope draws there.
fn from_behind(mods: mod_api::Mods) -> ((bool, bool), bool) {
    let mut out = None;
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            game.inventory[0] = Some(ItemStack::new("minecraft:spyglass", 1));
            game.using = Some((0, 0));
            assert!(game.scoping());
            assert_eq!(game.first_person_hud(), (true, true), "first person");
            game.camera_type = mod_api::client::camera::CameraType::ThirdPersonBack;
            let mut batch = HudBatch::new([854, 480], game.settings.gui_scale_inputs());
            game.draw_spyglass(&mut batch);
            out = Some((game.first_person_hud(), !batch.vertices.is_empty()));
        });
    });
    out.unwrap()
}

#[test]
#[ignore = "daily"]
fn a_mod_shows_the_crosshair_and_the_scope_behind_the_player() {
    assert_eq!(from_behind(Vec::new().into()), ((false, false), false));
    let mods = vec![mod_api::ModEntry::new("aim", Box::new(Aim))].into();
    assert_eq!(from_behind(mods), ((true, true), true));
}
