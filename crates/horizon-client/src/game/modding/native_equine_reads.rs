//! What a client mod reads of a horse's or llama's look.
use super::{Game, commands::Target};
use horizon_client::mobs::{Species, equine, llama};
use mod_api::EntityRef;

impl Game<'_> {
    /// The species and the synced looks (coat, markings or strength) of the mob `entity`.
    fn mob_look(&self, entity: EntityRef) -> Option<(Species, [u8; 2])> {
        let Target::Mob(id) = self.native_entity_read_target(entity)? else {
            return None;
        };
        let mob = self.mobs.iter().find(|m| m.id == id)?;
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
    use horizon_protocol::packets::play::{AddEntity, Clientbound};

    /// `Horse.Variant`'s and `Markings`' ids: 6 is dark brown, 2 the white field; a llama's 0 is
    /// creamy, and it has no markings.
    #[test]
    #[ignore = "daily"]
    fn a_client_reads_a_horses_look() {
        super::super::native_entity_refs::tests::with_client_game(|game| {
            let (client, _server) = Pipe::pair();
            game.connect_local(client, "EquineReads").unwrap();
            let remote = game.remote.as_mut().unwrap();
            remote.logged_in = true;
            let registries = remote.builtin.clone();
            let kinds = registries.get("minecraft:entity_type").unwrap();
            let spawn = |game: &mut Game<'_>, id: u32, species: &str, looks: [u8; 2]| {
                game.handle_packet(Clientbound::AddEntity(AddEntity {
                    id: id as i32,
                    uuid: id.into(),
                    kind: kinds.id(species).unwrap(),
                    position: [0.5, 64.0, 0.5],
                    velocity: [0.0; 3],
                    pitch: 0,
                    yaw: 0,
                    head_yaw: 0,
                    data: 0,
                }))
                .unwrap();
                let mob = game.mobs.iter_mut().find(|m| m.id == id).unwrap();
                [mob.extra.variant, mob.extra.variant2] = looks;
                game.entity(id).unwrap()
            };
            let horse = spawn(game, 501, "minecraft:horse", [6, 2]);
            let llama = spawn(game, 502, "minecraft:llama", [0, 3]);
            let pig = spawn(game, 503, "minecraft:pig", [1, 1]);
            assert_eq!(game.horse_variant(horse), Some("dark_brown"));
            assert_eq!(game.horse_markings(horse), Some("white_field"));
            assert_eq!(game.horse_variant(llama), Some("creamy"));
            assert_eq!(game.horse_markings(llama), None);
            assert_eq!(game.horse_variant(pig), None);
        });
    }
}
