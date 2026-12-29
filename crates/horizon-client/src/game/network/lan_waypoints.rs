//! The locator bar of the players on a served world (lan/waypoints.rs): what
//! each player, and each other living entity that transmits, looks like to their
//! level's waypoint manager this tick.
use super::{Game, commands::Target};
use horizon_client::{
    items::ItemStack,
    lan::{
        playerdata::ints_uuid,
        waypoints::{self, HIDING_HEADS, PLAYER_RANGE},
    },
};
use horizon_protocol::packets::play::{Clientbound as C, WaypointId, waypoint_operation};
use std::collections::HashMap;

/// `waypoint_transmit_range`: hidden by crouching, invisibility or a head worn,
/// else the player's attribute value (`/attribute ... waypoint_transmit_range
/// base set 300` limits how far the locator bar shows them), `PLAYER_RANGE`
/// when the body has no such attribute.
fn transmit_range(
    crouching: bool,
    invisible: bool,
    head: Option<&ItemStack>,
    attribute: Option<f64>,
) -> f64 {
    let hiding_head = head.is_some_and(|s| HIDING_HEADS.contains(&&*s.item));
    if crouching || invisible || hiding_head {
        0.0
    } else {
        attribute.map_or(PLAYER_RANGE, |v| v.max(0.0))
    }
}

/// A team as a waypoint shows it: its name and colour.
fn waypoint_team(team: &horizon_client::scoreboard::Team) -> (String, Option<i32>) {
    let color = team.color.as_deref().and_then(waypoints::team_rgb);
    (team.name.clone(), color)
}

/// A player's computed `waypoint_transmit_range` and `waypoint_receive_range`
/// (`LivingEntity.getAttributeValue`), `None` each without a body or the
/// attribute.
fn waypoint_attributes(
    motion: Option<&mut horizon_client::motion::PlayerMotion>,
) -> [Option<f64>; 2] {
    let Some(m) = motion else {
        return [None, None];
    };
    [
        m.attribute("minecraft:waypoint_transmit_range").ok(),
        m.attribute("minecraft:waypoint_receive_range").ok(),
    ]
}

/// `getAttributeValue(WAYPOINT_TRANSMIT_RANGE)` of a living entity that is no player, 0 by default:
/// no map is built for one that holds nothing of it.
fn living_transmit_range(
    catalog: &std::sync::Arc<horizon_world::attributes::entity::Catalog>,
    live: &horizon_client::living_attributes::LivingAttributes,
    entity: &str,
    seed: impl FnOnce() -> Vec<horizon_core::nbt::Tag>,
) -> f64 {
    const NAME: &str = "minecraft:waypoint_transmit_range";
    if live.built().is_none() && !live.holds(NAME) {
        return 0.0;
    }
    let kind = horizon_world::attribute_map::ValueKind::Computed;
    live.read(catalog, entity, NAME, kind, seed).unwrap_or(0.0)
}

