use super::*;

impl Game<'_> {
    /// Send one selected attack with the same prediction and charge bookkeeping as vanilla.
    pub(in crate::game) fn remote_attack_entity(&mut self, id: i32, distance: f64) -> bool {
        let mob = self.mobs.iter().any(|mob| mob.id as i32 == id);
        if (mob || self.tnts.iter().any(|tnt| tnt.id as i32 == id))
            && !self.held_range_allows(distance)
        {
            return false;
        }
        self.send(S::Attack(play::Attack { id }));
        self.remote_attack_effects(id);
        if mob {
            self.pvp_attacked(id, distance);
        }
        self.reset_attack_strength();
        true
    }

    /// `Player.attack` on a client: what the attacker's own copy does, before the ticker resets.
    fn remote_attack_effects(&mut self, id: i32) {
        if let Some(index) = self.mobs.iter().position(|mob| mob.id as i32 == id) {
            let kind = format!(
                "minecraft:{}",
                self.mobs[index].kind.id.trim_start_matches("minecraft:")
            );
            self.remote_sweep_event(&kind, true);
            self.remote_player_attack(index);
        } else if let Some(projectile) = self
            .creatures
            .projectiles
            .iter()
            .find(|p| p.id as i32 == id)
        {
            if !crate::game::deflect::redirectable(projectile) {
                self.remote_sweep_event("minecraft:shulker_bullet", false);
                self.remote_attacker_extra_knockback();
            }
        } else if let Some((kind, living)) = self.remote_attacked_object(id) {
            self.remote_sweep_event(&kind, living);
            // Boats, minecarts and End crystals override `Entity.hurtClient` to return true,
            // so a sprint hit runs the attacker's side of `causeExtraKnockback`.
            if !living && kind != "minecraft:tnt" {
                self.remote_attacker_extra_knockback();
            }
        }
    }

    /// `Player.attack` on this client for a blow a mod's own packet asks the server for.
    pub(in crate::game) fn predict_attack(&mut self, target: mod_api::EntityRef) -> bool {
        let known = !self.is_logical_server()
            && self.entity(target.id()) == Some(target)
            && target.id() as i32 != self.own_entity_id();
        if !known || self.player.is_none() || self.spectator() {
            return false;
        }
        self.remote_attack_effects(target.id() as i32);
        // Player.onAttack.
        self.hand_strength.reset_attack();
        true
    }
}
