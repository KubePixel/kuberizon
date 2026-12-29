//! An entity's state flags for native server mods, through an `EntityRef`
//! (docs/modding/src/how-to/native-mods.md, "Entity and level handles", #7387): sneaking and
//! sprinting, water and lava, fire and air, silence, invisibility and pose.
//! Players and mobs have them all; the other kinds have the ones Horizon
//! keeps for them (an armor stand's fire and invisibility, an item's fire),
//! and `None` for the rest, as for a stale handle. Secondary use also reads
//! the local client's live semantic sneak state; the other flags are server-only.
//! Ticks lived (`Entity.tickCount`) are read for mobs, items, orbs and minecarts.
use super::{Game, api_values::TryIntoApi, commands::Target};
use horizon_client::items::ItemStack;
use horizon_client::mobs::{Mob, Species, Who, sync};
use horizon_client::motion::PlayerMotion;
use horizon_client::pose::Pose;
use horizon_world::registry::BlockStateId;
use mod_api::{EntityRef, EntityShown};

/// `Pose`'s serialized names by id (`Pose.STANDING` is 0).
pub(super) const POSES: [&str; 18] = [
    "standing",
    "fall_flying",
    "sleeping",
    "swimming",
    "spin_attack",
    "crouching",
    "long_jumping",
    "dying",
    "croaking",
    "using_tongue",
    "sitting",
    "roaring",
    "sniffing",
    "emerging",
    "digging",
    "sliding",
    "shooting",
    "inhaling",
];

/// `Entity.getMaxAirSupply`: a dolphin's 4800, an axolotl's 6000, else 300.
pub(super) fn max_air(species: Option<Species>) -> i32 {
    match species {
        Some(Species::Dolphin) => 4800,
        Some(Species::Axolotl) => horizon_client::mobs::axolotl::MAX_AIR,
        _ => 300,
    }
}

/// A player's pose as `Pose` names it.
fn player_pose(pose: Pose) -> &'static str {
    match pose {
        Pose::Standing => "standing",
        Pose::Crouching => "crouching",
        Pose::Swimming => "swimming",
        Pose::FallFlying => "fall_flying",
        Pose::SpinAttack => "spin_attack",
        Pose::Sleeping => "sleeping",
    }
}

