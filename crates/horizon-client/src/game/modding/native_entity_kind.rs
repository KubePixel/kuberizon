//! Entity-type key reads share the completed registry and never format a type name.
use super::{Game, commands::Target};
use mod_api::EntityTypeKey;
impl Game<'_> {
    pub(super) fn native_entity_kind_key(&self, target: Target) -> Option<EntityTypeKey> {
        let name = match target {
            Target::Player | Target::Guest(_) => "minecraft:player",
            Target::Mob(id) => &self.mobs.seek(|mob| mob.id == id)?.kind.id,
            Target::Item(_) => "minecraft:item",
            Target::Orb(_) => "minecraft:experience_orb",
            Target::Projectile(id) => self
                .creatures
                .projectiles
                .seek(|p| p.id == id)?
                .entity_type(),
            Target::Stand(_) => "minecraft:armor_stand",
            Target::General(_) => return None,
            Target::Frame(id) => {
                if self
                    .item_frames
                    .seek(|frame| frame.id == id)
                    .is_some_and(|frame| frame.glow)
                {
                    "minecraft:glow_item_frame"
                } else {
                    "minecraft:item_frame"
                }
            }
            Target::Painting(_) => "minecraft:painting",
            Target::Boat(id) => {
                let boat = self.boats.seek(|boat| boat.id == id)?;
                let chest = if boat.chest { "chest_" } else { "" };
                let suffix = if &*boat.wood == "bamboo" {
                    "raft"
                } else {
                    "boat"
                };
                return mod_api::__private::resolved_entity_type_key_parts(&[
                    "minecraft:",
                    &boat.wood,
                    "_",
                    chest,
                    suffix,
                ]);
            }
            Target::Cart(id) => self.carts.seek(|cart| cart.id == id)?.kind.id(),
            Target::Other(id) => &self.others.seek(|other| other.id == id)?.kind,
            Target::Crystal(_) => "minecraft:end_crystal",
            Target::Dragon(_) | Target::DragonPart(_) => "minecraft:ender_dragon",
            Target::Tnt(_) => "minecraft:tnt",
            Target::Cushion(_) => "minecraft:cushion",
            Target::Falling(_) => "minecraft:falling_block",
            Target::Rocket(_) => "minecraft:firework_rocket",
            Target::Trident(_) => "minecraft:trident",
            Target::Fangs(_) => "minecraft:evoker_fangs",
            Target::Spawner(_) => "minecraft:ominous_item_spawner",
            Target::Cloud(_) => "minecraft:area_effect_cloud",
            Target::Hook(_) => "minecraft:fishing_bobber",
            Target::Knot(_) => "minecraft:leash_knot",
        };
        mod_api::__private::resolved_entity_type_key(name)
    }
}
