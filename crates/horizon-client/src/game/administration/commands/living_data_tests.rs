//! `LivingEntity.readAdditionalSaveData` through the commands: the attributes and the health an
//! entity was summoned or merged with are the ones `/attribute` reads and a hit meets, for the
//! ender dragon as for a mob.
use crate::game::{Game, commands::Target};
use horizon_client::chunk::Chunk;

fn with_game(test: impl FnOnce(&mut Game<'_>)) {
    crate::game::native_entity_refs::tests::with_game(|game| {
        game.options.dedicated = Some(Vec::new());
        game.build_registries();
        game.set_allow_commands(true);
        game.world
            .chunks
            .insert((0, 0), std::sync::Arc::new(Chunk::empty(0, 0)));
        test(game);
    });
}

fn say(game: &mut Game<'_>, command: &str) -> (bool, String) {
    game.chat_capture = Some(Vec::new());
    let ok = game.as_console(|game| game.run_command(command));
    let said = game.chat_capture.take().unwrap_or_default();
    (
        ok,
        said.iter().map(horizon_client::text::Text::plain).collect(),
    )
}

/// The number that ends the answer of `/attribute @e[tag=t,limit=1] <read>`.
fn read(game: &mut Game<'_>, what: &str) -> f64 {
    let (ok, said) = say(game, &format!("attribute @e[tag=t,limit=1] {what}"));
    assert!(ok, "{what}: {said}");
    said.rsplit(' ').next().unwrap().parse().unwrap()
}

/// `EnderDragon.createAttributes`: 200 max health and no armor by default; it is a
/// `LivingEntity` for `AttributeCommand` and for `Entity.load`. A hit of 20 on its body against
/// 8 armor: past the head only `20 / 4 + 1` of it lands, and `clamp(8 - 6 / 2, 8 * 0.2, 20) / 25`
/// of that is kept off, so 4.8 are left.
#[test]
#[ignore = "daily"]
fn the_ender_dragon_is_a_living_entity_for_commands() {
    with_game(|game| {
        let (ok, said) = say(
            game,
            r#"summon ender_dragon 8 125 8 {Tags:["t"],attributes:[{id:"minecraft:max_health",base:500d},{id:"armor",base:8d}],Health:500f}"#,
        );
        assert!(ok, "{said}");
        assert_eq!(read(game, "max_health get"), 500.0);
        assert_eq!(read(game, "armor base get"), 8.0);
        let health = |game: &Game<'_>| game.dragon.as_ref().unwrap().health;
        assert_eq!(health(game), 500.0);
        let (ok, said) = say(game, "damage @e[tag=t,limit=1] 20 minecraft:explosion");
        assert!(ok, "{said}");
        assert!((health(game) - 495.2).abs() < 1e-3, "{}", health(game));

        assert!(say(game, "data merge entity @e[tag=t,limit=1] {Health:450f}").0);
        assert_eq!(health(game), 450.0);
        // setHealth: never above the maximum.
        assert!(say(game, "data merge entity @e[tag=t,limit=1] {Health:900f}").0);
        assert_eq!(health(game), 500.0);
        // onAttributeUpdated: a lower maximum cuts the health.
        assert!(say(game, "attribute @e[tag=t,limit=1] max_health base set 300").0);
        assert_eq!((read(game, "max_health get"), health(game)), (300.0, 300.0));
        assert!(
            say(
                game,
                "attribute @e[tag=t,limit=1] armor modifier add t:plate 4 add_value"
            )
            .0
        );
        assert_eq!(read(game, "armor get"), 12.0);
        assert_eq!(read(game, "armor modifier value get t:plate"), 4.0);

        // What it saves loads the same.
        let id = game.dragon.as_ref().unwrap().id;
        let saved = game.command_target_nbt(Target::Dragon(id)).unwrap();
        let mut back = crate::game::dragon::Dragon::from_nbt(&saved, 0).unwrap();
        back.read_attributes(&saved, &game.motion.attributes);
        assert_eq!((back.max_health, back.health), (300.0, 300.0));
        let (ok, said) = say(
            game,
            "attribute @e[tag=t,limit=1] minecraft:attack_damage get",
        );
        assert!(!ok && said.contains("has no attribute"), "{said}");
    });
}

/// `/attribute` reads what the entity loaded for every attribute, not only those its movement
/// and fights read, with or without the namespace.
#[test]
#[ignore = "daily"]
fn a_loaded_attribute_is_what_the_command_reads() {
    with_game(|game| {
        assert!(say(game, "difficulty easy").0);
        for (kind, health) in [("hoglin", 20.0), ("armor_stand", 12.0)] {
            let summon = format!(
                r#"summon {kind} 8 100 8 {{NoAI:1b,Tags:["t"],attributes:[
                {{id:"max_health",base:{health}d}},
                {{id:"scale",base:3d,modifiers:[{{id:"grown",amount:1d,operation:"add_value"}}]}}]}}"#
            );
            let (ok, said) = say(game, &summon);
            assert!(ok, "{kind}: {said}");
            assert_eq!(read(game, "max_health get"), health, "{kind}");
            assert_eq!(read(game, "scale base get"), 3.0, "{kind}");
            assert_eq!(read(game, "scale get"), 4.0, "{kind}");
            assert_eq!(read(game, "scale modifier value get grown"), 1.0, "{kind}");
            assert!(
                say(
                    game,
                    r#"data merge entity @e[tag=t,limit=1] {attributes:[{id:"scale",base:2d}]}"#
                )
                .0
            );
            assert_eq!(read(game, "scale get"), 2.0, "{kind}");
            assert!(say(game, "tag @e[tag=t] remove t").0);
        }
    });
}