/// What a handle names, as the flags read it.
enum Body<'a> {
    Player(&'a PlayerMotion),
    Mob(&'a Mob),
    Other(Target),
}

impl Game<'_> {
    /// The player's body or the mob a handle names, or its target.
    fn native_entity_body(&self, entity: EntityRef) -> Option<Body<'_>> {
        self.native_target_body(self.native_entity_target(entity)?)
    }

    /// The body a read of the entity's own movement state answers from: the server's entity,
    /// or on a client the local player's body, whose sprinting, fluids and pose the client
    /// keeps itself (`LocalPlayer`). None on a client for any other entity.
    fn native_own_state_body(&self, entity: EntityRef) -> Option<Body<'_>> {
        if self.is_logical_server() {
            return self.native_entity_body(entity);
        }
        match self.native_client_entity_target(entity)? {
            Target::Player => Some(Body::Player(self.player.as_ref()?)),
            _ => None,
        }
    }

    fn native_target_body(&self, target: Target) -> Option<Body<'_>> {
        Some(match target {
            Target::Player => Body::Player(self.player.as_ref()?),
            Target::Guest(conn) => Body::Player(self.command_guest(conn)?.motion.as_deref()?),
            Target::Mob(id) => Body::Mob(self.mobs.iter().find(|m| m.id == id)?),
            t => Body::Other(t),
        })
    }
    /// `isSecondaryUseActive`: the local client's live semantic sneak state (not the
    /// physical key binding or last tick's crouching pose); the server's shift-key flag.
    /// False for non-player entities, None for a stale or unreachable handle.
    pub(super) fn entity_is_shift_key_down(&self, entity: EntityRef) -> Option<bool> {
        if !self.is_logical_server() {
            return Some(match self.native_client_entity_target(entity)? {
                Target::Player => self.keys.held(horizon_client::actions::Action::Sneak),
                // Another player's FLAG_SHIFT_KEY_DOWN, as the server synced it.
                Target::Mob(id) => self
                    .mobs
                    .iter()
                    .find(|m| m.id == id)
                    .is_some_and(|m| &*m.kind.id == "minecraft:player" && m.extra.crouching),
                _ => false,
            });
        }
        Some(match self.native_entity_body(entity)? {
            Body::Player(p) => p.shift_key_down,
            _ => false,
        })
    }
    /// Whether the entity crouches (`Entity.isCrouching`: the crouching
    /// pose).
    pub(super) fn entity_is_crouching(&self, entity: EntityRef) -> Option<bool> {
        Some(self.entity_pose(entity)? == "crouching")
    }
    /// Whether the entity sprints (`Entity.isSprinting`): a player, or a
    /// cat or ocelot dashing after its target (their shared sprinting flag);
    /// false for the other kinds.
    pub(super) fn entity_is_sprinting(&self, entity: EntityRef) -> Option<bool> {
        // Another player's FLAG_SPRINTING on a client, as the server synced it.
        if !self.is_logical_server()
            && let Some(Target::Mob(id)) =
                self.native_living_view_target(mod_api::LivingRef::new(entity))
        {
            return Some(self.mobs.iter().find(|m| m.id == id)?.extra.sprinting);
        }
        Some(match self.native_own_state_body(entity)? {
            Body::Player(p) => p.sprinting,
            Body::Mob(m) => m.extra.sprinting,
            _ => false,
        })
    }
    /// Whether the entity touched water at its last fluid update
    /// (`Entity.isInWater`): players and mobs; on a client, every entity it shows.
    pub(super) fn entity_is_in_water(&self, entity: EntityRef) -> Option<bool> {
        if !self.is_logical_server() {
            let target = self.native_client_entity_target(entity);
            return match target.and_then(|t| self.native_target_body(t)) {
                Some(Body::Player(p)) => Some(p.fluids.was_touching_water),
                Some(Body::Mob(m)) => Some(m.fluids.in_water),
                // The client keeps no fluid state of the other kinds: the water at their box now.
                _ => {
                    let [lo, hi] = self
                        .entity_bounding_box(entity)?
                        .map(|[x, y, z]| super::Vec3::new(x, y, z));
                    Some(
                        self.mob_world_base(&[])
                            .fluids(super::Aabb::new(lo, hi), lo.y)
                            .in_water,
                    )
                }
            };
        }
        match self.native_own_state_body(entity)? {
            Body::Player(p) => Some(p.fluids.was_touching_water),
            Body::Mob(m) => Some(m.fluids.in_water),
            Body::Other(_) => None,
        }
    }
    /// Whether the entity's eyes are submerged in water (`Entity.isUnderWater`:
    /// `isEyeInFluid(WATER) && isInWater()`): players and mobs.
    pub(super) fn entity_is_under_water(&self, entity: EntityRef) -> Option<bool> {
        use horizon_client::motion::WATER;
        match self.native_target_body(self.native_entity_read_target(entity)?)? {
            Body::Player(p) => Some(p.is_eye_in_fluid(WATER) && p.fluids.was_touching_water),
            Body::Mob(m) => Some(m.fluids.eye_in_water && m.fluids.in_water),
            Body::Other(_) => None,
        }
    }
    /// Whether the entity is on fire (`Entity.isOnFire`): not fire-immune and either
    /// burning (`fire_ticks > 0`) or carrying the client's synced on-fire flag.
    /// Players, mobs, armor stands and dropped items on a server; on a remote client, the
    /// local player's own fire state and the synced flag of any other entity it tracks.
    pub(super) fn entity_is_on_fire(&self, entity: EntityRef) -> Option<bool> {
        let target = self.native_entity_read_target(entity);
        if let Some(remote) = &self.remote
            && !matches!(target, Some(Target::Player))
        {
            self.native_client_tracked(entity)?;
            let immune = matches!(target, Some(Target::Mob(id))
                if self.mobs.iter().any(|m| m.id == id && m.kind.flags.fire_immune));
            return Some(!immune && remote.tracked_on_fire(entity.id() as i32)?);
        }
        let target = target?;
        match self.native_target_body(target)? {
            Body::Player(p) => Some(
                p.fire_ticks > 0
                    || (self.remote.is_some()
                        && matches!(target, Target::Player)
                        && self.remote.as_ref().is_some_and(|r| r.own_on_fire)),
            ),
            Body::Mob(m) => Some(m.is_on_fire()),
            Body::Other(Target::Stand(id)) => {
                Some(self.armor_stands.iter().find(|s| s.id == id)?.fire_ticks > 0)
            }
            Body::Other(Target::Item(id)) => {
                Some(self.dropped.iter().find(|i| i.id == id)?.fire_ticks > 0)
            }
            Body::Other(_) => None,
        }
    }
    /// `AbstractBoat.getRowingTime`: how far the paddle of `side` (0 left, 1 right) has turned.
    pub(super) fn entity_rowing_time(
        &self,
        entity: EntityRef,
        side: u32,
        partial: f32,
    ) -> Option<f32> {
        let Target::Boat(id) = self.native_entity_read_target(entity)? else {
            return None;
        };
        let boat = self.boats.iter().find(|b| b.id == id)?;
        (side < 2).then(|| boat.rowing_time(side as usize, partial))
    }
    /// `AbstractHorse.getStandAnim`. Camels and llamas never rear.
    pub(super) fn entity_stand_anim(&self, entity: EntityRef, partial: f32) -> Option<f32> {
        use horizon_client::mobs::equine;
        let Target::Mob(id) = self.native_entity_read_target(entity)? else {
            return None;
        };
        let mob = self.mobs.iter().find(|m| m.id == id)?;
        if !equine::is_equine(mob.species()) {
            return None;
        }
        if !equine::grazes(mob.species()) {
            return Some(0.0);
        }
        let (old, new) = (mob.anim.vo[equine::STAND], mob.anim.v[equine::STAND]);
        Some(old + partial * (new - old))
    }
    /// `EndCrystal.time`, which each side counts for itself.
    pub(super) fn entity_end_crystal_time(&self, entity: EntityRef) -> Option<i32> {
        let Target::Crystal(id) = self.native_entity_read_target(entity)? else {
            return None;
        };
        self.crystals.iter().find(|c| c.id == id).map(|c| c.time)
    }
    /// `ExperienceOrb.getValue`.
    pub(super) fn entity_experience_orb_value(&self, entity: EntityRef) -> Option<i32> {
        let Target::Orb(id) = self.native_entity_read_target(entity)? else {
            return None;
        };
        self.orbs.iter().find(|o| o.id == id).map(|o| o.value)
    }
    /// `Arrow.getColor` without its alpha; None for its -1, no potion effects.
    pub(super) fn entity_arrow_color(&self, entity: EntityRef) -> Option<u32> {
        let Target::Projectile(id) = self.native_entity_read_target(entity)? else {
            return None;
        };
        let arrow = self.creatures.projectiles.iter().find(|p| p.id == id)?;
        let color = if self.is_logical_server() {
            arrow.arrow_effect_color()
        } else {
            arrow.arrow.as_ref()?.effect_color
        };
        (color != -1).then_some(color as u32 & 0xFF_FFFF)
    }
    /// `Entity.fallDistance` of a player or a mob; on a client, the local player's.
    pub(super) fn entity_fall_distance(&self, entity: EntityRef) -> Option<f64> {
        match self.native_own_state_body(entity)? {
            Body::Player(p) => Some(p.fall_distance),
            Body::Mob(m) => Some(m.fall_distance),
            Body::Other(_) => None,
        }
    }
    /// The blocks the entity has walked, times 0.6, as its steps count them (`Entity.moveDist`):
    /// players and mobs on a server, the local player on a client.
    pub(super) fn entity_move_distance(&self, entity: EntityRef) -> Option<f32> {
        match self.native_own_state_body(entity)? {
            Body::Player(p) => Some(p.steps.movement),
            Body::Mob(m) => Some(m.ai.steps.move_dist),
            Body::Other(_) => None,
        }
    }
    /// `Entity.isValid`: the entity is in the level and not removed. A stale handle, a mob queued for
    /// removal and a frame or painting that is gone are not valid.
    pub(super) fn entity_is_valid(&self, entity: EntityRef) -> bool {
        match self.native_entity_target(entity) {
            Some(super::commands::Target::Mob(id)) => {
                self.mobs.iter().any(|m| m.id == id && !m.removed)
            }
            Some(super::commands::Target::Frame(id)) => self.item_frames.iter().any(|f| f.id == id),
            Some(super::commands::Target::Painting(id)) => {
                self.paintings.iter().any(|p| p.id == id)
            }
            Some(_) => true,
            None => false,
        }
    }
    /// Whether the entity is in lava (`Entity.isInLava`): players and mobs.
    pub(super) fn entity_is_in_lava(&self, entity: EntityRef) -> Option<bool> {
        match self.native_own_state_body(entity)? {
            Body::Player(p) => Some(p.is_in_lava()),
            Body::Mob(m) => Some(m.fluids.in_lava),
            Body::Other(_) => None,
        }
    }
    /// The fluids the entity touched at its last fluid update, each with how deep its box is in
    /// it (`IEntityExtension.getFluidTypeHeight`), highest first; empty in no fluid. Players and
    /// mobs: water and lava, the fluids Horizon's entity update tracks. On a client these
    /// are the predicted local player's state or the displayed entity's last fluid update.
    pub(super) fn entity_fluid_heights(&self, entity: EntityRef) -> Option<Vec<(String, f64)>> {
        use horizon_client::motion::{LAVA, WATER};
        Some(
            match self.native_target_body(self.native_entity_read_target(entity)?)? {
                Body::Player(p) => {
                    let mut all = touched_fluids(
                        (p.fluid_height(WATER), p.fluids.was_touching_water),
                        (p.fluid_height(LAVA), p.is_in_lava()),
                    );
                    // A mod fluid has a tracker of its own, source and flowing apart.
                    for t in p.fluids.interaction.trackers() {
                        if let (true, Some(f)) = (t.height > 0.0, t.fluid.mod_fluid()) {
                            add_mod_height(&mut all, f, t.height);
                        }
                    }
                    all.sort_by(|a, b| b.1.total_cmp(&a.1));
                    all
                }
                Body::Mob(m) => {
                    let mut all = touched_fluids(
                        (m.fluids.water, m.fluids.in_water),
                        (m.fluids.lava, m.fluids.in_lava),
                    );
                    for (f, d) in m.fluids.modded.heights.iter().flatten() {
                        add_mod_height(&mut all, *f, *d);
                    }
                    all.sort_by(|a, b| b.1.total_cmp(&a.1));
                    all
                }
                Body::Other(_) => return None,
            },
        )
    }
    /// The fluid at the entity's eyes from its last fluid update
    /// (`IEntityExtension.getFirstEyeInFluidType`): water or lava, none in air. Players and mobs.
    /// On a client this reads its own cached fluid update, without sampling the world again.
    pub(super) fn entity_eye_fluid(&self, entity: EntityRef) -> Option<Option<String>> {
        use horizon_client::motion::{LAVA, WATER};
        Some(
            match self.native_target_body(self.native_entity_read_target(entity)?)? {
                Body::Player(p) => eye_fluid(p.is_eye_in_fluid(WATER), p.is_eye_in_fluid(LAVA))
                    .or_else(|| {
                        let t = p
                            .fluids
                            .interaction
                            .trackers()
                            .iter()
                            .find(|t| t.eyes_inside && t.fluid.mod_fluid().is_some())?;
                        Some(t.fluid.mod_fluid()?.get().id.clone())
                    }),
                Body::Mob(m) => eye_fluid(m.fluids.eye_in_water, m.fluids.eye_in_lava)
                    .or_else(|| Some(m.fluids.modded.eye?.get().id.clone())),
                Body::Other(_) => return None,
            },
        )
    }
    /// Whether the entity's type never burns (`EntityType.fireImmune`):
    /// players and mobs, a mod type by its declaration's `fire_immune`.
    pub(super) fn entity_fire_immune(&self, entity: EntityRef) -> Option<bool> {
        match self.native_entity_body(entity)? {
            Body::Player(_) => Some(false),
            Body::Mob(m) => Some(m.kind.flags.fire_immune),
            Body::Other(_) => None,
        }
    }
    /// `EnderMan.isLookingAtMe(player)` for the mob `entity`: whether `player` stares at it, as
    /// the enderman's own anger check asks: alive, no gaze disguise on the head (the head slot,
    /// or a stack a mod has it wear elsewhere), the look within a cone of 0.025 over the distance
    /// of the mob's eyes, and a line of sight between the eyes. A mod's `enderman_anger`
    /// listener may keep it calm. None for an entity that is no mob, a stale player or a client.
    pub(super) fn entity_is_looking_at_me(
        &self,
        entity: EntityRef,
        player: mod_api::PlayerRef,
    ) -> Option<bool> {
        let Body::Mob(m) = self.native_entity_body(entity)? else {
            return None;
        };
        let viewer = player.entity();
        let (alive, head) = match self.native_entity_target(viewer)? {
            Target::Player => (
                !self.player.as_ref()?.health.dead_or_dying(),
                self.armor[0].as_ref().map(|s| s.item.clone()),
            ),
            Target::Guest(conn) => {
                let guest = self.command_guest(conn)?;
                (!guest.dead, guest.armor[0].as_ref().map(|s| s.item.clone()))
            }
            _ => return None,
        };
        let head = self.gaze_head_of(head, self.extra_worn(viewer.id()));
        let (eye, look) = (
            self.entity_eye_position(viewer)?,
            self.entity_view_vector(viewer)?,
        );
        let world = self.mob_world_base(&[]);
        if !alive
            || !horizon_client::mobs::enderman::looking_at(m, &world, eye, look, head.as_deref())
        {
            return Some(false);
        }
        let mut calm = false;
        if mod_api::__private::listened(mod_api::HookId::EndermanAnger) {
            self.native_enderman_anger(entity, player, &mut calm);
        }
        Some(!calm)
    }
    /// The ticks the entity burns for (`Entity.getRemainingFireTicks`):
    /// players, mobs, armor stands and items.
    pub(super) fn entity_fire_ticks(&self, entity: EntityRef) -> Option<i32> {
        match self.native_entity_body(entity)? {
            Body::Player(p) => Some(p.fire_ticks),
            Body::Mob(m) => Some(m.fire_ticks),
            Body::Other(Target::Stand(id)) => {
                Some(self.armor_stands.iter().find(|s| s.id == id)?.fire_ticks)
            }
            Body::Other(Target::Item(id)) => {
                Some(self.dropped.iter().find(|i| i.id == id)?.fire_ticks)
            }
            Body::Other(_) => None,
        }
    }
    /// `Entity.getPortalCooldown`: a player's own portal state, the falling
    /// block's, a pearl's End gateway state, or the level's for the other
    /// kinds its portal walk carries (zero when it keeps no state for one).
    pub(super) fn entity_portal_cooldown(&self, entity: EntityRef) -> Option<i32> {
        let id = match self.native_entity_target(entity)? {
            // The acting guest's state is in place for its turn (`enter_guest`).
            Target::Player => return Some(self.portals.player.cooldown),
            Target::Guest(conn) => {
                let play = self.lan.as_ref()?.play.get(&conn);
                return Some(play.map_or(0, |p| p.portal.cooldown));
            }
            Target::Falling(id) => {
                return Some(self.falling.iter().find(|f| f.id == id)?.portal.cooldown);
            }
            Target::Projectile(id) => {
                let p = self.creatures.projectiles.iter().find(|p| p.id == id)?;
                if matches!(
                    p.kind,
                    horizon_client::projectiles::ProjectileKind::EnderPearl
                ) {
                    return Some(self.pearl_portal_cooldown(id));
                }
                if !super::nether_portal::is_arrow(p)
                    && !super::nether_portal::is_portal_projectile(p)
                {
                    return None;
                }
                id
            }
            Target::Mob(id)
            | Target::Item(id)
            | Target::Orb(id)
            | Target::Boat(id)
            | Target::Cart(id)
            | Target::Tnt(id)
            | Target::Rocket(id)
            | Target::Trident(id) => id,
            _ => return None,
        };
        Some(self.portals.entities.get(&id).map_or(0, |p| p.cooldown))
    }
    /// `Entity.setPortalCooldown`: writes the value `entity_portal_cooldown`
    /// reads, where that read keeps it — the level's portal state for the
    /// kinds its portal walk carries (mobs, items, experience orbs, boats,
    /// minecarts, primed TNT, fireworks, tridents, arrows and the thrown
    /// items and fireballs a chunk saves). Server-only; a negative value or a
    /// client-side write is refused. A positive value blocks portal entry on
    /// the next tick (and is refilled while the entity stands in a portal);
    /// 0 lets it enter at once. The write refuses a player, an acting guest,
    /// a falling block and an ender pearl: their cooldown lives in a store of
    /// its own (the player and guest portal states, the falling block's saved
    /// field, an End gateway traveller) that this write does not own, so it
    /// needs its own owner decision before it can reach them. False for a kind
    /// the read refuses or a stale handle.
    pub(super) fn entity_set_portal_cooldown(&mut self, entity: EntityRef, ticks: i32) -> bool {
        if ticks < 0 || !self.is_logical_server() {
            return false;
        }
        match self.native_entity_target(entity) {
            Some(Target::Projectile(id)) => {
                let Some(projectile) = self.creatures.projectiles.iter().find(|p| p.id == id)
                else {
                    return false;
                };
                if matches!(
                    projectile.kind,
                    horizon_client::projectiles::ProjectileKind::EnderPearl
                ) || (!super::nether_portal::is_arrow(projectile)
                    && !super::nether_portal::is_portal_projectile(projectile))
                {
                    return false;
                }
                self.portals.entities.entry(id).or_default().cooldown = ticks;
                true
            }
            Some(Target::Mob(id))
            | Some(Target::Item(id))
            | Some(Target::Orb(id))
            | Some(Target::Boat(id))
            | Some(Target::Cart(id))
            | Some(Target::Tnt(id))
            | Some(Target::Rocket(id))
            | Some(Target::Trident(id)) => {
                self.portals.entities.entry(id).or_default().cooldown = ticks;
                true
            }
            _ => false,
        }
    }
    /// Sets the remaining fire ticks (`Entity.setRemainingFireTicks`).
    pub(super) fn entity_set_remaining_fire_ticks(
        &mut self,
        entity: EntityRef,
        ticks: i32,
    ) -> bool {
        // `entity_set_fire_ticks`: a mod may veto or change a rise in fire.
        let ticks = match self.entity_fire_ticks(entity) {
            Some(current) => match self.allowed_fire_ticks(entity, current, ticks) {
                Some(ticks) => ticks,
                None => return false,
            },
            None => ticks,
        };
        match self.native_entity_target(entity) {
            Some(Target::Player) => self.player.as_mut().is_some_and(|p| {
                p.fire_ticks = ticks;
                true
            }),
            Some(Target::Guest(conn)) => self
                .lan
                .as_mut()
                .and_then(|lan| lan.hub.guests.motion_mut(conn))
                .is_some_and(|p| {
                    p.fire_ticks = ticks;
                    true
                }),
            Some(Target::Mob(id)) => self.mobs.iter_mut().find(|m| m.id == id).is_some_and(|m| {
                m.fire_ticks = ticks;
                m.needs_sync = true;
                true
            }),
            Some(Target::Stand(id)) => self
                .armor_stands
                .iter_mut()
                .find(|s| s.id == id)
                .is_some_and(|s| {
                    s.fire_ticks = ticks;
                    true
                }),
            Some(Target::Item(id)) => {
                self.dropped
                    .iter_mut()
                    .find(|i| i.id == id)
                    .is_some_and(|i| {
                        i.fire_ticks = ticks;
                        true
                    })
            }
            _ => false,
        }
    }
    /// Clears positive fire ticks while retaining fire immunity (`Entity.clearFire`).
    pub(super) fn entity_clear_fire(&mut self, entity: EntityRef) -> bool {
        let Some(ticks) = self.entity_fire_ticks(entity) else {
            return false;
        };
        self.entity_set_remaining_fire_ticks(entity, ticks.min(0))
    }
    /// The entity's air (`Entity.getAirSupply`): players and mobs.
    pub(super) fn entity_air_supply(&self, entity: EntityRef) -> Option<i32> {
        match self.native_entity_body(entity)? {
            Body::Player(p) => Some(p.air),
            Body::Mob(m) => Some(m.air),
            Body::Other(_) => None,
        }
    }
    /// Sets the entity's air (`Entity.setAirSupply`).
    pub(super) fn entity_set_air_supply(&mut self, entity: EntityRef, air: i32) -> bool {
        match self.native_entity_target(entity) {
            Some(Target::Player) => match self.player.as_mut() {
                Some(player) => {
                    player.air = air;
                    true
                }
                None => false,
            },
            Some(Target::Guest(conn)) => match self
                .lan
                .as_mut()
                .and_then(|lan| lan.hub.guests.motion_mut(conn))
            {
                Some(player) => {
                    player.air = air;
                    true
                }
                None => false,
            },
            Some(Target::Mob(id)) => match self.mobs.iter_mut().find(|mob| mob.id == id) {
                Some(mob) => {
                    mob.air = air;
                    mob.needs_sync = true;
                    true
                }
                None => false,
            },
            _ => false,
        }
    }
    /// The most air the entity holds (`Entity.getMaxAirSupply`): 300, a
    /// dolphin's 4800, an axolotl's 6000.
    pub(super) fn entity_max_air_supply(&self, entity: EntityRef) -> Option<i32> {
        match self.native_entity_body(entity)? {
            Body::Mob(m) => Some(max_air(Some(m.species()))),
            _ => Some(max_air(None)),
        }
    }
    /// Whether the mob makes no sounds (`Entity.isSilent`, its `Silent`
    /// tag); false for a player.
    pub(super) fn entity_is_silent(&self, entity: EntityRef) -> Option<bool> {
        match self.native_entity_body(entity)? {
            Body::Player(_) => Some(false),
            Body::Mob(m) => Some(m.silent),
            Body::Other(_) => None,
        }
    }
    /// Silences the mob or lets it make sounds again (`Entity.setSilent`).
    /// False for the other kinds.
    pub(super) fn entity_set_silent(&mut self, entity: EntityRef, silent: bool) -> bool {
        let Some(Target::Mob(id)) = self.native_entity_target(entity) else {
            return false;
        };
        match self.mobs.iter_mut().find(|m| m.id == id) {
            Some(m) => {
                m.silent = silent;
                true
            }
            None => false,
        }
    }
    /// Whether the entity's model is hidden (`Entity.isInvisible`): the
    /// invisibility effect on a player or a mob, a mob's, an armor stand's or an
    /// item frame's flag.
    pub(super) fn entity_is_invisible(&self, entity: EntityRef) -> Option<bool> {
        match self.native_entity_read_target(entity)? {
            Target::Player => Some(
                self.potions.effects.get("invisibility").is_some()
                    || self.remote.as_ref().is_some_and(|r| r.own_invisible),
            ),
            Target::Guest(conn) => Some(
                self.command_guest(conn)?
                    .effects
                    .get("invisibility")
                    .is_some(),
            ),
            Target::Mob(id) => {
                let m = self.mobs.iter().find(|m| m.id == id)?;
                Some(m.is_invisible())
            }
            Target::Stand(id) => Some(self.armor_stands.iter().find(|s| s.id == id)?.invisible),
            Target::Frame(id) => Some(self.item_frames.iter().find(|f| f.id == id)?.invisible),
            _ => None,
        }
    }
    /// What the entity shows that only its own kind has ([`EntityShown`]).
    pub(super) fn entity_shown(&self, entity: EntityRef, partial: f32) -> Option<EntityShown> {
        let item = |stack: Option<&ItemStack>| {
            let stack = stack.filter(|s| s.count > 0 && &*s.item != "minecraft:air");
            EntityShown::Item(stack.and_then(|s| s.try_into_api().ok()))
        };
        let block = |state: Option<BlockStateId>| {
            let state = state.filter(|s| !self.res.facts().is_air(*s));
            EntityShown::Block(state.and_then(|s| s.try_into_api().ok()))
        };
        if self.is_logical_server() {
            if let Some(display) = self.display(entity) {
                return match self.display_kind(display)? {
                    mod_api::DisplayKind::Block => Some(block(self.display_block_state(display))),
                    mod_api::DisplayKind::Item => Some(item(self.display_item(display).as_ref())),
                    _ => None,
                };
            }
        } else if self.native_client_tracked(entity).is_some()
            && let Some(display) = self.text_displays.get(&(entity.id() as i32))
        {
            use super::text_displays::Shows;
            let (shows, state, stack) = display.shown_content();
            return match shows {
                Shows::Block => Some(block(state)),
                Shows::Item => Some(item(stack)),
                Shows::Text => None,
            };
        }
        match self.native_entity_read_target(entity)? {
            Target::Item(id) => Some(item(Some(&self.dropped.iter().find(|i| i.id == id)?.stack))),
            Target::Frame(id) => {
                let frame = self.item_frames.iter().find(|f| f.id == id)?;
                Some(item(frame.item.as_ref()))
            }
            Target::Projectile(id) => {
                let thrown = self.creatures.projectiles.iter().find(|p| p.id == id)?;
                match &thrown.arrow {
                    // A client keeps a plain arrow for any kind: its server sends no stack.
                    Some(arrow) if arrow.spectral => {
                        Some(item(Some(&ItemStack::new("minecraft:spectral_arrow", 1))))
                    }
                    Some(arrow) => Some(item(Some(&arrow.pickup_item))),
                    None => thrown.shown_item().map(|stack| item(Some(&stack))),
                }
            }
            Target::Cart(id) => {
                let cart = self.carts.iter().find(|c| c.id == id)?;
                Some(block(self.display_state(cart)))
            }
            Target::Falling(id) => {
                Some(block(Some(self.falling.iter().find(|f| f.id == id)?.state)))
            }
            Target::Tnt(id) => {
                let tnt = self.tnts.iter().find(|t| t.id == id)?;
                Some(EntityShown::Fuse(tnt.fuse as i32))
            }
            Target::Mob(id) => {
                let mob = self.mobs.iter().find(|m| m.id == id)?;
                Some(match mob.species() {
                    Species::Creeper => EntityShown::Swelling(
                        horizon_client::mobs::render::creeper_swelling(mob, partial),
                    ),
                    Species::Enderman => block(mob.extra.carried),
                    Species::GlowSquid => {
                        EntityShown::DarkTicks(horizon_client::mobs::aquatic::dark_ticks(mob))
                    }
                    Species::Slime | Species::MagmaCube | Species::SulfurCube => {
                        EntityShown::Squish(horizon_client::mobs::cube::squish(mob, partial))
                    }
                    Species::Guardian | Species::ElderGuardian => {
                        let beam = horizon_client::mobs::guardian::beam(mob, partial);
                        let target = beam.and(mob.ai.target).and_then(|target| match target {
                            Who::Mob(id) => Some(id),
                            Who::Player => match &self.lan {
                                Some(host) if host.mob_players.contains_key(&id) => host
                                    .hub
                                    .guest(host.mob_players[&id])
                                    .map(|guest| guest.entity_id as u32),
                                _ => Some(self.own_entity_id() as u32),
                            },
                        });
                        EntityShown::Beam {
                            target,
                            scale: beam.map_or(0.0, |(_, scale)| scale),
                        }
                    }
                    _ => return None,
                })
            }
            _ => None,
        }
    }
    /// Whether the mob does `act` now ([`mod_api::MobAct`]).
    pub(super) fn entity_mob_act(&self, entity: EntityRef, act: mod_api::MobAct) -> Option<bool> {
        use horizon_client::mobs::{bat, fox};
        use mod_api::MobAct as A;
        let Target::Mob(id) = self.native_entity_read_target(entity)? else {
            return None;
        };
        let mob = self.mobs.iter().find(|m| m.id == id)?;
        match (act, mob.species()) {
            (A::Resting, Species::Bat) => Some(bat::resting(mob)),
            (A::Sleeping, Species::Fox) => Some(fox::flag(mob, fox::SLEEPING)),
            (A::Lying, Species::Cat)
            | (A::Ignited, Species::Creeper)
            | (A::Charging, Species::Vex) => Some(mob.extra.flag),
            _ => None,
        }
    }
    /// Sets the entity's frozen ticks (`Entity.setTicksFrozen`).
    pub(super) fn entity_set_ticks_frozen(&mut self, entity: EntityRef, ticks: i32) -> bool {
        match self.native_entity_target(entity) {
            Some(Target::Player) => self.player.as_mut().is_some_and(|p| {
                p.ticks_frozen = ticks;
                true
            }),
            Some(Target::Guest(conn)) => self
                .lan
                .as_mut()
                .and_then(|lan| lan.hub.guests.motion_mut(conn))
                .is_some_and(|p| {
                    p.ticks_frozen = ticks;
                    true
                }),
            Some(Target::Mob(id)) => self.mobs.iter_mut().find(|m| m.id == id).is_some_and(|m| {
                m.ticks_frozen = ticks;
                m.needs_sync = true;
                true
            }),
            _ => false,
        }
    }
    /// Returns the mob's persistent glowing tag (`Entity.hasGlowingTag`); on a client, whether the
    /// entity glows now (`Entity.isCurrentlyGlowing`).
    pub(super) fn entity_glowing(&self, entity: EntityRef) -> Option<bool> {
        if !self.is_logical_server() {
            return Some(match self.native_client_entity_target(entity) {
                Some(Target::Player) => self.own_glowing(),
                Some(Target::Mob(id)) => {
                    let mob = self.mobs.iter().find(|m| m.id == id)?;
                    mob.is_currently_glowing()
                }
                _ => {
                    self.native_client_tracked(entity)?;
                    self.tracked_entity_glowing(entity.id())
                }
            });
        }
        match self.native_entity_body(entity)? {
            Body::Mob(m) => Some(m.glowing),
            _ => None,
        }
    }
    /// Returns the mob's no-gravity flag (`Entity.isNoGravity`).
    pub(super) fn entity_no_gravity(&self, entity: EntityRef) -> Option<bool> {
        match self.native_entity_body(entity)? {
            Body::Mob(m) => Some(m.no_gravity),
            _ => None,
        }
    }
    /// `Entity.boardingCooldown`: a mob's own count, a player's always 0.
    pub(super) fn entity_boarding_cooldown(&self, entity: EntityRef) -> Option<i32> {
        match self.native_entity_target(entity)? {
            Target::Player | Target::Guest(_) => Some(0),
            Target::Mob(id) => Some(
                self.mobs
                    .iter()
                    .find(|m| m.id == id)?
                    .extra
                    .boarding_cooldown,
            ),
            _ => None,
        }
    }
    /// Sets a mob's `Entity.boardingCooldown`.
    pub(super) fn entity_set_boarding_cooldown(&mut self, entity: EntityRef, ticks: i32) -> bool {
        let Some(Target::Mob(id)) = self.native_entity_target(entity) else {
            return false;
        };
        self.mobs.iter_mut().find(|m| m.id == id).is_some_and(|m| {
            m.extra.boarding_cooldown = ticks.max(0);
            true
        })
    }
    /// Returns the entity's frozen ticks (`Entity.getTicksFrozen`).
    pub(super) fn entity_ticks_frozen(&self, entity: EntityRef) -> Option<i32> {
        // A synced count (`DATA_TICKS_FROZEN`): a client reads its own copy, another player's too.
        match self.native_own_state_body(entity) {
            Some(Body::Player(p)) => Some(p.ticks_frozen),
            Some(Body::Mob(m)) => Some(m.ticks_frozen),
            Some(Body::Other(_)) => None,
            None => {
                self.native_client_tracked(entity)?;
                let copy = self.mobs.iter().find(|m| m.id == entity.id())?;
                Some(copy.ticks_frozen)
            }
        }
    }
    /// Ticks the entity has lived (`Entity.tickCount`): mobs, item entities,
    /// experience orbs and minecarts. Wraps as vanilla's `int` does.
    pub(super) fn entity_tick_count(&self, entity: EntityRef) -> Option<i32> {
        // `ServerLevel.tickNonPassenger` counts the tick before `EntityTickEvent.Pre`; the
        // families here count it as they tick.
        let counted = i32::from(self.creatures.in_tick_pre == Some(entity.id()));
        let ticks: i32 = match self.native_entity_read_target(entity)? {
            Target::Mob(id) => self.mobs.iter().find(|m| m.id == id)?.age as i32,
            // A client keeps no count for the others.
            _ if !self.is_logical_server() => return None,
            Target::Item(id) => self.dropped.iter().find(|i| i.id == id)?.ticks as i32,
            Target::Orb(id) => self.orbs.iter().find(|o| o.id == id)?.ticks as i32,
            Target::Cart(id) => self.carts.iter().find(|c| c.id == id)?.tick_count,
            _ => return None,
        };
        Some(ticks.wrapping_add(counted))
    }
    /// Sets the mob's persistent glowing tag (`Entity.setGlowingTag`). Returns false for players and guests.
    pub(super) fn entity_set_glowing(&mut self, entity: EntityRef, glowing: bool) -> bool {
        let Some(Target::Mob(id)) = self.native_entity_target(entity) else {
            return false;
        };
        self.mobs.iter_mut().find(|m| m.id == id).is_some_and(|m| {
            m.glowing = glowing;
            m.needs_sync = true;
            true
        })
    }
    /// Explodes an entity now, as its own explosion would: primed TNT explodes where it
    /// stands with its power (`PrimedTnt.explode`), and a creeper is lit and explodes at once
    /// (`Creeper.explodeCreeper`). The entity is gone after its explosion. False for a stale
    /// handle, a kind that does not explode, or when the explosion itself fails.
    pub(super) fn entity_detonate(&mut self, entity: EntityRef) -> bool {
        match self.native_entity_target(entity) {
            Some(Target::Tnt(id)) => {
                let Some(i) = self.tnts.iter().position(|t| t.id == id) else {
                    return false;
                };
                self.explode_primed_tnt(i).is_ok()
            }
            Some(Target::Mob(id)) => {
                let mut events = Vec::new();
                let Some(mob) = self
                    .mobs
                    .iter_mut()
                    .find(|m| m.id == id && m.species() == Species::Creeper)
                else {
                    return false;
                };
                // Creeper.ignite: the fuse is lit, and the swell is at its end.
                mob.swell = mob.max_swell;
                mob.extra.flag = true;
                horizon_client::mobs::hostile::creeper_tick(mob, &mut events);
                self.mobs.retain(|m| m.id != id);
                self.handle_mob_events(events).is_ok()
            }
            _ => false,
        }
    }

    /// `PrimedTnt.setFuse` (Paper's `TNTPrimed#setFuseTicks`): the ticks left before this primed TNT
    /// explodes. False for a negative count, a stale handle or an entity that is not primed TNT.
    pub(super) fn entity_set_fuse(&mut self, entity: EntityRef, ticks: i32) -> bool {
        if ticks < 0 {
            return false;
        }
        let Some(Target::Tnt(id)) = self.native_entity_target(entity) else {
            return false;
        };
        self.tnts.iter_mut().find(|t| t.id == id).is_some_and(|t| {
            t.fuse = ticks;
            true
        })
    }
    /// Sets the mob's no-gravity flag (`Entity.setNoGravity`). Returns false for players and guests.
    pub(super) fn entity_set_no_gravity(&mut self, entity: EntityRef, no_gravity: bool) -> bool {
        let Some(Target::Mob(id)) = self.native_entity_target(entity) else {
            return false;
        };
        self.mobs.iter_mut().find(|m| m.id == id).is_some_and(|m| {
            m.no_gravity = no_gravity;
            m.needs_sync = true;
            true
        })
    }
    /// Sets the entity's shared invisibility flag (`Entity.setInvisible`). Returns false for players and guests.
    pub(super) fn entity_set_invisible(&mut self, entity: EntityRef, invisible: bool) -> bool {
        match self.native_entity_target(entity) {
            Some(Target::Mob(id)) => self.mobs.iter_mut().find(|m| m.id == id).is_some_and(|m| {
                m.invisible = invisible;
                m.needs_sync = true;
                true
            }),
            Some(Target::Stand(id)) => self
                .armor_stands
                .iter_mut()
                .find(|s| s.id == id)
                .is_some_and(|s| {
                    s.invisible = invisible;
                    true
                }),
            _ => false,
        }
    }
    /// The entity's pose (`Entity.getPose`) as `Pose` names it: `standing`,
    /// `crouching`, `swimming`, `sleeping`, a warden's `roaring`... Kinds
    /// with no pose stand.
    /// On a client, any entity it shows: another player's from its synced `DATA_POSE`.
    pub(super) fn entity_pose(&self, entity: EntityRef) -> Option<&'static str> {
        let server = self.is_logical_server();
        let body = if server {
            self.native_entity_body(entity)?
        } else {
            self.native_target_body(self.native_client_entity_target(entity)?)?
        };
        Some(match body {
            Body::Player(p) => player_pose(p.pose),
            Body::Mob(m)
                if !server && matches!(&*m.kind.id, "minecraft:player" | "minecraft:mannequin") =>
            {
                POSES.get(usize::from(m.extra.synced_pose)).copied()?
            }
            Body::Mob(m) => POSES.get(usize::from(sync::pose_id(m))).copied()?,
            Body::Other(_) => POSES[0],
        })
    }
}

