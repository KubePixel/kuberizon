//! What a client mod reads of a mob's look: a horse's or llama's coat, a variant, a sheep's wool.
use super::native_unspawned_mob::{FOX_VARIANTS, RABBIT_VARIANTS};
use super::{Game, commands::Target};
use horizon_client::entity_nbt::AXOLOTL_VARIANTS;
use horizon_client::mobs::{Mob, Species, copper_golem, equine, finalize, llama, panda, render};
use mod_api::EntityRef;

impl Game<'_> {
    fn shown_mob(&self, entity: EntityRef) -> Option<&Mob> {
        let Target::Mob(id) = self.native_entity_read_target(entity)? else {
            return None;
        };
        self.mobs.seek(|m| m.id == id)
    }
    /// The variant of `entity`, a registry's by its id and any other by its serialized name.
    pub(in crate::game) fn mob_variant(&self, entity: EntityRef) -> Option<String> {
        const PARROTS: [&str; 5] = ["red_blue", "blue", "green", "yellow_blue", "gray"];
        let mob = self.shown_mob(entity)?;
        let variant = mob.extra.variant;
        let named = |names: &[&str]| names.get(usize::from(variant)).map(|n| (*n).to_owned());
        match mob.species() {
            species @ (Species::Chicken
            | Species::Cow
            | Species::Pig
            | Species::Frog
            | Species::Cat
            | Species::Wolf
            | Species::ZombieNautilus) => {
                Some(finalize::full_id(finalize::variant_name(species, variant)))
            }
            Species::Mooshroom => named(&["red", "brown"]),
            Species::Axolotl => named(&AXOLOTL_VARIANTS),
            Species::Parrot => named(&PARROTS),
            Species::Fox => named(&FOX_VARIANTS),
            Species::Panda => Some(panda::GENES[usize::from(panda::variant(mob))].to_owned()),
            Species::CopperGolem => named(&copper_golem::WEATHER),
            Species::Rabbit => RABBIT_VARIANTS
                .iter()
                .find(|(id, _)| *id == variant)
                .map(|(_, name)| (*name).to_owned()),
            _ => None,
        }
    }
    /// `Sheep.getColor`, by name, and `Sheep.isSheared`.
    pub(in crate::game) fn sheep_wool(&self, entity: EntityRef) -> Option<(String, bool)> {
        let sheep = self
            .shown_mob(entity)
            .filter(|m| m.species() == Species::Sheep)?;
        let color = render::DYE_NAMES[usize::from(sheep.extra.color & 15)];
        Some((color.to_owned(), sheep.extra.sheared))
    }
    /// `VillagerDataHolder.getVillagerData`: type, profession and level.
    pub(in crate::game) fn villager_data(
        &self,
        entity: EntityRef,
    ) -> Option<(String, String, i32)> {
        let mob = self
            .shown_mob(entity)
            .filter(|m| matches!(m.species(), Species::Villager | Species::ZombieVillager))?;
        let kind = render::VILLAGER_TYPES.get(usize::from(mob.extra.variant))?;
        Some((
            finalize::full_id(kind),
            mob.extra.profession.id(),
            mob.extra.villager_level,
        ))
    }
    /// `TamableAnimal.isInSittingPose`.
    pub(in crate::game) fn in_sitting_pose(&self, entity: EntityRef) -> Option<bool> {
        self.shown_mob(entity)
            .filter(|m| m.is_tamable_animal())
            .map(|m| m.extra.sitting_pose)
    }
    /// `AreaEffectCloud.getRadius` and `isWaiting` of a cloud the server shows this client.
    pub(in crate::game) fn effect_cloud(&self, entity: EntityRef) -> Option<(f32, bool)> {
        self.native_client_tracked(entity)?;
        let cloud = (self.potions.clouds.iter()).find(|c| c.id == entity.id())?;
        Some((cloud.radius, cloud.waiting))
    }
    /// `LivingEntity.getMainArm`.
    pub(in crate::game) fn main_arm_left(&self, entity: EntityRef) -> Option<bool> {
        match self.native_entity_read_target(entity)? {
            Target::Player => Some(self.settings.main_hand_left),
            Target::Mob(_) => self.shown_mob(entity).map(Mob::main_arm_left),
            _ => None,
        }
    }
    /// `Witch.isDrinkingPotion`.
    pub(in crate::game) fn witch_drinking(&self, entity: EntityRef) -> Option<bool> {
        self.shown_mob(entity)
            .filter(|m| m.species() == Species::Witch)
            .map(|m| m.extra.flag)
    }
    /// `Panda.isSneezing`.
    pub(in crate::game) fn panda_sneezing(&self, entity: EntityRef) -> Option<bool> {
        self.shown_mob(entity)
            .filter(|m| m.species() == Species::Panda)
            .map(|m| panda::is_sneezing(m))
    }
    /// `Panda.canPerformAction`.
    pub(in crate::game) fn panda_can_act(&self, entity: EntityRef) -> Option<bool> {
        self.shown_mob(entity)
            .filter(|m| m.species() == Species::Panda)
            .map(|m| panda::can_perform_action(m, panda::scared(m)))
    }
    /// `Camel.isDashing`.
    pub(in crate::game) fn camel_dashing(&self, entity: EntityRef) -> Option<bool> {
        self.shown_mob(entity)
            .filter(|m| matches!(m.species(), Species::Camel | Species::CamelHusk))
            .map(|m| m.extra.flag2)
    }
    /// The species and the synced looks (coat, markings or strength) of the mob `entity`.
    fn mob_look(&self, entity: EntityRef) -> Option<(Species, [u8; 2])> {
        let mob = self.shown_mob(entity)?;
        Some((mob.species(), [mob.extra.variant, mob.extra.variant2]))
    }
    /// `Horse.getVariant` or `Llama.getVariant`, by its serialized name.
    pub(in crate::game) fn horse_variant(&self, entity: EntityRef) -> Option<&'static str> {
        match self.mob_look(entity)? {
            (Species::Horse, [coat, _]) => equine::VARIANT_NAMES.get(usize::from(coat)).copied(),
            (kind, [coat, _]) if llama::is_llama(kind) => {
                llama::VARIANTS.get(usize::from(coat)).copied()
            }
            _ => None,
        }
    }
    /// `Horse.getMarkings`, by its name in lower case.
    pub(in crate::game) fn horse_markings(&self, entity: EntityRef) -> Option<&'static str> {
        const NAMES: [&str; 5] = ["none", "white", "white_field", "white_dots", "black_dots"];
        match self.mob_look(entity)? {
            (Species::Horse, [_, markings]) => NAMES.get(usize::from(markings)).copied(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_protocol::connection::Pipe;
    use horizon_protocol::entity_data::{Value, serializer};
    use horizon_protocol::packets::play::{AddEntity, Clientbound, SetEntityData};

    /// Adds entity `id` of type `kind` at (0.5, 64, 0.5) as its server's packet does.
    fn add(game: &mut Game<'_>, id: u32, kind: &str, velocity: [f64; 3]) -> EntityRef {
        let registries = game.remote.as_ref().unwrap().builtin.clone();
        let kinds = registries.get("minecraft:entity_type").unwrap();
        game.handle_packet(Clientbound::AddEntity(AddEntity {
            id: id as i32,
            uuid: id.into(),
            kind: kinds.id(kind).unwrap(),
            position: [0.5, 64.0, 0.5],
            velocity,
            pitch: 0,
            yaw: 0,
            head_yaw: 0,
            data: 0,
        }))
        .unwrap();
        game.entity(id).unwrap()
    }

    /// `Horse.Variant`'s and `Markings`' ids: 6 is dark brown, 2 the white field; a llama's 0 is
    /// creamy, and it has no markings.
    #[test]
    #[ignore = "daily"]
    fn a_client_reads_a_horses_look() {
        super::super::native_entity_refs::tests::with_client_game(|game| {
            let (client, _server) = Pipe::pair();
            game.connect_local(client, "EquineReads").unwrap();
            game.remote.as_mut().unwrap().logged_in = true;
            let spawn = |game: &mut Game<'_>, id: u32, species: &str, looks: [u8; 2]| {
                let entity = add(game, id, species, [0.0; 3]);
                let mob = game.mobs.iter_mut().find(|m| m.id == id).unwrap();
                [mob.extra.variant, mob.extra.variant2] = looks;
                entity
            };
            let horse = spawn(game, 501, "minecraft:horse", [6, 2]);
            let llama = spawn(game, 502, "minecraft:llama", [0, 3]);
            let pig = spawn(game, 503, "minecraft:pig", [1, 1]);
            assert_eq!(game.horse_variant(horse), Some("dark_brown"));
            assert_eq!(game.horse_markings(horse), Some("white_field"));
            assert_eq!(game.horse_variant(llama), Some("creamy"));
            assert_eq!(game.horse_markings(llama), None);
            assert_eq!(game.horse_variant(pig), None);

            // The registries' variants by id, the enums' by name.
            assert_eq!(game.mob_variant(pig).as_deref(), Some("minecraft:warm"));
            assert_eq!(game.mob_variant(horse), None);
            let kinds = [
                ("minecraft:chicken", 2, "minecraft:cold"),
                ("minecraft:parrot", 3, "yellow_blue"),
                ("minecraft:axolotl", 4, "blue"),
                ("minecraft:rabbit", 99, "evil"),
                ("minecraft:fox", 1, "snow"),
                ("minecraft:mooshroom", 1, "brown"),
                ("minecraft:copper_golem", 2, "weathered"),
            ];
            for (id, (species, variant, name)) in (510..).zip(kinds) {
                let mob = spawn(game, id, species, [variant, 0]);
                assert_eq!(game.mob_variant(mob).as_deref(), Some(name), "{species}");
            }

            let sheep = spawn(game, 520, "minecraft:sheep", [0; 2]);
            let mob = game.mobs.iter_mut().find(|m| m.id == 520).unwrap();
            (mob.extra.color, mob.extra.sheared) = (3, true);
            assert_eq!(game.sheep_wool(sheep), Some(("light_blue".into(), true)));
            assert_eq!(game.sheep_wool(pig), None);

            // What the server syncs of a villager's work and of a pet that sits.
            let villager = spawn(game, 523, "minecraft:villager", [0; 2]);
            let wolf = spawn(game, 524, "minecraft:wolf", [0; 2]);
            let builtin = game.remote.as_ref().unwrap().builtin.clone();
            let index = |registry: &str, name: &str| builtin.get(registry).unwrap().id(name);
            let data = vec![
                index("minecraft:villager_type", "minecraft:savanna").unwrap(),
                index("minecraft:villager_profession", "minecraft:shepherd").unwrap(),
                2,
            ];
            assert_eq!(game.in_sitting_pose(wolf), Some(false));
            for (id, value) in [
                (523, (19, serializer::VILLAGER_DATA, Value::Ids(data))),
                (524, (18, serializer::BYTE, Value::Byte(5))),
            ] {
                let values = vec![value];
                game.handle_packet(Clientbound::SetEntityData(SetEntityData { id, values }))
                    .unwrap();
            }
            let told = game.villager_data(villager);
            let told = told.as_ref().map(|(a, b, level)| (&**a, &**b, *level));
            assert_eq!(told, Some(("minecraft:savanna", "minecraft:shepherd", 2)));
            assert_eq!(game.in_sitting_pose(wolf), Some(true));
            assert_eq!(game.villager_data(wolf), None);
            assert_eq!(game.in_sitting_pose(villager), None);

            let cloud = add(game, 525, "minecraft:area_effect_cloud", [0.0; 3]);
            assert_eq!(game.effect_cloud(cloud), Some((3.0, false)));
            let values = vec![
                (8, serializer::FLOAT, Value::Float(1.5)),
                (9, serializer::BOOLEAN, Value::Bool(true)),
            ];
            game.handle_packet(Clientbound::SetEntityData(SetEntityData {
                id: 525,
                values,
            }))
            .unwrap();
            assert_eq!(game.effect_cloud(cloud), Some((1.5, true)));
            assert_eq!(game.effect_cloud(pig), None);

            // What a panda shows needs both genes; its sneeze and a camel's dash are flags.
            let panda = spawn(game, 530, "minecraft:panda", [5, 0]);
            let camel = spawn(game, 531, "minecraft:camel", [0; 2]);
            assert_eq!(game.mob_variant(panda).as_deref(), Some("normal"));
            let does = |game: &Game<'_>| (game.panda_sneezing(panda), game.camel_dashing(camel));
            assert_eq!(does(game), (Some(false), Some(false)));
            let byte = |index, value| (index, serializer::BYTE, Value::Byte(value));
            for (id, values) in [
                (530, vec![byte(22, 5), byte(23, 2)]),
                (531, vec![(19, serializer::BOOLEAN, Value::Bool(true))]),
            ] {
                game.handle_packet(Clientbound::SetEntityData(SetEntityData { id, values }))
                    .unwrap();
            }
            assert_eq!(game.mob_variant(panda).as_deref(), Some("weak"));
            assert_eq!(does(game), (Some(true), Some(true)));
            assert_eq!(game.panda_sneezing(camel), None);
            assert_eq!(game.panda_can_act(camel), None);
            assert_eq!(game.panda_can_act(panda), Some(true));
            // `Panda.sit`'s flag.
            let id = 530;
            let values = vec![byte(23, 8)];
            game.handle_packet(Clientbound::SetEntityData(SetEntityData { id, values }))
                .unwrap();
            assert_eq!(game.panda_can_act(panda), Some(false));
            assert_eq!(game.camel_dashing(panda), None);

            // A trader uses its potion as an item; a witch's drinking is a flag of its own.
            let trader = spawn(game, 521, "minecraft:wandering_trader", [0; 2]);
            let witch = spawn(game, 522, "minecraft:witch", [0; 2]);
            let hand =
                |game: &Game<'_>, entity| game.living_used_item_hand(game.living(entity).unwrap());
            assert_eq!(hand(game, trader), None);
            assert_eq!(game.witch_drinking(witch), Some(false));
            for (id, index, serializer, value) in [
                (521, 8, serializer::BYTE, Value::Byte(1)),
                (522, 17, serializer::BOOLEAN, Value::Bool(true)),
            ] {
                let entries = vec![(index, serializer, value)];
                game.handle_packet(Clientbound::SetEntityData(SetEntityData {
                    id,
                    values: entries,
                }))
                .unwrap();
            }
            assert_eq!(hand(game, trader), Some(mod_api::Hand::Main));
            assert_eq!(
                (game.witch_drinking(witch), hand(game, witch)),
                (Some(true), None)
            );
            assert_eq!(game.witch_drinking(trader), None);

            // `Mob.isLeftHanded`.
            assert_eq!(game.main_arm_left(witch), Some(false));
            let values = vec![byte(15, 2)];
            game.handle_packet(Clientbound::SetEntityData(SetEntityData {
                id: 522,
                values,
            }))
            .unwrap();
            assert_eq!(game.main_arm_left(witch), Some(true));
        });
    }

    /// A bottle or a potion in the air is where its server last put it, with a speed and a box.
    #[test]
    #[ignore = "daily"]
    fn a_client_follows_a_thrown_bottle() {
        super::super::native_entity_refs::tests::with_client_game(|game| {
            let (client, _server) = Pipe::pair();
            game.connect_local(client, "ThrownReads").unwrap();
            game.remote.as_mut().unwrap().logged_in = true;
            let kinds = ["experience_bottle", "splash_potion", "lingering_potion"];
            for (id, kind) in (601..).zip(kinds) {
                let bottle = add(game, id, &format!("minecraft:{kind}"), [0.0, 0.5, 0.25]);
                assert_eq!(
                    game.entity_velocity(bottle),
                    Some([0.0, 0.5, 0.25]),
                    "{kind}"
                );
                let to = horizon_core::geometry::Vec3::new(1.5, 66.0, 2.5);
                assert!(game.potions.move_remote_thrown(id, to));
                assert_eq!(
                    game.entity_position(bottle),
                    Some([1.5, 66.0, 2.5]),
                    "{kind}"
                );
                assert_eq!(
                    game.entity_bounding_box(bottle),
                    Some([[1.375, 66.0, 2.375], [1.625, 66.25, 2.625]]),
                    "{kind}"
                );
                game.potions.remove_remote_thrown(id);
                assert_eq!(game.entity_velocity(bottle), None, "{kind}");
            }
        });
    }
}
