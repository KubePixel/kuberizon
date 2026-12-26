//! A player's attack strength for native server mods, through a `PlayerRef`:
//! `Player.getAttackStrengthScale(partial)`, the charge `Player.attack` reads
//! at its start (`attack_entity` fires before that, and before the swing
//! resets the ticker). Reads return None for a stale handle or a player who
//! isn't online here; a resting guest reads its saved body.
use super::Game;
use super::native_server::PlayerRead;
use horizon_client::attack_strength::{BASE_ATTACK_SPEED, delay};
use mod_api::PlayerRef;

impl Game<'_> {
    /// Sets `Player.attackStrengthTicker` for the player `living` names.
    pub(in crate::game) fn living_set_attack_strength_ticker(
        &mut self,
        living: mod_api::LivingRef,
        ticks: i32,
    ) -> bool {
        let Some(target) = self.native_living_target(living) else {
            return false;
        };
        self.for_player(target, |game| game.attack_ticks = ticks.max(0) as u32)
            .is_some()
    }

    /// `post_piercing_attack` for a mod's own attack.
    pub(in crate::game) fn player_lunge_forward(&mut self, player: PlayerRef) -> bool {
        let Some(target) = self.native_entity_target(player.entity()) else {
            return false;
        };
        self.for_player(target, |game| {
            let velocity = |game: &Self| game.player.as_ref().map(|p| p.velocity);
            let before = velocity(game);
            game.post_piercing_attack();
            let moved = velocity(game) != before;
            if moved && let Some(player) = game.player.as_mut() {
                // Entity.hurtMarked: their next tick sends it.
                player.health.sync_velocity = true;
            }
            moved
        })
        .unwrap_or(false)
    }

    /// Sets `Player.attackStrengthTicker` of this client's own player, sending nothing.
    pub(super) fn set_local_attack_strength_ticker(&mut self, ticks: i32) -> bool {
        if self.is_logical_server() || self.player.is_none() {
            return false;
        }
        self.hand_strength.ticker = ticks.max(0);
        true
    }

    /// `Player.getAttackStrengthScale(partial)` for `player`.
    /// Returns `None` for a non-finite partial tick; finite partials are not restricted.
    pub(in crate::game) fn player_attack_strength_scale(
        &self,
        player: PlayerRef,
        partial: f32,
    ) -> Option<f32> {
        if !partial.is_finite() {
            return None;
        }
        if !self.is_logical_server() {
            // `attack_ticks` counts on the server; the client's ticker is `hand_strength`'s.
            let speed = self.main_hand_attack_speed();
            return (self.local_player() == Some(player)).then(|| match self.legacy_rules() {
                true => 1.0,
                false => self.hand_strength.scale(partial, speed),
            });
        }
        let read = self.player_handle_read(player)?;
        // 1.8.9 had no attack cooldown.
        if self.legacy_rules() {
            return Some(1.0);
        }
        Some(match read {
            PlayerRead::Acting { .. } => return self.attack_strength_scale_at(partial),
            PlayerRead::Guest(guest) => {
                let (ticks, item) = self
                    .lan
                    .as_ref()?
                    .play
                    .get(&guest.conn)
                    .map_or((0, None), |play| (play.attack_ticks(), play.attack_item()));
                let speed = guest_attack_speed(self, guest, item);
                ((ticks as f32 + partial) / delay(speed)).clamp(0.0, 1.0)
            }
        })
    }
}

/// `Game.main_hand_attack_speed` for a guest between turns: its saved body's
/// attack speed base, the main-hand item of its last tick, and its effects'
/// modifiers.
fn guest_attack_speed(
    game: &Game<'_>,
    guest: &horizon_client::lan::guest::Guest,
    item: Option<&str>,
) -> f64 {
    let base = guest
        .motion
        .as_ref()
        .and_then(|player| {
            let key = player.attributes.key("minecraft:attack_speed")?;
            let handle = player.attributes.lookup(Some(&key))?;
            player
                .attributes
                .instance(&handle)
                .ok()
                .map(|value| value.base_value())
        })
        .unwrap_or(BASE_ATTACK_SPEED);
    let value = base
        + item
            .and_then(|id| game.items().get(id))
            .map_or(0.0, |info| f64::from(info.attack_speed));
    game.sanitize_attack_speed(
        guest
            .effects
            .modifiers()
            .into_iter()
            .filter(|modifier| modifier.0 == "minecraft:attack_speed")
            .fold(value, |value, modifier| value * (1.0 + modifier.2)),
    )
}

#[cfg(test)]
mod tests {
    use horizon_client::motion::PlayerMotion;
    use horizon_core::geometry::Vec3;

