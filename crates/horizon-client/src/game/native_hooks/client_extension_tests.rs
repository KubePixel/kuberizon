#![cfg(test)]
//! The per-item and per-block answers of NeoForge's `IClientItemExtensions` and
//! `IClientBlockExtensions` (`item_font`, `apply_hand_transform`, `block_fog_color`), and the
//! host reads of `IFontExtension.ellipsize` and `IKeyMappingExtension`.
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::chunk::Chunk;
use horizon_client::items::ItemStack;
use mod_api::{
    ApplyHandTransformEvent, BlockFogColorEvent, BlockPart, ClientHost, Hooks, Identifier,
    ItemFontEvent, ItemPart, ModEntry, Registrar, RegistrationContext,
};
use std::sync::Arc;

struct Styled;
#[mod_api::horizon_part]
impl ItemPart for Styled {
    fn item_font(&self, _: &dyn ClientHost, event: &mut ItemFontEvent<'_>) {
        assert_eq!(event.font.to_string(), "minecraft:default");
        *event.font = Identifier::parse(&format!("mymod:{}", event.context)).unwrap();
    }
    fn apply_hand_transform(
        &self,
        _: &dyn ClientHost,
        event: &mut ApplyHandTransformEvent<'_, '_>,
    ) {
        event.render.translation = [0.0, 2.0, 0.0];
        event.replace_vanilla = true;
    }
}

struct Foggy;
#[mod_api::horizon_part]
impl BlockPart for Foggy {
    fn block_fog_color(&self, _: &dyn ClientHost, event: &mut BlockFogColorEvent<'_>) {
        *event.color = [0.25, 0.5, 0.75];
    }
    fn block_particle_sprite(&self, _: &dyn ClientHost, event: &mut mod_api::BlockParticleSpriteEvent<'_>) {
        // A cover at x 2 breaks into what it shows; elsewhere the glass keeps its own.
        if event.pos.x == 2 {
            *event.sprite = "minecraft:block/oak_planks".into();
        }
    }
}

struct Parts;
#[mod_api::__subscriptions]
impl Hooks for Parts {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let stick = r.item_key("minecraft:stick");
        r.item_part(stick, Styled);
        let glass = r.block_key("minecraft:glass");
        r.block_part(glass, Foggy);
    }
    fn register_fluid_models(
        &self,
        _: &RegistrationContext,
        event: &mut mod_api::RegisterFluidModelsEvent<'_>,
    ) {
        let mut model = mod_api::FluidModel::default();
        model.fluid = "ext:oil".into();
        model.still = Some("ext:block/oil_still".into());
        model.overlay = Some("ext:block/oil_overlay".into());
        event.models.push(model);
    }
}

fn mods() -> mod_api::Mods {
    vec![ModEntry::new("ext", Box::new(Parts))].into()
}

/// A stack's part names the font of its count and of its tooltip name; other items keep the default.
#[test]
#[ignore = "daily"]
fn an_item_part_names_the_font_of_the_items_texts() {
    let mods = mods();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        with_game(|game| {
            let stick = ItemStack::new("minecraft:stick", 3);
            let stone = ItemStack::new("minecraft:stone", 3);
            assert_eq!(
                game.item_font(&stick, "item_count").as_deref(),
                Some("mymod:item_count")
            );
            assert_eq!(game.item_font(&stone, "item_count"), None);
            let tooltip = game.item_resource_tooltip(&stick, false, false).unwrap();
            let Some(mod_api::TooltipElement::Text(name, _)) = tooltip.first() else {
                panic!("a name line");
            };
            let name: horizon_client::text::Text = {
                use crate::game::api_values::TryIntoEngine;
                name.try_into_engine(&()).unwrap()
            };
            assert!(
                name.chars()
                    .all(|(_, style)| style.font.as_deref() == Some("mymod:tooltip"))
            );
            let tooltip = game.item_resource_tooltip(&stone, false, false).unwrap();
            let Some(mod_api::TooltipElement::Text(name, _)) = tooltip.first() else {
                panic!("a name line");
            };
            let name: horizon_client::text::Text = {
                use crate::game::api_values::TryIntoEngine;
                name.try_into_engine(&()).unwrap()
            };
            assert!(name.chars().all(|(_, style)| style.font.is_none()));
        });
    });
}

/// A held item's part poses the hand and replaces vanilla's pose; another item is left alone.
#[test]
#[ignore = "daily"]
fn an_item_part_poses_its_held_hand_and_can_replace_vanillas_pose() {
    let mods = mods();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        with_game(|game| {
            let base = glam::Mat4::from_translation(glam::Vec3::new(1.0, 0.0, 0.0));
            let pose = |game: &crate::game::Game<'_>, id: &str| {
                game.item_hand_transform(
                    &ItemStack::new(id, 1),
                    mod_api::Hand::Main,
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                    0,
                    base,
                )
            };
            assert_eq!(pose(game, "minecraft:stone"), (base, false));
            let (matrix, replaced) = pose(game, "minecraft:stick");
            assert!(replaced);
            assert_eq!(
                matrix.transform_point3(glam::Vec3::ZERO),
                glam::Vec3::new(1.0, 2.0, 0.0)
            );
        });
    });
}