impl Game<'_> {
    /// The living entities of the level in place that are waypoints (`LivingEntity` is a
    /// `WaypointTransmitter`: any with a `waypoint_transmit_range` over 0), kept for
    /// [`Self::lan_update_waypoints`], which runs once every level has ticked.
    pub(in crate::game) fn collect_mob_waypoints(&mut self) {
        let catalog = &self.motion.attributes;
        let mut found = Vec::new();
        for m in self.mobs.iter().filter(|m| !m.removed) {
            // Its modifier takes the whole range away, and a mob's map holds no effect's.
            if m.has_effect("minecraft:invisibility") {
                continue;
            }
            let range = living_transmit_range(catalog, &m.extra.live, &m.kind.id, || {
                horizon_client::entity_nbt::attribute_entries(m)
                    .into_iter()
                    .map(|(_, entry)| entry)
                    .collect()
            });
            if range > 0.0 {
                found.push((
                    Target::Mob(m.id),
                    m.id,
                    m.position,
                    range,
                    self.mob_team_of(m),
                ));
            }
        }
        let stand = |live| living_transmit_range(catalog, live, "minecraft:armor_stand", Vec::new);
        for a in self.armor_stands.iter() {
            let range = stand(&a.live);
            if range > 0.0 {
                let team = self.team_with_owner(a.id, || None);
                found.push((Target::Stand(a.id), a.id, a.position, range, team));
            }
        }
        if let Some(d) = self.dragon.as_ref() {
            let range = living_transmit_range(catalog, &d.live, "minecraft:ender_dragon", Vec::new);
            if range > 0.0 {
                let team = self.team_with_owner(d.id, || None);
                found.push((Target::Dragon(d.id), d.id, d.position, range, team));
            }
        }
        let waypoints: Vec<(Target, waypoints::Player)> = found
            .into_iter()
            .filter_map(|(target, id, position, range, team)| {
                let waypoint = waypoints::Player {
                    uuid: ints_uuid(*self.persist.uuids.get(&id)?),
                    conn: None,
                    position: [position.x, position.y, position.z],
                    spectator: false,
                    transmit_range: range,
                    receive_range: 0.0,
                    ranges_known: true,
                    first_tick: false,
                    view_distance: 0,
                    team: team.map(waypoint_team),
                    icon: self.waypoint_icon(target),
                };
                Some((target, waypoint))
            })
            .collect();
        self.track_waypoints(waypoints.iter().map(|(target, _)| *target));
        let waypoints = waypoints
            .into_iter()
            .map(|(_, waypoint)| waypoint)
            .collect();
        self.cmds
            .mob_waypoints
            .insert(self.dim.id().to_owned(), waypoints);
    }

    /// Each level's `ServerWaypointManager` ticked with the players in that
    /// level: a player who changes level leaves the old one's manager
    /// (`ServerLevel.removePlayerImmediately`: untracked for everyone there)
    /// and joins the new one's (`addDuringTeleport`).
    pub(super) fn lan_update_waypoints(&mut self) {
        let Some(host) = self.lan.as_mut() else {
            return;
        };
        let mut players: Vec<(&str, waypoints::Player)> = Vec::new();
        let mut respawned = Vec::new();
        // `PlayerMotion::attribute` needs `&mut`, which `GuestList` only hands
        // out per connection: read both ranges first, in the same row order.
        let conns: Vec<u32> = host
            .hub
            .guests
            .iter()
            .filter(|g| g.placed && g.participates_online())
            .map(|g| g.conn)
            .collect();
        let ranges: Vec<[Option<f64>; 2]> = conns
            .iter()
            .map(|c| waypoint_attributes(host.hub.guests.motion_mut(*c)))
            .collect();
        for (g, [transmit, receive]) in host
            .hub
            .guests
            .iter()
            .filter(|g| g.placed && g.participates_online())
            .zip(ranges)
        {
            // PlayerList.respawn makes a new ServerPlayer.
            if g.dead {
                host.waypoint_dead.insert(g.uuid);
            } else if host.waypoint_dead.remove(&g.uuid) {
                respawned.push(g.uuid);
            }
            // Player.updatePlayerPose: the shift key crouches unless flying.
            let crouching = g.sneaking && !g.abilities.flying && !g.fall_flying && !g.sleeping;
            players.push((
                &g.dimension,
                waypoints::Player {
                    uuid: g.uuid,
                    conn: Some(g.conn),
                    position: g.position,
                    spectator: g.spectator(),
                    transmit_range: transmit_range(
                        crouching,
                        g.effects.get("invisibility").is_some(),
                        g.armor[0].as_ref(),
                        transmit,
                    ),
                    receive_range: receive.map_or(PLAYER_RANGE, |v| v.max(0.0)),
                    ranges_known: transmit.is_some() && receive.is_some(),
                    first_tick: g.ticks == 0,
                    view_distance: g.view_distance,
                    team: self.score.board.players_team(&g.name).map(waypoint_team),
                    // `/waypoint modify` and a mod's writes, kept by connection.
                    icon: self
                        .cmds
                        .waypoint_icons
                        .get(&Target::Guest(g.conn))
                        .cloned()
                        .unwrap_or_default(),
                },
            ));
        }
        let transmitting: Vec<(Target, bool)> = players
            .iter()
            .filter_map(|(_, p)| Some((Target::Guest(p.conn?), p.transmit_range > 0.0)))
            .collect();
        host.waypoint_dead
            .retain(|uuid| players.iter().any(|(_, p)| p.uuid == *uuid));
        let locator_bar = self
            .ui
            .rules
            .bool_at(horizon_client::gamerules::vanilla::LOCATOR_BAR);
        let mut levels: Vec<String> = host.waypoints.keys().cloned().collect();
        for (level, _) in &players {
            if !levels.iter().any(|l| l == level) {
                levels.push((*level).to_owned());
            }
        }
        levels.sort();
        let mut out = Vec::new();
        for level in levels {
            let mut here: Vec<waypoints::Player> = players
                .iter()
                .filter(|(l, _)| *l == level)
                .map(|(_, p)| p.clone())
                .collect();
            let away: Vec<(u128, u32)> = players
                .iter()
                .filter(|(l, _)| *l != level)
                .filter_map(|(_, p)| Some((p.uuid, p.conn?)))
                .collect();
            let empty = here.is_empty();
            if !empty && let Some(mobs) = self.cmds.mob_waypoints.get(&level) {
                here.extend(mobs.iter().cloned());
            }
            let manager = host.waypoints.entry(level.clone()).or_default();
            out.extend(manager.tick_level(&here, &away, &respawned, locator_bar));
            // Nobody left in the level: nothing to remember there.
            if empty {
                host.waypoints.remove(&level);
            }
        }
        self.track_player_waypoints(&transmitting);
        self.refuse_waypoints(&mut out);
        let Some(host) = self.lan.as_mut() else {
            return;
        };
        // Each receiver's packets are together: the guest is found once and its connection
        // locked once for the run, the packets in the order they were made.
        let mut rest = &out[..];
        while let Some(&(conn, _)) = rest.first() {
            let run = rest.iter().take_while(|(c, _)| *c == conn).count();
            if let Some(g) = host.hub.guest(conn) {
                g.send_waypoints(&rest[..run]);
            }
            rest = &rest[run..];
        }
    }

    /// `waypoint_tracked`: takes out what a mod keeps from a viewer. A vanilla client has to hold a
    /// waypoint to update it, so a refused one is untracked and one given back tracked anew.
    fn refuse_waypoints(&mut self, out: &mut Vec<(u32, waypoints::Sent)>) {
        let Some(host) = self.lan.as_mut() else {
            return;
        };
        if !mod_api::__private::listened(mod_api::HookId::WaypointTracked)
            && host.waypoints_refused.is_empty()
        {
            return;
        }
        let guests = host.hub.guests.iter();
        let viewers: HashMap<u32, u128> = guests.map(|g| (g.conn, g.uuid)).collect();
        let mut refused = std::mem::take(&mut host.waypoints_refused);
        refused.retain(|(conn, _)| viewers.contains_key(conn));
        out.retain_mut(|(conn, sent)| {
            let C::TrackedWaypoint(packet) = sent.packet() else {
                return true;
            };
            let (&WaypointId::Uuid(waypoint), Some(&viewer)) = (&packet.id, viewers.get(conn))
            else {
                return true;
            };
            let pair = (*conn, waypoint);
            if packet.operation == waypoint_operation::UNTRACK {
                return !refused.remove(&pair);
            }
            let mut cancel = false;
            self.native_waypoint_tracked(mod_api::__private::WaypointTrackedCall {
                viewer,
                waypoint,
                cancel: &mut cancel,
            });
            let known = packet.operation == waypoint_operation::UPDATE;
            if cancel {
                // Also for a first TRACK: a jump of two blocks tracks anew what the viewer holds,
                // and a client ignores the removal of a waypoint it has not.
                *sent = waypoints::untrack(waypoint);
                return refused.insert(pair);
            }
            if refused.remove(&pair) && known {
                let mut packet = packet.clone();
                packet.operation = waypoint_operation::TRACK;
                *sent = C::TrackedWaypoint(packet).into();
            }
            true
        });
        if let Some(host) = self.lan.as_mut() {
            host.waypoints_refused = refused;
        }
    }
}
