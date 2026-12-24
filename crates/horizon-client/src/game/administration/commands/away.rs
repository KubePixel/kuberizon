//! The entities a command knows but the level in place does not hold: one a selector found in
//! another level (`EntitySelector.findEntities` walks them all, and `CommandSourceStack.withEntity`
//! carries the entity itself).
use super::*;

/// What such an entity answers.
#[derive(Clone, Debug)]
pub(in crate::game) struct Away {
    level: Dim,
    at: [f64; 3],
    rot: [f32; 2],
    eyes: f64,
    kind: String,
    name: Text,
    plain_name: String,
    tags: Vec<String>,
    /// What a predicate sees of it.
    view: horizon_client::advancements::EntityView,
}

impl Game<'_> {
    /// `t` as noted, unless the level in place holds it.
    fn away(&self, t: Target) -> Option<&Away> {
        self.exec
            .away
            .get(&t)
            .filter(|_| self.resident_target_dimension(t) != Some(self.dim))
    }
    /// Whether another level holds `t`.
    pub(in crate::game) fn elsewhere(&self, t: Target) -> bool {
        self.away(t).is_some()
    }
    /// Puts the level that holds `t` in place, when it is another one;
    /// [`Self::leave_target_level`] puts this one back.
    pub(super) fn enter_target_level(&mut self, t: Target) -> Option<Dim> {
        let level = self.away(t)?.level;
        self.enter_command_level(level)
    }
    pub(super) fn leave_target_level(&mut self, back: Option<Dim>) {
        if let Some(back) = back {
            self.enter_command_level(back);
        }
    }
    pub(in crate::game) fn away_view(
        &self,
        t: Target,
    ) -> Option<horizon_client::advancements::EntityView> {
        self.away(t).map(|a| a.view.clone())
    }
    pub(super) fn away_type(&self, t: Target) -> Option<String> {
        self.away(t).map(|a| a.kind.clone())
    }
    pub(super) fn away_name(&self, t: Target) -> Option<Text> {
        self.away(t).map(|a| a.name.clone())
    }
    pub(super) fn away_plain_name(&self, t: Target) -> Option<String> {
        self.away(t).map(|a| a.plain_name.clone())
    }
    pub(in crate::game) fn away_tags(&self, t: Target) -> Option<Vec<String>> {
        self.away(t).map(|a| a.tags.clone())
    }
    /// `Entity.level`, position, rotation and eye height of an entity a command names, wherever
    /// it is.
    pub(super) fn command_level(&self, t: Target) -> Dim {
        self.away(t)
            .map_or_else(|| self.target_level(t), |a| a.level)
    }
    pub(in crate::game) fn command_position(&self, t: Target) -> Option<[f64; 3]> {
        self.away(t)
            .map(|a| a.at)
            .or_else(|| self.target_position(t))
    }
    pub(super) fn command_rotation(&self, t: Target) -> [f32; 2] {
        self.away(t)
            .map_or_else(|| self.target_rotation(t), |a| a.rot)
    }
    pub(super) fn command_eye_height(&self, t: Target) -> f64 {
        self.away(t)
            .map_or_else(|| self.target_eye_height(t), |a| a.eyes)
    }
    fn away_of(&mut self, t: Target) -> Option<Away> {
        Some(Away {
            level: self.dim,
            at: self.target_position(t)?,
            rot: self.target_rotation(t),
            eyes: self.target_eye_height(t),
            kind: self.target_type(t),
            name: self.target_name(t),
            plain_name: self.target_plain_name(t),
            tags: self.tags_of(t),
            view: self.entity_view_of(t),
        })
    }
    /// Notes `t`, an entity a command is about to use, if another level holds it.
    pub(in crate::game) fn note_away(&mut self, t: Target) {
        if t.is_player()
            || self
                .resident_target_dimension(t)
                .is_none_or(|d| d == self.dim)
        {
            return;
        }
        if let Some(away) = self.in_target_level(t, |g| g.away_of(t)).flatten() {
            self.exec.away.insert(t, away);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::chunk::Chunk;

    /// A dedicated server with an End nobody is in.
    fn with_game(test: impl FnOnce(&mut Game<'_>)) {
        crate::game::native_entity_refs::tests::with_game(|game| {
            game.options.dedicated = Some(Vec::new());
            game.build_registries();
            game.set_allow_commands(true);
            for dim in [Dim::End, Dim::Overworld] {
                game.enter_command_level(dim);
                let chunk = std::sync::Arc::new(Chunk::empty(0, 0));
                game.world.chunks.insert((0, 0), chunk);
            }
            test(game);
        });
    }
    fn say(game: &mut Game<'_>, command: &str) -> (bool, String) {
        game.chat_capture = Some(Vec::new());
        let ok = game.as_console(|game| game.run_command(command));
        let said = game.chat_capture.take().unwrap_or_default();
        let lines: Vec<String> = said.iter().map(horizon_client::text::Text::plain).collect();
        (ok, lines.join("|"))
    }

    /// `EntitySelector.findEntities` finds the marker in the End from the Overworld, and
    /// `withEntity`, `withLevel(entity.level())` and the commands go on with the entity itself.
    #[test]
    #[ignore = "daily"]
    fn commands_reach_an_entity_of_another_level() {
        with_game(|game| {
            let end = "execute in minecraft:the_end run";
            let summon = r#"summon marker 8 101 8 {Tags:["m1"],Rotation:[90f,0f]}"#;
            assert!(say(game, &format!("{end} {summon}")).0);
            assert!(say(game, r#"summon marker 8 100 8 {Tags:["m2"]}"#).0);
            let marker = "[Marker]";
            for line in [
                "execute as @e[tag=m1] run say hi",
                "execute as @e[tag=m1] at @s run say hi",
                "execute as @e[tag=m1] in minecraft:the_end run say hi",
                "execute as @e[tag=m1] at @s rotated as @s if entity @s[y=100,dy=3,y_rotation=90] run say hi",
                "execute in minecraft:the_end as @e[tag=m2] at @s positioned as @s run say hi",
            ] {
                let said = say(game, line);
                assert_eq!(said, (true, format!("{marker} hi")), "{line}");
            }
            // The level of `at` is the entity's.
            let (_, said) = say(
                game,
                "execute at @e[tag=m1] run summon marker ~ ~ ~ {Tags:[\"m3\"]}",
            );
            assert!(said.contains("Summoned"), "{said}");
            assert!(
                say(
                    game,
                    &format!("{end} execute if entity @e[tag=m3,distance=..99999]")
                )
                .0
            );

            assert!(say(game, "execute as @e[tag=m1] run tag @s add t1").0);
            let (ok, said) = say(game, "tag @e[tag=m1] add t2");
            assert!(ok && said.contains("Marker"), "{said}");
            let (_, tags) = say(game, "data get entity @e[tag=m1,limit=1] Tags");
            assert!(tags.contains(r#"["m1", "t1", "t2"]"#), "{tags}");

            assert!(say(game, "scoreboard objectives add r4 dummy").0);
            assert!(say(game, "scoreboard players set @e[tag=m1] r4 6").0);
            assert!(say(game, "execute if entity @e[tag=m1,scores={r4=6}]").0);
            assert!(say(game, "team add red").0);
            assert!(say(game, "team join red @e[tag=m1]").0);
            assert!(
                say(
                    game,
                    &format!("{end} execute if entity @e[tag=m1,team=red]")
                )
                .0
            );

            assert!(say(game, "execute as @e[tag=m1] run kill @s").0);
            assert!(!say(game, "execute if entity @e[tag=m1]").0);
            assert!(say(game, "execute if entity @e[tag=m2]").0);
        });
    }

    /// The commands that change an entity change the one of the other level.
    #[test]
    #[ignore = "daily"]
    fn commands_change_an_entity_of_another_level() {
        with_game(|game| {
            let end = "execute in minecraft:the_end run";
            assert!(say(game, "difficulty easy").0);
            for summon in [
                r#"summon zombie 8 101 8 {Tags:["z"],NoAI:1b,NoGravity:1b,Health:20f}"#,
                r#"summon armor_stand 8 101 8 {Tags:["a"],NoGravity:1b}"#,
            ] {
                let (ok, said) = say(game, &format!("{end} {summon}"));
                assert!(ok, "{said}");
            }
            for line in [
                "effect give @e[tag=z] minecraft:speed 30 1",
                "damage @e[tag=z,limit=1] 5 minecraft:generic",
                "rotate @e[tag=z,limit=1] 45 10",
                "item replace entity @e[tag=z] weapon.mainhand with minecraft:stick",
                "execute if items entity @e[tag=z] weapon.mainhand minecraft:stick",
                "item replace entity @e[tag=a] armor.head with minecraft:stone",
                "ride @e[tag=z,limit=1] mount @e[tag=a,limit=1]",
                "ride @e[tag=z,limit=1] dismount",
            ] {
                let (ok, said) = say(game, line);
                assert!(ok, "{line}: {said}");
            }
            game.enter_command_level(Dim::End);
            let z = &game.mobs[0];
            assert_eq!(z.health, 15.0);
            assert_eq!(z.yaw, 45.0);
            assert!(z.has_effect("minecraft:speed"));
            assert_eq!(z.extra.main_hand_id(), Some("minecraft:stick"));
        });
    }
}