/// The camera's block part changes the fog colour; another block leaves it alone.
#[test]
#[ignore = "daily"]
fn a_block_part_colours_the_fog_the_camera_is_inside() {
    let mods = mods();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        with_game(|game| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            let registry = game.pack.assets.registry;
            let glass = registry.default_state("minecraft:glass").unwrap();
            let stone = registry.default_state("minecraft:stone").unwrap();
            game.world.set(2, 64, 2, glass).unwrap();
            game.world.set(5, 64, 2, stone).unwrap();
            let mut rgb = [0.5; 3];
            game.block_fog_color(0.0, [5.5, 64.5, 2.5], &mut rgb);
            assert_eq!(rgb, [0.5; 3]);
            game.block_fog_color(0.0, [2.5, 64.5, 2.5], &mut rgb);
            assert_eq!(rgb, [0.25, 0.5, 0.75]);
        });
    });
}

/// `block_particle_sprite` (Fabric's `particleMaterial`): a block part picks the sprite its
/// particles use by position; other positions and blocks keep the model's particle texture.
#[test]
#[ignore = "daily"]
fn a_block_part_picks_its_particle_sprite_by_position() {
    let mods = mods();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            let registry = game.pack.assets.registry;
            let glass = registry.default_state("minecraft:glass").unwrap();
            game.world.set(2, 64, 2, glass).unwrap();
            game.world.set(5, 64, 2, glass).unwrap();
            let own = game.particle_sprite(glass, [5, 64, 2]).unwrap().0;
            assert_ne!(own, "minecraft:block/oak_planks");
            let cover = game.particle_sprite(glass, [2, 64, 2]).unwrap().0;
            assert_eq!(cover, "minecraft:block/oak_planks");
            // The state's own sprite, wherever it stands: the model's `particle`.
            let host: &dyn ClientHost = game;
            let furnace = host.block_state_id("minecraft:furnace").unwrap();
            assert_eq!(
                host.block_state_particle_sprite(furnace).as_deref(),
                Some("minecraft:block/furnace_front")
            );
        });
    });
}

/// `IFontExtension.ellipsize`: text that fits is left whole; longer text is cut to fit beside "...".
#[test]
#[ignore = "daily"]
fn text_ellipsize_cuts_a_component_to_fit_beside_the_ellipsis() {
    with_game(|game| {
        let host: &dyn ClientHost = game;
        let text = mod_api::Text::literal("AAAAAAAAAAAA");
        let whole = host.text_ellipsize(&text, 1000).unwrap();
        assert_eq!(host.text_string(&whole).unwrap(), "AAAAAAAAAAAA");
        let cut = host.text_ellipsize(&text, 40).unwrap();
        let plain = host.text_string(&cut).unwrap();
        assert!(plain.ends_with("..."), "{plain}");
        assert!(plain.len() < 12 + 3, "{plain}");
        assert!(host.text_width(&cut).unwrap() <= 40);
    });
}

/// `isConflictContextAndModifierActive`, `isActiveAndMatches` and `setKeyConflictContext` of a mod key.
#[test]
#[ignore = "daily"]
fn a_mod_key_answers_whether_it_is_active_and_its_context_can_change() {
    use horizon_client::keymapping::{MappingContext, ModBinding};
    with_game(|game| {
        game.title = None;
        game.native_input.mappings.bind([ModBinding {
            owner: "ext",
            id: "k",
            input: "key.keyboard.k".into(),
            modifiers: 0,
            context: MappingContext::InGame,
        }]);
        let host: &mut dyn ClientHost = game;
        assert!(host.key_active("ext", "k"));
        assert!(host.key_active_and_matches("ext", "k", "key.keyboard.k"));
        assert!(!host.key_active_and_matches("ext", "k", "key.keyboard.j"));
        assert!(!host.key_active("ext", "nope"));
        assert!(host.set_key_context("ext", "k", mod_api::KeyConflictContext::Gui));
        assert!(!host.key_active("ext", "k"), "no screen is open");
        assert!(!host.set_key_context("ext", "nope", mod_api::KeyConflictContext::Gui));
    });
}

/// `RegisterClientExtensionsEvent`'s registrations for an item, a block and a fluid, as a mod
/// makes them in one `register` and one fluid-model hook: the client reads the item's font, the
/// block's fog and the fluid's sprites from them, and an item, block or fluid it did not
/// register keeps vanilla's.
#[test]
#[ignore = "daily"]
fn a_mod_registers_client_extensions_for_an_item_a_block_and_a_fluid() {
    let mods = mods();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        with_game(|game| {
            // Item.
            assert_eq!(
                game.item_font(&ItemStack::new("minecraft:stick", 1), "item_count")
                    .as_deref(),
                Some("mymod:item_count")
            );
            assert_eq!(
                game.item_font(&ItemStack::new("minecraft:stone", 1), "item_count"),
                None
            );
            // Block.
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            let glass = game
                .pack
                .assets
                .registry
                .default_state("minecraft:glass")
                .unwrap();
            game.world.set(2, 64, 2, glass).unwrap();
            let mut rgb = [0.5; 3];
            game.block_fog_color(0.0, [2.5, 64.5, 2.5], &mut rgb);
            assert_eq!(rgb, [0.25, 0.5, 0.75]);
            // Fluid: the models a mod registers are what the client collects for it.
            let mut models = Vec::new();
            crate::game::Game::native_register_fluid_models(
                &<RegistrationContext as mod_api::__private::game::RegistrationContextNew>::new(),
                &mut models,
            );
            assert_eq!(models.len(), 1);
            assert_eq!(models[0].fluid, "ext:oil");
            assert_eq!(models[0].still.as_deref(), Some("ext:block/oil_still"));
            assert_eq!(models[0].overlay.as_deref(), Some("ext:block/oil_overlay"));
        });
    });
}
