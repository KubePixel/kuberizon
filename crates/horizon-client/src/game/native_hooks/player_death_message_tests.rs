//! `player_death_message`: a guest's death message, replaced or sent to nobody in the tick of
//! the death (DeathFinder's own announcement in place of vanilla's).
#![cfg(test)]
use crate::game::{Game, native_entity_refs::tests::with_game};
use horizon_client::{chunk::Chunk, motion::PlayerMotion};
use horizon_core::geometry::Vec3;
use mod_api::{Hooks, ModEntry, PlayerDeathMessageEvent, ServerHost, Text};
use std::sync::{Arc, Mutex};

struct Rewrite {
    replace: Option<&'static str>,
    heard: Arc<Mutex<Vec<(u128, bool)>>>,
}
#[mod_api::__subscriptions]
impl Hooks for Rewrite {
    fn player_death_message(
        &self,
        _: &mut dyn ServerHost,
        event: &mut PlayerDeathMessageEvent<'_>,
    ) {
        let heard = (event.player, event.message.is_some());
        self.heard.lock().unwrap().push(heard);
        *event.message = self.replace.map(Text::literal);
    }
}

/// What the host's chat got when guest 1 died, with the mod answering `replace`.
fn host_chat(replace: Option<&'static str>) -> (Vec<String>, Vec<(u128, bool)>) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut chat = Vec::new();
    let rewrite = Rewrite {
        replace,
        heard: heard.clone(),
    };
    let mods = vec![ModEntry::new("rewrite", Box::new(rewrite))].into();
    mod_platform::testing::with_mods(mods, || {
        with_game(|game: &mut Game<'_>| {
            game.build_registries();
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            crate::game::native_player_death::tests::add_guest(game);
            game.options.dedicated = None;
            game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 80.0, 8.5)).unwrap());
            game.chat_capture = Some(Vec::new());
            game.lan.as_mut().unwrap().hub.guests.update(0, |guest| {
                guest.health = 0.0;
                guest.position = [4.5, 80.0, 4.5];
            });
            game.guest_die(0, 1);
            let lines = game.chat_capture.take().unwrap();
            chat = lines.iter().map(|line| line.plain()).collect();
        })
    });
    let heard = heard.lock().unwrap().clone();
    (chat, heard)
}

#[test]
#[ignore = "daily"]
fn a_mod_replaces_or_drops_a_players_death_message_before_it_is_sent() {
    let (chat, heard) = host_chat(Some("custom death"));
    assert_eq!(heard, [(123, true)], "asked once with vanilla's message");
    assert_eq!(chat, ["custom death"]);
    let (chat, heard) = host_chat(None);
    assert_eq!(heard, [(123, true)]);
    assert!(chat.is_empty(), "{chat:?}");
}
