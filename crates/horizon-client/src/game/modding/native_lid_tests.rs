//! `lid_openness`: a mod's own curve for a lid that opens.
use mod_api::{ClientHost, Hooks, LidOpennessEvent, ModEntry};

struct Ease;
#[mod_api::__subscriptions]
impl Hooks for Ease {
    fn lid_openness(&self, _: &dyn ClientHost, event: &mut LidOpennessEvent) {
        assert_eq!(event.openness, event.turn, "vanilla's one progress");
        match event.pos[0] {
            1 => (event.openness, event.turn) = (event.openness * event.openness, 0.0),
            2 => (event.openness, event.turn) = (f32::NAN, 0.5),
            _ => {}
        }
    }
}

/// Vanilla's openness until a mod changes it; a value that is no number is vanilla's again.
#[test]
#[ignore = "daily"]
fn a_mod_curves_a_lids_opening() {
    let mods = vec![ModEntry::new("ease", Box::new(Ease))];
    mod_platform::testing::with_mods(mods.into(), || {
        super::native_entity_refs::tests::with_client_game(|game| {
            assert_eq!(game.drawn_lid([0, 64, 0], 0.5), [0.5, 0.5]);
            assert_eq!(game.drawn_lid([1, 64, 0], 0.5), [0.25, 0.0]);
            assert_eq!(game.drawn_lid([2, 64, 0], 0.25), [0.25, 0.5]);
        });
    });
}
