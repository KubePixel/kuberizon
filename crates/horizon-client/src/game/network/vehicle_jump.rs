//! Riding jumps of vehicles a mod names: `vehicle_can_jump` makes the jump bar work on a boat
//! (or any vehicle the game does not jump natively), `vehicle_jump_released` and
//! `vehicle_riding_jump` carry the release to the steering client and the server.
use super::remote_vehicles::riding_jump;
use super::{Game, Keys};
use horizon_protocol::packets::play::{self, Serverbound as S};

impl Game<'_> {
    /// Whether `vehicle` is one the game jumps itself (a horse, camel or nautilus): the hooks
    /// leave those to vanilla's rules.
    pub(in crate::game) fn jumps_natively(&self, vehicle: u32) -> bool {
        self.mobs
            .iter()
            .any(|m| m.id == vehicle && Self::jumps(m.species()))
    }

    /// `PlayerRideableJumping.canJump` of `vehicle` for `rider`, as the mods answer it.
    pub(in crate::game) fn vehicle_may_jump(&self, vehicle: u32, rider: mod_api::PlayerRef) -> bool {
        let mut can_jump = false;
        if !self.jumps_natively(vehicle)
            && let Some(vehicle) = self.entity(vehicle)
        {
            self.native_vehicle_can_jump(vehicle, rider, &mut can_jump);
        }
        can_jump
    }

    /// `LocalPlayer.aiStep`'s riding jump for the vehicle `id` this client steers, when a mod
    /// lets it jump: the bar charges while jump is held, a release tells `vehicle_jump_released`
    /// and sends START_RIDING_JUMP, and the cooldown's end sends STOP_RIDING_JUMP.
    pub(in crate::game) fn tick_vehicle_jump(&mut self, id: u32, keys: Keys) {
        // `charge_mount_jump` charges those, on the same state.
        if self.jumps_natively(id) {
            return;
        }
        let allowed = self.remote.as_ref().is_some_and(|r| r.first_passenger)
            && self.local_player().is_some_and(|me| self.vehicle_may_jump(id, me));
        if !allowed {
            self.mount.reset_jump();
            return;
        }
        let cooling = self.mount.jump_ticks < 0;
        let released = self.charge_jump(keys) > 0.0;
        let power = (self.mount.jump_scale * 100.0).floor() as i32;
        let Some(entity_id) = self.remote.as_ref().map(|r| r.entity_id) else {
            return;
        };
        if released && power > 0 {
            if let Some(vehicle) = self.entity(id) {
                self.native_vehicle_jump_released(vehicle, power);
            }
            self.send(riding_jump(entity_id, self.mount.jump_scale));
        } else if cooling && self.mount.jump_ticks == 0 {
            self.send(S::PlayerCommand(play::PlayerCommand {
                id: entity_id,
                action: 4,
                data: 0,
            }));
        }
    }

    /// START_RIDING_JUMP (`action` 3) or STOP_RIDING_JUMP (4) from guest `conn` on a vehicle the
    /// game does not jump itself: the mods' `vehicle_can_jump` decides, and
    /// `vehicle_riding_jump` hears it. Returns false when the packet is not for such a vehicle.
    pub(in crate::game) fn lan_vehicle_riding_jump(&mut self, conn: u32, action: i32, data: i32) -> bool {
        let Some(vehicle) = self.guest_current_vehicle(conn) else {
            return false;
        };
        if self.jumps_natively(vehicle) {
            return false;
        }
        let Some(uuid) = self
            .lan
            .as_ref()
            .and_then(|host| host.hub.guest(conn))
            .map(|g| g.uuid)
        else {
            return true;
        };
        let start = action == 3;
        if (start && data <= 0) || !self.guest_controls_vehicle(conn, vehicle) {
            return true;
        }
        if let Some(rider) = self.player(uuid)
            && self.vehicle_may_jump(vehicle, rider)
            && let Some(entity) = self.entity(vehicle)
        {
            let phase = if start {
                mod_api::RidingJumpPhase::Start
            } else {
                mod_api::RidingJumpPhase::Stop
            };
            self.native_vehicle_riding_jump(entity, rider, if start { data.min(100) } else { 0 }, phase);
        }
        true
    }
}
