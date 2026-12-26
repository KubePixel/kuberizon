//! The entities a command knows but the level in place does not hold: one a selector found in
//! another level (`EntitySelector.findEntities` walks them all, and `CommandSourceStack.withEntity`
//! carries the entity itself), and one that a command of this run removed, which `@s` still is.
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
    /// Its scoreboard name and its saved compound, once it was removed.
    removed: Option<(Option<String>, Option<horizon_core::nbt::Tag>)>,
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
        self.away(t).is_some_and(|a| a.removed.is_none())
    }
    /// `Entity.isRemoved` for an entity a command of this run removed.
    pub(super) fn removed_by_command(&self, t: Target) -> bool {
        self.away(t).is_some_and(|a| a.removed.is_some())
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
    /// The scoreboard name a removed entity had.
    pub(in crate::game) fn removed_holder(&self, t: Target) -> Option<String> {
        self.away(t)?.removed.as_ref()?.0.clone()
    }
    /// The compound a removed entity last had.
    pub(super) fn removed_nbt(&self, t: Target) -> Option<horizon_core::nbt::Tag> {
        self.away(t)?.removed.as_ref()?.1.clone()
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
            removed: None,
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
    /// What a command goes on writing to an entity one of this run removed.
    pub(super) fn removed_tags_mut(&mut self, t: Target) -> Option<&mut Vec<String>> {
        let away = self.exec.away.get_mut(&t)?;
        away.removed.is_some().then_some(&mut away.tags)
    }
    pub(super) fn removed_nbt_mut(
        &mut self,
        t: Target,
    ) -> Option<&mut Option<horizon_core::nbt::Tag>> {
        Some(&mut self.exec.away.get_mut(&t)?.removed.as_mut()?.1)
    }
    /// `kill_target_in_level`, keeping what `t` was if that removed it: a function that runs as
    /// it goes on with it.
    pub(super) fn kill_noting(&mut self, t: Target) {
        self.note_removing(t);
        self.kill_target_in_level(t);
        if self.resident_target_dimension(t).is_some() {
            self.exec.away.remove(&t);
        }
    }
    fn note_removing(&mut self, t: Target) {
        let source = self.command_source.is_some_and(|s| s.entity == Some(t));
        if t.is_player() || !(source || !self.exec.functions.is_empty()) {
            return;
        }
        if let Some(mut away) = self.away_of(t) {
            away.removed = Some((self.holder_name(t), self.command_target_nbt(t)));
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

    /// `execute store ... entity` writes through `EntityDataAccessor.setData` of the entity
    /// itself, wherever it is.
    #[test]
    #[ignore = "daily"]
    fn a_stored_result_reaches_an_entity_of_another_level() {
        with_game(|game| {
            assert!(say(game, "difficulty easy").0);
            let summon = r#"execute in minecraft:the_end run summon vindicator 8 101 8 {Tags:["v"],NoAI:1b,NoGravity:1b,attributes:[{id:"minecraft:max_health",base:50d}]}"#;
            let (ok, said) = say(game, summon);
            assert!(ok, "{said}");
            assert!(say(game, "scoreboard objectives add gap dummy").0);
            assert!(say(game, "scoreboard players set #a gap 75").0);
            for (path, kind, query, value) in [
                (
                    r#"attributes[{id:"minecraft:max_health"}].base"#,
                    "double",
                    "attribute @e[tag=v,limit=1] minecraft:max_health base get",
                    "75.0",
                ),
                (
                    "Health",
                    "float",
                    "data get entity @e[tag=v,limit=1] Health",
                    "75.0f",
                ),
            ] {
                let store = format!(
                    "execute store result entity @e[tag=v,limit=1] {path} {kind} 1 run scoreboard players get #a gap"
                );
                assert!(say(game, &store).0, "{store}");
                let (ok, said) = say(game, query);
                assert!(ok && said.contains(value), "{path}: {said}");
            }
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

    /// `findEntities` for `@s` tests the source's entity without asking whether it was removed:
    /// a function that kills it goes on with its position, tags and data.
    #[test]
    #[ignore = "daily"]
    fn a_function_goes_on_as_the_entity_it_killed() {
        with_game(|game| {
            let lines = [
                "kill @s",
                "execute if entity @s run scoreboard players set found r4 1",
                "execute if entity @s[tag=x,type=marker,nbt={data:{k:3}}] run scoreboard players set tagged r4 1",
                "execute unless entity @s[tag=y] run scoreboard players set untagged r4 1",
                "execute at @s run summon marker ~ ~1 ~ {Tags:[\"after\"]}",
                "execute store result score data r4 run data get entity @s data.k",
                "execute if entity @e[tag=x] run scoreboard players set gone r4 1",
            ];
            use horizon_client::datapack::{Function, FunctionLine};
            let function = Function {
                id: "test:kill".into(),
                lines: lines.map(|l| FunctionLine::Command(l.into())).to_vec(),
                parameters: Vec::new(),
            };
            game.fns
                .store
                .functions
                .insert("test:kill".into(), function);
            assert!(say(game, "scoreboard objectives add r4 dummy").0);
            assert!(say(game, r#"summon marker 8 100 8 {Tags:["x"],data:{k:3}}"#).0);
            say(game, "execute as @e[tag=x] at @s run function test:kill");
            let mut score = |holder: &str| {
                let (ok, said) = say(game, &format!("scoreboard players get {holder} r4"));
                ok.then(|| said.split_whitespace().nth(2).unwrap().to_owned())
            };
            for (holder, want) in [
                ("found", Some("1")),
                ("tagged", Some("1")),
                ("untagged", Some("1")),
                ("data", Some("3")),
                ("gone", None),
            ] {
                assert_eq!(score(holder).as_deref(), want, "{holder}");
            }
            assert!(
                say(
                    game,
                    "execute positioned 8 101 8 if entity @e[tag=after,distance=..0.1]"
                )
                .0
            );
        });
    }
}