    /// A mod writes a player's attack strength ticker: a refill, a reset, a negative count
    /// as 0, and a mob has none.
    #[test]
    #[ignore = "daily"]
    fn a_mod_writes_a_players_attack_strength_ticker() {
        super::super::native_entity_refs::tests::with_game(|game| {
            game.player = Some(PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
            crate::game::native_entity_refs::tests::bind_local_player(game, 20, 123);
            let living = game.living(game.entity(20).unwrap()).unwrap();
            assert!(living.set_attack_strength_ticker(game, 7));
            assert_eq!(game.attack_ticks, 7);
            assert!(living.set_attack_strength_ticker(game, -3));
            assert_eq!(game.attack_ticks, 0);
            let kind = game
                .res
                .mob_types()
                .get("minecraft:zombie")
                .unwrap()
                .clone();
            game.mobs
                .push(horizon_client::mobs::Mob::new(21, kind, Vec3::ZERO, 0.0));
            let mob = game.living(game.entity(21).unwrap()).unwrap();
            assert!(!mob.set_attack_strength_ticker(game, 5));
            assert_eq!(game.attack_ticks, 0);
        });
    }

    /// Lunge II pushes 0.916 blocks a tick along the look, wears the spear and is told to the
    /// player's client; without the enchantment nothing happens.
    #[test]
    #[ignore = "daily"]
    fn a_mod_makes_a_player_lunge() {
        super::super::native_guest_turn_tests::with_guests(|game| {
            let hold = |game: &mut crate::game::Game<'_>, level: u32| {
                let mut spear = horizon_client::items::ItemStack::new("minecraft:iron_spear", 1);
                if level > 0 {
                    spear.set_crafting_enchantments(vec![("minecraft:lunge".into(), level)]);
                }
                let hub = &mut game.lan.as_mut().unwrap().hub;
                hub.update_guest(12, |guest| guest.inventory[guest.selected] = Some(spear))
                    .unwrap();
            };
            let player = game.player(12).unwrap();
            hold(game, 0);
            assert!(!game.player_lunge_forward(player));
            hold(game, 2);
            let before = game.as_guest(12, |g| (g.player.as_ref().unwrap().velocity, g.yaw));
            let (before, yaw) = before.unwrap();
            assert!(game.player_lunge_forward(player));
            game.as_guest(12, |g| {
                let player = g.player.as_ref().unwrap();
                let dash = player.velocity.add_vector(before.scale(-1.0));
                let yaw = f64::from(yaw).to_radians();
                assert!((dash.x + 0.916 * yaw.sin()).abs() < 1e-3, "{dash:?}");
                assert!((dash.z - 0.916 * yaw.cos()).abs() < 1e-3, "{dash:?}");
                assert!(player.health.sync_velocity);
                assert_eq!(g.held().unwrap().damage, 1);
            })
            .unwrap();
        });
    }

    /// A client mod reads and sets its own player's charge: an empty hand's is full after 5
    /// ticks. Nothing is sent.
    #[test]
    #[ignore = "daily"]
    fn a_client_mod_reads_and_sets_its_players_charge() {
        use super::super::native_hotbar_slot::hotbar_slot_tests::{logged_in, sent};
        super::super::native_entity_refs::tests::with_client_game(|game| {
            assert!(!game.set_local_attack_strength_ticker(5), "no player");
            let mut reader = logged_in(game);
            let player = game.local_player().unwrap();
            for (ticks, partial, scale) in
                [(0, 0.0, 0.0), (2, 0.5, 0.5), (5, 0.0, 1.0), (-4, 0.0, 0.0)]
            {
                assert!(game.set_local_attack_strength_ticker(ticks));
                assert_eq!(
                    game.player_attack_strength_scale(player, partial),
                    Some(scale)
                );
            }
            assert_eq!(game.player_attack_strength_scale(player, f32::NAN), None);
            assert!(sent(&mut reader).is_empty());
        });
    }

    /// `Player.attack` on the client: a sprinting, charged blow on a boat cuts the speed by 0.6
    /// and ends the sprint, one on a pig does not (`Entity.hurtClient`); the charge starts again
    /// and nothing is sent.
    #[test]
    #[ignore = "daily"]
    fn a_predicted_attack_moves_its_attacker_and_sends_nothing() {
        use super::super::native_hotbar_slot::hotbar_slot_tests::{logged_in, sent};
        use horizon_protocol::packets::play::{AddEntity, Clientbound as C};
        super::super::native_entity_refs::tests::with_client_game(|game| {
            let mut reader = logged_in(game);
            for (id, kind, speed) in [(50, "minecraft:oak_boat", 0.6), (51, "minecraft:pig", 1.0)] {
                let kinds =
                    &game.remote.as_ref().unwrap().builtin.registries["minecraft:entity_type"];
                let kind = kinds.id(kind).unwrap();
                game.handle_packet(C::AddEntity(AddEntity {
                    id,
                    uuid: id as u128,
                    kind,
                    position: [30.0, 64.0, 0.5],
                    velocity: [0.0; 3],
                    pitch: 0,
                    yaw: 0,
                    head_yaw: 0,
                    data: 0,
                }))
                .unwrap();
                game.hand_strength.ticker = 20;
                let player = game.player.as_mut().unwrap();
                player.sprinting = true;
                player.velocity = Vec3::new(1.0, 0.25, 0.0);
                assert!(game.predict_attack(game.entity(id as u32).unwrap()));
                let player = game.player.as_ref().unwrap();
                assert!(
                    (player.velocity.x - speed).abs() < 1e-6,
                    "{:?}",
                    player.velocity
                );
                assert_eq!((player.velocity.y, player.sprinting), (0.25, speed == 1.0));
                assert_eq!(game.hand_strength.ticker, 0);
            }
            let me = game.local_player().unwrap().entity();
            assert!(!game.predict_attack(me));
            assert!(sent(&mut reader).is_empty());
        });
    }
}