/// `(fluid, height)` for each fluid `(height, touched)` the entity touched, highest first;
/// water before lava at the same height (`getMaxHeightFluidType`'s order).
fn touched_fluids(water: (f64, bool), lava: (f64, bool)) -> Vec<(String, f64)> {
    let mut heights: Vec<(String, f64)> = [("minecraft:water", water), ("minecraft:lava", lava)]
        .into_iter()
        .filter(|(_, (_, touched))| *touched)
        .map(|(fluid, (height, _))| (fluid.to_owned(), height))
        .collect();
    // A stable sort keeps water first in a tie.
    heights.sort_by(|a, b| b.1.total_cmp(&a.1));
    heights
}

/// Adds a mod fluid's height, merging its source and flowing trackers by the larger.
fn add_mod_height(all: &mut Vec<(String, f64)>, f: horizon_world::fluid::ModFluid, height: f64) {
    let id = f.get().id.clone();
    match all.iter_mut().find(|(n, _)| *n == id) {
        Some(e) => e.1 = e.1.max(height),
        None => all.push((id, height)),
    }
}

/// The first fluid at the eyes: water, then lava, as the trackers are kept.
fn eye_fluid(water: bool, lava: bool) -> Option<String> {
    let fluid = if water {
        Some("minecraft:water")
    } else {
        lava.then_some("minecraft:lava")
    };
    fluid.map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reads' order: highest first, water before lava in a tie, an untouched fluid left
    /// out even with a height, and nothing for an entity in neither.
    #[test]
    fn fluid_reads_list_the_touched_fluids_highest_first() {
        let (water, lava) = ("minecraft:water".to_owned(), "minecraft:lava".to_owned());
        assert_eq!(
            touched_fluids((0.5, true), (1.25, true)),
            [(lava.clone(), 1.25), (water.clone(), 0.5)]
        );
        assert_eq!(
            touched_fluids((0.75, true), (0.75, true)),
            [(water.clone(), 0.75), (lava.clone(), 0.75)]
        );
        assert_eq!(
            touched_fluids((0.4, true), (0.2, false)),
            [(water.clone(), 0.4)]
        );
        assert!(touched_fluids((0.0, false), (0.0, false)).is_empty());
        assert_eq!(eye_fluid(true, true), Some(water));
        assert_eq!(eye_fluid(false, true), Some(lava));
        assert_eq!(eye_fluid(false, false), None);
    }

    #[test]
    fn poses_keep_vanillas_ids() {
        assert_eq!(POSES[usize::from(sync::SITTING)], "sitting");
        assert_eq!(POSES[usize::from(sync::INHALING)], "inhaling");
        for pose in [
            Pose::Standing,
            Pose::Crouching,
            Pose::Swimming,
            Pose::FallFlying,
            Pose::SpinAttack,
            Pose::Sleeping,
        ] {
            let id = POSES.iter().position(|p| *p == player_pose(pose));
            assert_eq!(id.map(|i| Pose::from_id(i as i32)), Some(pose));
        }
    }

    #[test]
    #[ignore = "daily"]
    fn mob_setters_update_stored_state() {
        use super::super::native_entity_refs::tests::with_game;
        use horizon_core::geometry::Vec3;
        with_game(|game| {
            game.options.dedicated = Some(Vec::new());
            let kind = game
                .res
                .mob_types()
                .get("minecraft:zombie")
                .unwrap()
                .clone();
            game.mobs.push(Mob::new(42, kind, Vec3::ZERO, 0.0));
            let entity = game.entity(42).unwrap();
            assert!(entity.set_air_supply(game, -7));
            assert_eq!(game.mobs[0].air, -7);
            assert!(entity.set_remaining_fire_ticks(game, 37));
            assert_eq!(game.mobs[0].fire_ticks, 37);
            assert!(entity.clear_fire(game));
            assert_eq!(game.mobs[0].fire_ticks, 0);
            assert!(game.entity_set_remaining_fire_ticks(entity, -12));
            assert!(game.entity_clear_fire(entity));
            assert_eq!(game.mobs[0].fire_ticks, -12);
            assert!(entity.set_ticks_frozen(game, 31));
            assert_eq!(game.mobs[0].ticks_frozen, 31);
            assert!(entity.set_invisible(game, true));
            assert!(game.mobs[0].invisible);
            game.mobs[0].add_effect("minecraft:invisibility", 100, 0);
            assert!(entity.set_invisible(game, false));
            assert_eq!(entity.is_invisible(game), Some(false));
            assert!(entity.set_glowing(game, true));
            assert!(game.mobs[0].glowing);
            assert!(entity.set_no_gravity(game, true));
            assert!(game.mobs[0].no_gravity);
            assert!(game.mobs[0].needs_sync);
        });
    }

    fn with_player(test: impl FnOnce(&mut Game<'_>, EntityRef)) {
        use super::super::native_entity_refs::tests::with_game;
        use horizon_core::geometry::Vec3;
        with_game(|game| {
            game.options.dedicated = Some(Vec::new());
            game.player = Some(PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
            crate::game::native_entity_refs::tests::bind_local_player(game, 20, 123);
            let player = game.entity(20).unwrap();
            test(game, player);
        });
    }

    #[test]
    #[ignore = "daily"]
    fn fire_ticks_reads_supported_entities_and_refuses_others() {
        use horizon_client::entities::ArmorStand;
        use horizon_client::items::ItemStack;
        use horizon_core::geometry::Vec3;
        use mod_api::WorldEpoch;

        with_player(|game, player| {
            game.player.as_mut().unwrap().fire_ticks = 0;
            assert_eq!(player.fire_ticks(game), Some(0));
            game.player.as_mut().unwrap().fire_ticks = -12;
            assert_eq!(player.fire_ticks(game), Some(-12));

            let kind = game
                .res
                .mob_types()
                .get("minecraft:zombie")
                .unwrap()
                .clone();
            game.mobs.push(Mob::new(42, kind, Vec3::ZERO, 0.0));
            game.mobs[0].fire_ticks = 37;
            let mob = game.entity(42).unwrap();
            assert_eq!(mob.fire_ticks(game), Some(37));

            game.armor_stands.push(ArmorStand::new(43, Vec3::ZERO, 0.0));
            game.armor_stands[0].fire_ticks = 23;
            let stand = game.entity(43).unwrap();
            assert_eq!(stand.fire_ticks(game), Some(23));

            game.spawn_item(
                ItemStack {
                    item: "minecraft:stone".into(),
                    count: 1,
                    damage: 0,
                    extra: None,
                },
                [0.0; 3],
                [0.0; 3],
                0,
            );
            game.dropped[0].fire_ticks = 19;
            let item = game.entity(game.dropped[0].id).unwrap();
            assert_eq!(item.fire_ticks(game), Some(19));

            game.boats.push(super::super::boats::Boat::new(
                44,
                "oak".into(),
                Vec3::ZERO,
                0.0,
            ));
            let boat = game.entity(44).unwrap();
            assert_eq!(boat.fire_ticks(game), None);
            let stale = EntityRef::new(WorldEpoch::new(mob.epoch().get() + 1), mob.id());
            assert_eq!(stale.fire_ticks(game), None);
        });
    }

    #[test]
    #[ignore = "daily"]
    fn tick_count_reads_supported_entities_and_refuses_others() {
        use super::super::minecarts::{CartKind, Minecart};
        use horizon_client::entities::ExperienceOrb;
        use horizon_client::items::ItemStack;
        use horizon_core::geometry::Vec3;
        use mod_api::WorldEpoch;

        with_player(|game, player| {
            assert_eq!(player.tick_count(game), None);

            let kind = game
                .res
                .mob_types()
                .get("minecraft:zombie")
                .unwrap()
                .clone();
            game.mobs.push(Mob::new(42, kind, Vec3::ZERO, 0.0));
            game.mobs[0].age = 2401;
            game.mobs[0].extra.age = -24000;
            let mob = game.entity(42).unwrap();
            assert_eq!(mob.tick_count(game), Some(2401));

            game.spawn_item(
                ItemStack {
                    item: "minecraft:stone".into(),
                    count: 1,
                    damage: 0,
                    extra: None,
                },
                [0.0; 3],
                [0.0; 3],
                0,
            );
            game.dropped[0].ticks = 77;
            game.dropped[0].age = 5000;
            let item = game.entity(game.dropped[0].id).unwrap();
            assert_eq!(item.tick_count(game), Some(77));

            game.orbs.push(ExperienceOrb {
                attachment_lifetime: Default::default(),
                fall_distance: 0.0,
                rotation: [0.0, 0.0],
                join: Default::default(),
                section_order: 0,
                id: 43,
                position: Vec3::ZERO,
                previous: Vec3::ZERO,
                velocity: Vec3::ZERO,
                value: 7,
                age: 600,
                on_ground: true,
                count: 1,
                fire_ticks: 0,
                ticks: 21,
                health: 5,
                air: 300,
                no_gravity: true,
                following: None,
            });
            let orb = game.entity(43).unwrap();
            assert_eq!(orb.tick_count(game), Some(21));

            game.carts
                .push(Minecart::new(44, CartKind::Rideable, Vec3::ZERO));
            game.carts.update(0, |c| c.tick_count = 5);
            let cart = game.entity(44).unwrap();
            assert_eq!(cart.tick_count(game), Some(5));

            game.boats.push(super::super::boats::Boat::new(
                45,
                "oak".into(),
                Vec3::ZERO,
                0.0,
            ));
            let boat = game.entity(45).unwrap();
            assert_eq!(boat.tick_count(game), None);
            let stale = EntityRef::new(WorldEpoch::new(mob.epoch().get() + 1), mob.id());
            assert_eq!(stale.tick_count(game), None);
        });
    }

    #[test]
    #[ignore = "daily"]
    fn portal_cooldown_reads_simulated_kinds_and_refuses_others() {
        use super::super::native_guest_turn_tests::with_guests;
        use super::super::{
            Dim, FallingBlock, boats::Boat, fireworks::Rocket, minecarts::CartKind,
            minecarts::Minecart, trident::ThrownTrident,
        };
        use horizon_client::entities::{ArmorStand, ExperienceOrb};
        use horizon_client::items::ItemStack;
        use horizon_client::projectiles::{Projectile, ProjectileKind};
        use horizon_core::{geometry::Vec3, position::BlockPos};
        use mod_api::WorldEpoch;

        with_guests(|game| {
            // Players keep their own state: in place during their turn, beside the hub otherwise.
            let host = game.lan.as_mut().unwrap();
            host.play.entry(12).or_default().portal.cooldown = 7;
            host.play.entry(13).or_default().portal.cooldown = 4;
            game.portals.player.cooldown = 99;
            let (acting, other) = (game.entity(12).unwrap(), game.entity(13).unwrap());
            assert_eq!(acting.portal_cooldown(game), Some(7));
            game.as_guest(12, |game| {
                assert_eq!(acting.portal_cooldown(game), Some(7));
                assert_eq!(other.portal_cooldown(game), Some(4));
            })
            .unwrap();
            assert_eq!(acting.portal_cooldown(game), Some(7));
            assert_eq!(other.portal_cooldown(game), Some(4));

            // A mob counts down from `setPortalCooldown`'s 300 as the level ticks.
            let kind = game.res.mob_types().get("minecraft:cow").unwrap().clone();
            game.mobs.push(Mob::new(40, kind, Vec3::ZERO, 0.0));
            let mob = game.entity(40).unwrap();
            assert_eq!(mob.portal_cooldown(game), Some(0));
            game.set_portal_cooldown(40);
            assert_eq!(mob.portal_cooldown(game), Some(300));
            game.handle_entity_portals();
            assert_eq!(mob.portal_cooldown(game), Some(299));

            // The other kinds the level carries through portals.
            game.spawn_item(
                ItemStack {
                    item: "minecraft:stone".into(),
                    count: 1,
                    damage: 0,
                    extra: None,
                },
                [0.0; 3],
                [0.0; 3],
                0,
            );
            let item = game.dropped[0].id;
            game.orbs.push(ExperienceOrb {
                attachment_lifetime: Default::default(),
                fall_distance: 0.0,
                rotation: [0.0, 0.0],
                join: Default::default(),
                section_order: 0,
                no_gravity: false,
                id: 41,
                position: Vec3::ZERO,
                previous: Vec3::ZERO,
                velocity: Vec3::ZERO,
                value: 1,
                age: 0,
                on_ground: false,
                count: 1,
                fire_ticks: 0,
                ticks: 0,
                health: 5,
                air: 300,
                following: None,
            });
            game.boats
                .push(Boat::new(42, "oak".into(), Vec3::ZERO, 0.0));
            game.carts
                .push(Minecart::new(43, CartKind::Rideable, Vec3::ZERO));
            game.add_primed_tnt(BlockPos::new(0, 64, 0), 0.0, 80, None, None);
            let tnt = game.tnts[0].id;
            let arrow = Projectile::new(
                ProjectileKind::Arrow {
                    base_damage: 2.0,
                    critical: false,
                    effect: None,
                },
                Vec3::ZERO,
                None,
            );
            game.add_projectile(arrow);
            let arrow = game.creatures.projectiles[0].id;
            game.add_projectile(Projectile::new(ProjectileKind::Snowball, Vec3::ZERO, None));
            let snowball = game.creatures.projectiles[1].id;
            game.rockets
                .push(Rocket::remote(44, Vec3::ZERO, Vec3::ZERO));
            game.tridents
                .push(ThrownTrident::remote(45, Vec3::ZERO, 0.0, 0.0));
            // Entity defaults to 300; VehicleEntity overrides it to 10 and
            // Projectile to 2 (`getDimensionChangingDelay` in vanilla 26.3).
            for (id, delay) in [
                (item, 300),
                (41, 300),
                (42, 10),
                (43, 10),
                (tnt, 300),
                (arrow, 2),
                (snowball, 2),
                (44, 2),
                (45, 2),
            ] {
                let entity = game.entity(id).unwrap();
                assert_eq!(entity.portal_cooldown(game), Some(0), "entity {id}");
                game.set_portal_cooldown(id);
                assert_eq!(entity.portal_cooldown(game), Some(delay), "entity {id}");
            }

            // A falling block keeps its own, as its save does.
            let state = game
                .pack
                .assets
                .registry
                .default_state("minecraft:sand")
                .unwrap();
            game.next_entity += 1;
            let falling = game.next_entity;
            game.falling.push(FallingBlock {
                on_ground: false,
                attachment_lifetime: Default::default(),
                rotation: [0.0, 0.0],
                join: Default::default(),
                id: falling,
                state,
                start_pos: BlockPos::default(),
                position: Vec3::ZERO,
                previous: Vec3::ZERO,
                velocity: Vec3::ZERO,
                age: 0,
                no_gravity: false,
                portal: horizon_client::nether_portal::PortalState {
                    cooldown: 25,
                    process: None,
                },
                drop_item: false,
                fall_distance: 0.0,
                stuck: Vec3::ZERO,
                damage: horizon_client::falling_block::Damage::falling("minecraft:sand"),
                saved: None,
            });
            let falling = game.entity(falling).unwrap();
            assert_eq!(falling.portal_cooldown(game), Some(25));

            // No portal cooldown: an armor stand, a wind charge, a stale handle, a parked level.
            game.armor_stands.push(ArmorStand::new(46, Vec3::ZERO, 0.0));
            let stand = game.entity(46).unwrap();
            assert_eq!(stand.portal_cooldown(game), None);
            game.add_projectile(Projectile::new(
                ProjectileKind::WindCharge,
                Vec3::ZERO,
                None,
            ));
            let charge = game.entity(game.creatures.projectiles[2].id).unwrap();
            assert_eq!(charge.portal_cooldown(game), None);
            let stale = EntityRef::new(WorldEpoch::new(mob.epoch().get() + 1), mob.id());
            assert_eq!(stale.portal_cooldown(game), None);
            game.enter_level(Dim::Nether).unwrap();
            assert_eq!(mob.portal_cooldown(game), None);
            game.enter_level(Dim::Overworld).unwrap();
            assert_eq!(mob.portal_cooldown(game), Some(299));
        });
    }

    #[test]
    #[ignore = "daily"]
    fn portal_cooldown_write_blocks_entry_and_counts_down() {
        use super::super::native_entity_refs::tests::with_game;
        use horizon_client::chunk::Chunk;
        use horizon_client::motion::PlayerMotion;
        use horizon_core::geometry::Vec3;
        use std::sync::Arc;

        with_game(|game| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            game.settings.simulation_distance = 4;
            game.settings.render_distance = 12;
            let registry = game.pack.assets.registry;
            let stone = registry.default_state("minecraft:stone").unwrap();
            let portal = registry.default_state("minecraft:nether_portal").unwrap();
            let zombie = game
                .res
                .mob_types()
                .get("minecraft:zombie")
                .unwrap()
                .clone();
            game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 65.0, 8.5)).unwrap());
            for z in [8, 12] {
                game.world.set(0, 63, z, stone).unwrap();
            }
            game.world.set(0, 64, 8, portal).unwrap();
            game.world.set(0, 65, 8, portal).unwrap();
            game.mobs
                .push(Mob::new(40, zombie, Vec3::new(0.5, 64.0, 8.5), 0.0));
            game.load_ticking_neighbourhood(0, 0);
            game.update_chunk_tickets();
            assert!(
                game.entity_ticking_area()(0, 8),
                "the mob's chunk ticks entities"
            );
            let mob = game.entity(40).unwrap();

            // A written positive value blocks the portal: the mob stays, and
            // standing in the portal refills the countdown.
            assert!(mob.set_portal_cooldown(game, 40));
            assert_eq!(mob.portal_cooldown(game), Some(40));
            game.find_entity_portals();
            game.handle_entity_portals();
            assert!(
                game.mobs.iter().any(|m| m.id == 40),
                "the mob stays in its portal"
            );
            let held = mob.portal_cooldown(game).unwrap();
            assert_eq!(
                held,
                horizon_client::nether_portal::ENTITY_DELAY - 1,
                "standing in the portal refills the cooldown before the tick"
            );

            // Out of the portal, the value counts down one per tick.
            game.mobs.iter_mut().find(|m| m.id == 40).unwrap().position =
                Vec3::new(0.5, 64.0, 12.5);
            game.handle_entity_portals();
            assert_eq!(mob.portal_cooldown(game), Some(held - 1));

            // A negative value is refused and leaves the value alone.
            assert!(!mob.set_portal_cooldown(game, -1));
            assert_eq!(mob.portal_cooldown(game), Some(held - 1));

            // 0 lets it enter on the next tick.
            game.mobs.iter_mut().find(|m| m.id == 40).unwrap().position = Vec3::new(0.5, 64.0, 8.5);
            assert!(mob.set_portal_cooldown(game, 0));
            assert_eq!(mob.portal_cooldown(game), Some(0));
            game.find_entity_portals();
            game.handle_entity_portals();
            assert!(
                !game.mobs.iter().any(|m| m.id == 40),
                "0 lets the mob through"
            );
        });
    }

    #[test]
    #[ignore = "daily"]
    fn portal_cooldown_write_is_refused_for_a_player() {
        with_player(|game, player| {
            game.portals.player.cooldown = 7;
            assert!(!player.set_portal_cooldown(game, 40));
            assert_eq!(game.portals.player.cooldown, 7);
            assert_eq!(player.portal_cooldown(game), Some(7));
        });
    }

    #[test]
    #[ignore = "daily"]
    fn portal_cooldown_write_is_refused_for_an_acting_guest() {
        use super::super::native_guest_turn_tests::with_guests;

        with_guests(|game| {
            let host = game.lan.as_mut().unwrap();
            host.play.entry(12).or_default().portal.cooldown = 7;
            let guest = game.entity(12).unwrap();
            assert!(!guest.set_portal_cooldown(game, 40));
            assert_eq!(
                game.lan
                    .as_ref()
                    .unwrap()
                    .play
                    .get(&12)
                    .unwrap()
                    .portal
                    .cooldown,
                7
            );
            assert_eq!(guest.portal_cooldown(game), Some(7));
        });
    }

    #[test]
    #[ignore = "daily"]
    fn portal_cooldown_write_is_refused_for_a_falling_block() {
        use super::super::FallingBlock;
        use super::super::native_entity_refs::tests::with_game;
        use horizon_client::nether_portal::PortalState;
        use horizon_core::{geometry::Vec3, position::BlockPos};

        with_game(|game| {
            let state = game
                .pack
                .assets
                .registry
                .default_state("minecraft:sand")
                .unwrap();
            game.next_entity += 1;
            let id = game.next_entity;
            game.falling.push(FallingBlock {
                on_ground: false,
                attachment_lifetime: Default::default(),
                rotation: [0.0, 0.0],
                join: Default::default(),
                id,
                state,
                start_pos: BlockPos::default(),
                position: Vec3::ZERO,
                previous: Vec3::ZERO,
                velocity: Vec3::ZERO,
                age: 0,
                no_gravity: false,
                portal: PortalState {
                    cooldown: 25,
                    process: None,
                },
                drop_item: false,
                fall_distance: 0.0,
                stuck: Vec3::ZERO,
                damage: horizon_client::falling_block::Damage::falling("minecraft:sand"),
                saved: None,
            });
            let falling = game.entity(id).unwrap();
            assert!(!falling.set_portal_cooldown(game, 40));
            assert_eq!(
                game.falling
                    .iter()
                    .find(|f| f.id == id)
                    .unwrap()
                    .portal
                    .cooldown,
                25
            );
            assert_eq!(falling.portal_cooldown(game), Some(25));
        });
    }

    #[test]
    #[ignore = "daily"]
    fn portal_cooldown_write_is_refused_on_a_client() {
        use super::super::execution_role::ExecutionRole;
        use super::super::native_entity_refs::tests::with_game;
        use horizon_core::geometry::Vec3;
        use horizon_protocol::connection::Pipe;

        with_game(|game| {
            game.options.execution_role = ExecutionRole::Client;
            game.options.dedicated = None;
            let (client, _server) = Pipe::pair();
            game.connect_local(client, "PortalWriteTest").unwrap();
            let remote = game.remote.as_mut().unwrap();
            remote.logged_in = true;
            remote.entity_id = 7;
            remote.profile = 42;
            game.player = Some(PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
            game.spawn_entity(15, "minecraft:pig", [2.0, 0.0, 0.0], [0.0; 3]);
            // A handle this client really shows, so the refusal is the client
            // side's and not a fabricated id that never resolved.
            let entity = game.entity(15).unwrap();
            assert!(
                entity.position(game).is_some(),
                "the handle is live on this client"
            );
            assert!(!entity.set_portal_cooldown(game, 5));
            assert!(!entity.set_portal_cooldown(game, 0));
        });
    }

    #[test]
    #[ignore = "daily"]
    fn portal_cooldown_write_reaches_an_item() {
        use super::super::native_entity_refs::tests::with_game;
        use horizon_client::items::ItemStack;

        with_game(|game| {
            game.spawn_item(
                ItemStack {
                    item: "minecraft:stone".into(),
                    count: 1,
                    damage: 0,
                    extra: None,
                },
                [0.0; 3],
                [0.0; 3],
                0,
            );
            let item = game.entity(game.dropped[0].id).unwrap();
            assert!(item.set_portal_cooldown(game, 40));
            assert_eq!(item.portal_cooldown(game), Some(40));
        });
    }

    #[test]
    #[ignore = "daily"]
    fn portal_cooldown_write_reaches_an_arrow() {
        use super::super::native_entity_refs::tests::with_game;
        use horizon_client::projectiles::{Projectile, ProjectileKind};
        use horizon_core::geometry::Vec3;

        with_game(|game| {
            game.add_projectile(Projectile::new(
                ProjectileKind::Arrow {
                    base_damage: 2.0,
                    critical: false,
                    effect: None,
                },
                Vec3::ZERO,
                None,
            ));
            let arrow = game.entity(game.creatures.projectiles[0].id).unwrap();
            assert!(arrow.set_portal_cooldown(game, 40));
            assert_eq!(arrow.portal_cooldown(game), Some(40));
        });
    }

    #[test]
    #[ignore = "daily"]
    fn portal_cooldown_write_is_refused_for_a_non_portal_projectile() {
        use super::super::native_entity_refs::tests::with_game;
        use horizon_client::projectiles::{Projectile, ProjectileKind};
        use horizon_core::geometry::Vec3;

        with_game(|game| {
            game.add_projectile(Projectile::new(
                ProjectileKind::WindCharge,
                Vec3::ZERO,
                None,
            ));
            let charge = game.entity(game.creatures.projectiles[0].id).unwrap();
            assert!(!charge.set_portal_cooldown(game, 40));
            assert_eq!(charge.portal_cooldown(game), None);
        });
    }

    #[test]
    #[ignore = "daily"]
    fn player_invisibility_write_is_refused() {
        with_player(|game, player| assert!(!player.set_invisible(game, true)));
    }

    #[test]
    #[ignore = "daily"]
    fn player_glowing_write_is_refused() {
        with_player(|game, player| assert!(!player.set_glowing(game, true)));
    }

    /// A mod reads and writes a mob's boarding cooldown; a player's is always 0 and refuses.
    #[test]
    #[ignore = "daily"]
    fn boarding_cooldown_is_a_mobs_and_zero_for_a_player() {
        with_player(|game, player| {
            assert_eq!(player.boarding_cooldown(game), Some(0));
            assert!(!player.set_boarding_cooldown(game, 30));
            let kind = game
                .res
                .mob_types()
                .get("minecraft:zombie")
                .unwrap()
                .clone();
            game.mobs.push(horizon_client::mobs::Mob::new(
                31,
                kind,
                horizon_core::geometry::Vec3::ZERO,
                0.0,
            ));
            let mob = game.entity(31).unwrap();
            assert_eq!(mob.boarding_cooldown(game), Some(0));
            assert!(mob.set_boarding_cooldown(game, 60));
            assert_eq!(mob.boarding_cooldown(game), Some(60));
            assert!(mob.set_boarding_cooldown(game, -5));
            assert_eq!(mob.boarding_cooldown(game), Some(0));
        });
    }

    #[test]
    #[ignore = "daily"]
    fn player_no_gravity_write_is_refused() {
        with_player(|game, player| assert!(!player.set_no_gravity(game, true)));
    }

    #[test]
    #[ignore = "daily"]
    fn player_frozen_write_updates_server_state() {
        with_player(|game, player| {
            assert!(player.set_ticks_frozen(game, 53));
            assert_eq!(game.player.as_ref().unwrap().ticks_frozen, 53);
        });
    }

    #[test]
    #[ignore = "daily"]
    fn secondary_use_reads_reachable_client_handles_and_keeps_server_flags() {
        use super::super::execution_role::ExecutionRole;
        use horizon_core::geometry::Vec3;
        use horizon_protocol::connection::Pipe;

        use winit::keyboard::KeyCode;
        super::super::native_entity_refs::tests::with_game(|game| {
            game.options.execution_role = ExecutionRole::Client;
            game.options.dedicated = None;
            let (client, _server) = Pipe::pair();
            game.connect_local(client, "SneakReadTest").unwrap();
            // The joined client's state; the local-player and entity constructors must both
            // resolve it, not just a hand-built entity id accepted by an unreachable stub.
            let remote = game.remote.as_mut().unwrap();
            remote.logged_in = true;
            remote.entity_id = 7;
            remote.profile = 42;
            game.player = Some(PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
            let local = game.local_player().unwrap();
            let entity = game.entity(7).unwrap();
            assert_eq!(local.entity(), entity);
            game.keys.insert(KeyCode::ShiftLeft);
            assert!(!game.player.as_ref().unwrap().shift_key_down);
            assert_eq!(entity.is_shift_key_down(game), Some(true));
            game.keys.clear();
            game.player.as_mut().unwrap().shift_key_down = true;
            assert_eq!(
                entity.is_shift_key_down(game),
                Some(false),
                "live secondary use, not last tick's body flag"
            );
            let stale = EntityRef::new(mod_api::WorldEpoch::new(0), 7);
            assert_eq!(stale.is_shift_key_down(game), None);
            game.remote.as_mut().unwrap().logged_in = false;
            assert!(game.local_player().is_none());
            assert_eq!(entity.is_shift_key_down(game), None);
        });
        with_player(|game, player| {
            game.keys.clear();
            game.player.as_mut().unwrap().shift_key_down = true;
            assert_eq!(
                player.is_shift_key_down(game),
                Some(true),
                "server keeps its semantic entity flag"
            );
        });
    }

    #[test]
    #[ignore = "daily"]
    fn client_fluid_reads_use_cached_local_and_tracked_bodies() {
        use super::super::{
            native_client_session::tests::logged_client,
            native_entity_refs::tests::with_client_game,
        };
        use horizon_core::geometry::Vec3;
        use horizon_protocol::packets::play;

        with_client_game(|game| {
            let _server = logged_client(game);
            game.player = Some(PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
            let local = game.entity(7).unwrap();
            let host = &*game as &dyn mod_api::ClientHost;
            assert_eq!(local.fluid_heights(host), Some(Vec::new()));
            assert_eq!(local.eye_fluid(host), Some(None));

            game.spawn_entity(15, "minecraft:zombie", [2.0, 0.0, 0.0], [0.0; 3]);
            let zombie = game.entity(15).unwrap();
            // No water or lava in the world: these answers must come from the last
            // client fluid update, without a fresh world query or a server body.
            for (water, lava, eye_water, eye_lava, expected, eye) in [
                (
                    0.75,
                    0.0,
                    true,
                    false,
                    vec![("minecraft:water".to_owned(), 0.75)],
                    Some("minecraft:water"),
                ),
                (
                    0.0,
                    0.5,
                    false,
                    false,
                    vec![("minecraft:lava".to_owned(), 0.5)],
                    None,
                ),
                (
                    0.25,
                    1.5,
                    false,
                    true,
                    vec![
                        ("minecraft:lava".to_owned(), 1.5),
                        ("minecraft:water".to_owned(), 0.25),
                    ],
                    Some("minecraft:lava"),
                ),
                (0.0, 0.0, false, false, Vec::new(), None),
            ] {
                let fluids = &mut game.mobs.iter_mut().find(|m| m.id == 15).unwrap().fluids;
                fluids.water = water;
                fluids.lava = lava;
                fluids.in_water = water > 0.0;
                fluids.in_lava = lava > 0.0;
                fluids.eye_in_water = eye_water;
                fluids.eye_in_lava = eye_lava;
                let host = &*game as &dyn mod_api::ClientHost;
                assert_eq!(zombie.fluid_heights(host), Some(expected));
                assert_eq!(zombie.eye_fluid(host), Some(eye.map(str::to_owned)));
            }
            game.spawn_entity(16, "minecraft:armor_stand", [2.0, 0.0, 0.0], [0.0; 3]);
            let stand = game.entity(16).unwrap();
            let host = &*game as &dyn mod_api::ClientHost;
            assert_eq!(stand.fluid_heights(host), None);
            assert_eq!(stand.eye_fluid(host), None);
            let stale = EntityRef::new(mod_api::WorldEpoch::new(0), 15);
            assert_eq!(stale.fluid_heights(host), None);
            assert_eq!(stale.eye_fluid(host), None);
            game.handle_packet(play::Clientbound::RemoveEntities(play::RemoveEntities {
                ids: vec![15],
            }))
            .unwrap();
            assert_eq!(
                zombie.fluid_heights(&*game as &dyn mod_api::ClientHost),
                None
            );
            assert_eq!(zombie.eye_fluid(&*game as &dyn mod_api::ClientHost), None);
            game.remote.as_mut().unwrap().logged_in = false;
            assert_eq!(
                local.fluid_heights(&*game as &dyn mod_api::ClientHost),
                None
            );
            assert_eq!(local.eye_fluid(&*game as &dyn mod_api::ClientHost), None);
        });
    }

    #[test]
    fn max_air_follows_the_species() {
        assert_eq!(max_air(None), 300);
        assert_eq!(max_air(Some(Species::Dolphin)), 4800);
        assert_eq!(max_air(Some(Species::Axolotl)), 6000);
        assert_eq!(max_air(Some(Species::Zombie)), 300);
    }
}

/// `with_game` with a mod present: without any, a join is never announced and its entity never
/// gets its id (`flush_joins` returns early).
#[cfg(test)]
fn with_a_mod_present(test: impl FnOnce(&mut crate::game::Game<'_>)) {
    struct Present;
    #[mod_api::__subscriptions]
    impl mod_api::Hooks for Present {}
    mod_platform::testing::with_mods(
        vec![mod_api::ModEntry::new("present", Box::new(Present))].into(),
        || super::native_entity_refs::tests::with_game(test),
    );
}

#[cfg(test)]
mod detonate_tests {
    use super::with_a_mod_present as with_game;
    use horizon_client::mobs::Mob;
    use horizon_core::geometry::Vec3;

    #[test]
    #[ignore = "daily"]
    fn entity_detonate_explodes_primed_tnt_and_refuses_a_zombie() {
        with_game(|game| {
            game.options.dedicated = Some(Vec::new());
            game.tnts.push(super::super::tnt::PrimedTnt {
                attachment_lifetime: Default::default(),
                rotation: [0.0, 0.0],
                join: Default::default(),
                id: 0,
                position: Vec3::ZERO,
                previous: Vec3::ZERO,
                velocity: Vec3::ZERO,
                fuse: 80,
                on_ground: false,
                in_water: false,
                stuck: Vec3::ZERO,
                fall_distance: 0.0,
                owner: None,
                guest: None,
                no_gravity: false,
                power: 4.0,
                used_portal: false,
                block_state: None,
            });
            game.native_joins_flush(false, 0);
            game.native_joins_flush(false, 0);
            let id = game.tnts.last().unwrap().id;
            let entity = game.entity(id).unwrap();
            assert!(game.entity_detonate(entity));
            assert!(game.tnts.is_empty());
            let kind = game
                .res
                .mob_types()
                .get("minecraft:zombie")
                .unwrap()
                .clone();
            game.mobs.push(Mob::new(42, kind, Vec3::ZERO, 0.0));
            let zombie = game.entity(42).unwrap();
            assert!(!game.entity_detonate(zombie));
            assert_eq!(game.mobs.len(), 1);
        });
    }
}

#[cfg(test)]
mod fuse_tests {
    use super::with_a_mod_present as with_game;
    use horizon_core::geometry::Vec3;

    #[test]
    #[ignore = "daily"]
    fn entity_set_fuse_writes_primed_tnt_and_refuses_a_negative_count() {
        with_game(|game| {
            game.options.dedicated = Some(Vec::new());
            game.tnts.push(super::super::tnt::PrimedTnt {
                attachment_lifetime: Default::default(),
                rotation: [0.0, 0.0],
                join: Default::default(),
                id: 0,
                position: Vec3::ZERO,
                previous: Vec3::ZERO,
                velocity: Vec3::ZERO,
                fuse: 80,
                on_ground: false,
                in_water: false,
                stuck: Vec3::ZERO,
                fall_distance: 0.0,
                owner: None,
                guest: None,
                no_gravity: false,
                power: 4.0,
                used_portal: false,
                block_state: None,
            });
            game.native_joins_flush(false, 0);
            game.native_joins_flush(false, 0);
            let id = game.tnts.last().unwrap().id;
            let entity = game.entity(id).unwrap();
            assert!(game.entity_set_fuse(entity, 37));
            assert_eq!(game.tnts.last().unwrap().fuse, 37);
            assert!(!game.entity_set_fuse(entity, -1));
            assert_eq!(game.tnts.last().unwrap().fuse, 37);
        });
    }

    #[test]
    fn entity_is_on_fire_and_is_under_water_read_entity_state() {
        if std::env::var_os("HORIZON_TEST_RESOURCES").is_none() {
            return;
        }
        let mut game = crate::game::native_machines::tests::server_game();
        let zombie_kind = game
            .res
            .mob_types()
            .get("minecraft:zombie")
            .unwrap()
            .clone();
        let blaze_kind = game.res.mob_types().get("minecraft:blaze").unwrap().clone();
        let mut zombie =
            horizon_client::mobs::Mob::new(101, zombie_kind, Vec3::new(0.0, 64.0, 0.0), 0.0);
        zombie.fire_ticks = 40;
        zombie.fluids.in_water = true;
        zombie.fluids.eye_in_water = false;
        let mut blaze =
            horizon_client::mobs::Mob::new(102, blaze_kind, Vec3::new(2.0, 64.0, 0.0), 0.0);
        blaze.fire_ticks = 40;
        blaze.fluids.in_water = true;
        blaze.fluids.eye_in_water = true;
        game.mobs.push(zombie);
        game.mobs.push(blaze);

        let zombie_ref = game.entity(101).unwrap();
        let blaze_ref = game.entity(102).unwrap();

        assert_eq!(zombie_ref.is_on_fire(&game), Some(true));
        assert_eq!(blaze_ref.is_on_fire(&game), Some(false));
        assert_eq!(zombie_ref.is_under_water(&game), Some(false));
        assert_eq!(blaze_ref.is_under_water(&game), Some(true));
    }
}

/// `EnderMan.isLookingAtMe`: the engine's own stare check as a read.
#[cfg(test)]
mod gaze_tests {
    use crate::game::native_entity_refs::tests::{bind_local_player, with_game};
    use horizon_client::{chunk::Chunk, items::ItemStack, mobs::Mob, motion::PlayerMotion};
    use horizon_core::geometry::Vec3;
    use std::sync::Arc;

    #[test]
    #[ignore = "daily"]
    fn a_player_staring_at_an_enderman_is_looking_at_it_unless_disguised_or_blocked() {
        with_game(|game| {
            game.options.dedicated = Some(Vec::new());
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
            bind_local_player(game, 20, 123);
            let player = game.player(123).unwrap();
            let kind = game
                .res
                .mob_types()
                .get("minecraft:enderman")
                .unwrap()
                .clone();
            game.mobs
                .push(Mob::new(300001, kind, Vec3::new(0.5, 64.0, 8.5), 0.0));
            let enderman = game.entity(300001).unwrap();
            let eye_up = game.mobs[0].eye_y() - (64.0 + 1.62);
            let aim = |game: &mut crate::game::Game<'_>, pitch: f32| {
                game.yaw = 0.0;
                game.pitch = pitch;
                let body = game.player.as_mut().unwrap();
                body.yaw = 0.0;
                body.pitch = pitch;
            };
            let exact = -(eye_up / 8.0).atan().to_degrees() as f32;
            aim(game, exact);
            assert_eq!(enderman.is_looking_at_me(game, player), Some(true));
            aim(game, exact + 25.0);
            assert_eq!(enderman.is_looking_at_me(game, player), Some(false));
            // A pumpkin on the head is a gaze disguise.
            aim(game, exact);
            game.armor[0] = Some(ItemStack::new("minecraft:carved_pumpkin", 1));
            assert_eq!(enderman.is_looking_at_me(game, player), Some(false));
            game.armor[0] = None;
            // A block between the eyes hides the mob.
            let stone = game
                .pack
                .assets
                .registry
                .default_state("minecraft:stone")
                .unwrap();
            game.world.set(0, 66, 4, stone).unwrap();
            assert_eq!(enderman.is_looking_at_me(game, player), Some(false));
        });
    }
}
