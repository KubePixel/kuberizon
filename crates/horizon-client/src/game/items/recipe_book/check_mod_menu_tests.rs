use super::*;

#[test]
#[ignore = "daily"]
fn a_remote_non_grid_menu_can_request_a_recipe_check_only_in_an_eligible_screen() {
    // The mod menu type registry is process-wide: alone in its process, the test neither sees
    // nor changes another test's menu types.
    crate::game::in_own_process(
        "game::recipe_book::check_mod_menu_tests::a_remote_non_grid_menu_can_request_a_recipe_check_only_in_an_eligible_screen",
        a_remote_non_grid_menu_can_request_a_recipe_check_isolated,
    );
}

fn a_remote_non_grid_menu_can_request_a_recipe_check_isolated() {
    crate::game::native_entity_refs::tests::with_client_game(|game| {
        let name = "check_fixture:non_grid";
        assert!(horizon_client::containers::register_mod_menu_types([(
            name.into(),
            9,
            0,
            Vec::new(),
            None,
            None,
        )]));
        let (pipe, _server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(pipe, "RecipeCheck").unwrap();
        game.remote
            .as_mut()
            .unwrap()
            .menu
            .set(Some((7, name.into())));
        game.remote.as_mut().unwrap().recipe_viewer.check = true;
        game.ensure_book();
        let display = game.recipe_ui.book.as_ref().unwrap().entries[0].display_id;
        game.screen = Screen::Playing;
        assert!(game.transfer_recipe_check(display).is_none());
        assert!(game.recipe_ui.checks.asked.is_none());
        game.screen = Screen::Inventory;
        game.mode = horizon_client::command::args::GameMode::Spectator;
        assert!(game.transfer_recipe_check(display).is_none());
        assert!(game.recipe_ui.checks.asked.is_none());
        game.mode = horizon_client::command::args::GameMode::Survival;
        assert!(
            !game.mod_recipe_screen(),
            "the fixture has no crafting grid"
        );
        game.remote.as_mut().unwrap().recipe_viewer.check = false;
        assert!(game.transfer_recipe_check(display).is_none());
        assert!(game.recipe_ui.checks.asked.is_none());
        game.remote.as_mut().unwrap().recipe_viewer.check = true;
        assert!(
            game.transfer_recipe_check(display).is_none(),
            "reply is asynchronous"
        );
        assert_eq!(
            game.recipe_ui.checks.asked.map(|(id, _, _)| id),
            Some(display)
        );
    });
}

/// `CraftingScreen` over a mod's own menu type: the stock book, at the button the screen makes
/// room for, moves the menu aside and fades a recipe into the mod's grid.
#[test]
#[ignore = "daily"]
fn a_mods_crafting_screen_has_the_stock_book_at_its_toggle() {
    crate::game::in_own_process(
        "game::recipe_book::check_mod_menu_tests::a_mods_crafting_screen_has_the_stock_book_at_its_toggle",
        a_mods_crafting_screen_has_the_stock_book_isolated,
    );
}

fn a_mods_crafting_screen_has_the_stock_book_isolated() {
    use horizon_client::containers::{ModBlockEntity, ModBlockEntityFields, ModCrafting};
    crate::game::native_entity_refs::tests::with_client_game(|game| {
        let name = "stock_fixture:table";
        let crafting = ModCrafting {
            grid: 1,
            size: 3,
            result: 0,
        };
        let menu = (name.into(), 10, 0, Vec::new(), Some(crafting), None);
        assert!(horizon_client::containers::register_mod_menu_types([menu]));
        let (pipe, _server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(pipe, "StockBook").unwrap();
        let remote = game.remote.as_mut().unwrap();
        remote.menu.set(Some((7, name.into())));
        let key = (i32::MIN, 0, 0);
        let fields = ModBlockEntityFields {
            items: vec![None; 10],
            ..Default::default()
        };
        game.world.block_entities.insert(
            key,
            BlockEntity::Mod(Box::new(ModBlockEntity::new(name.into(), fields))),
        );
        game.settings.gui_scale = 1;
        game.recipe_ui.test_viewport = Some([1280, 720]);
        game.screen = Screen::Inventory;
        game.container = Some(key);
        let mut screen = mod_api::Screen {
            width: 176.0,
            height: 166.0,
            slots: vec![Some([30.0, 17.0]); 10],
            ..Default::default()
        };
        let mut show = |game: &mut Game<'_>, toggle| {
            screen.recipe_book_toggle = toggle;
            game.mod_screen = Some(crate::game::native_hooks::OpenNativeScreen::for_test(
                key,
                7,
                screen.clone(),
            ));
        };
        show(game, None);
        assert_eq!(game.active_book(), None);
        show(game, Some([5.0, 34.0]));
        assert_eq!(game.active_book(), Some(BookType::Crafting));
        assert_eq!((game.book_cell(0), game.book_result()), (301, 300));

        let batch = game.batch_for_size().unwrap();
        let (x, y) = game.inventory_origin_unbuilt(&batch);
        game.cursor = (x + 6.0, y + 35.0);
        assert!(game.recipe_book_click(false));
        assert!(game.book_open(BookType::Crafting));
        assert_eq!(game.inventory_origin_unbuilt(&batch), (x + 77.0, y));

        game.ensure_book();
        let entry = game.recipe_ui.book.as_ref().unwrap().entries.iter();
        let stick = entry
            .clone()
            .find(|e| horizon_client::crafting::qualified(&e.id) == "minecraft:stick")
            .unwrap();
        let stick = stick.clone();
        game.fill_ghost(BookType::Crafting, &stick);
        let mut slots: Vec<_> = game.recipe_ui.ghost.iter().map(|g| g.slot).collect();
        slots.sort_unstable();
        // `PlaceRecipeHelper` puts a recipe one wide in the middle column.
        assert_eq!(slots, [300, 302, 305]);
    });
}
