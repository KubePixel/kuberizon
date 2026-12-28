# NeoForge events and their Horizon routes

Most NeoForge events have a Horizon hook of their own, named after the event, and each hook's documentation names
its NeoForge counterpart. This page lists the events that do **not** map to one hook of the same name: the ones the
mod API answers in another shape, by data, by the load phases, across several places, under a newer name, or not at
all because Horizon has no reason for them. It is the companion of
[FML loader APIs and their Horizon routes](fml-loader-apis.md).

To find the route for every event a mod uses, run the port tool on its jar:

```text
horizon-port-pack events <mod jar or folder>
```

It lists each NeoForge event and capability the mod references, with its hook or the route below. The tables on
this page are the tool's own (`crates/horizon-port-pack/src/events.rs`), so the two agree. Every NeoForge 26.3 event, one by one, is in the repository's `docs/neoforge-events-coverage.md`.

## Answered by the mod API, not a hook

Registration events are `Registrar` methods a mod calls from `Hooks::register`; NeoForge's capabilities are capability
keys a mod asks or answers by.

| NeoForge | Horizon |
| --- | --- |
| `RegisterKeyMappingsEvent` | `Registrar::register_key_mapping` |
| `EntityAttributeCreationEvent` | `Registrar::declare_entity_attributes` |
| `EntityAttributeModificationEvent` | `Registrar::modify_entity_attributes` |
| `RegisterSpawnPlacementsEvent` | `Registrar::declare_spawn_placement` |
| `RegisterTicketControllersEvent` | `Registrar::register_ticket_controller` |
| `RegisterRpcSchemaEvent` | `Registrar::rpc_method(name, description, param, result, handler)`: a method in the mod's namespace on the dedicated server's management protocol, answered by an `RpcMethodHandler` on the server thread and listed in `rpc.discover` while the game runs. Notifications the server pushes are not covered. |
| `RegisterBlockModelsEvent` | `register_model_loaders` with `bake_model_loader`, and `register_block_state_models` |
| `RegisterGameRuleCategoryEvent` | `Registrar::game_rule_category` |
| `RegisterTooltipAppendersEvent` | `Registrar::register_tooltip_appender` |
| `RegisterCauldronInteractionEvent.Dispatcher` | `CauldronInteractions::register`: the block is the dispatcher |
| `RegisterCapabilitiesEvent` | `Registrar::block_capability`, `Registrar::block_entity_capability` (see [Capabilities](../concepts/capabilities.md)) |
| `RegisterPayloadHandlersEvent` | `Registrar::payload_handlers` |
| `RegisterConfigurationTasksEvent` | `Registrar::register_configuration_task` |
| `RegisterClientExtensionsEvent` | `Registrar::register_client_extensions(ClientExtensions::new().item(key, part).block(key, part).fluid(id, part).mob_effect(id, part))`: one call, made in `register`, that attaches each part to its item, block, fluid or mob effect; its client methods are asked only for that key. `IClientItemExtensions` is the item part's client methods and `IClientBlockExtensions` the block part's. `IClientFluidTypeExtensions` is `FluidPart::fluid_fog_color` and `fluid_render_fog` (asked while the camera is in that fluid, before the global `compute_fog_color` and `render_fog`); its sprites, tint and overlay texture are the fluid file and `register_fluid_models`. `IClientMobEffectExtensions` is `MobEffectPart::mob_effect_hud_icon`, `mob_effect_inventory_icon` and `mob_effect_inventory_text` (asked for that effect before the global `effect_hud_icon`, `effect_inventory_icon` and `effect_inventory_text`; its visibility is its mob effect file). The global hooks keep working. Where each method lives: A fluid's still sprite, tint and underwater fog: its fluid file. Its flowing and overlay sprites: `register_fluid_models`. The view in a fluid: `compute_fog_color` and `render_fog`. An item's arm pose: `get_arm_pose`. An item drawn by code: `register_special_model_renderer` (26.3's special item models). Whether a dropped item bobs or spreads its copies: `should_bob_as_entity` and `should_spread_as_entity`. Armour models: vanilla's equipment assets; their layer colours and default dye: `armor_layer_tint`; their layer textures: `armor_layer_texture`. What a worn or held item shows over the first-person view: `first_person_overlay`. A scope's texture: `scope_overlay_texture` (an item scopes when its use animation is the spyglass's). The first-person transform of a held item: `render_hand`, which adjusts the hand's pose or draws in place of vanilla's (global, not asked of the item). An item's font: its tooltip lines set a `Text` font through `item_tooltip`, and an `ItemPart::item_decorations` draws its count text itself. A block's hit and break sounds: `play_hit_sound` and `play_break_sound`; its mining and break particles: `add_hit_effects` and `add_destroy_effects`. An effect hidden from the HUD or inventory: its mob effect file (`hidden_in_hud`, `hidden_in_inventory`); its HUD icon and inventory panel drawn by code: `effect_hud_icon`, `effect_inventory_icon` and `effect_inventory_text`. |
| `NewRegistryEvent` | `ModRegistry::declare` (`Registrar::declare_mod_registry`); entries with `ModRegistry::register` |
| `InitializeClientRegistriesEvent` | `Registrar::declare_mod_registry`: a registry exists on both sides once registration seals; client-only state goes in `client_setup` |
| `ModifyRegistriesEvent` | `Registrar::add_registry_alias(registry, old, new)` for a renamed id (blocks, items, entity types, block entity types, mod registries); the add/bake callbacks are `ModRegistry::entries`, read once registration seals. Aliases apply to saved chunks, stacks, entities and block entities and to `Host::registry_entry`; recipes, tags, loot tables and commands do not resolve them yet |
| `DataPackRegistryEvent.NewRegistry` | `Registrar::declare_datapack_registry` |
| `PermissionGatherEvent.Nodes` | `Registrar::register_permission_node`; asked with `PlayerRef::permission` or `server_permission` |
| `PermissionGatherEvent.Handler` | `Registrar::register_permission_handler`; a server selects one with `server.toml`'s `[permissions] handler` |
| `RegisterItemDecorationsEvent` | `ItemPart::item_decorations`: an item's part is its decorator |
| `PlayerNegotiationEvent` | `player_login` (the stage after the login checks; it can also refuse the player) |
| `PlayerDestroyItemEvent` | `player_destroy_item` (listen only; names the slot, armour included, instead of a hand) |
| `RegisterRecipeBookSearchCategoriesEvent` | `recipe_book_categories` (each book's search groups come with its categories) |
| `RegisterRecipeBookCategoriesEvent` (1.21.1) | `recipe_book_categories`: a recipe type's categories, their displays and each book's search groups |
| `AddSectionGeometryEvent.SectionRenderingContext` | the event of `add_section_geometry` |
| `Capabilities.Item.BLOCK` / `ENTITY` / `ENTITY_AUTOMATION` / `ITEM` | `mod_api::ITEMS` / `ENTITY_ITEMS` / `ENTITY_AUTOMATION` / `ITEM_ITEMS` |
| `Capabilities.Fluid.BLOCK` / `ENTITY` / `ITEM` | `mod_api::FLUIDS` / `ENTITY_FLUIDS` / `ITEM_FLUIDS` |
| `Capabilities.Energy.BLOCK` / `ENTITY` / `ITEM` | `mod_api::ENERGY` / `ENTITY_ENERGY` / `ITEM_ENERGY` |

1.21.1's capability names (`Capabilities.ItemHandler`, `FluidHandler`, `EnergyStorage`) are 26.3's `Item`, `Fluid` and
`Energy`.

## Answered in several places

These events register objects whose methods Horizon answers one by one, or a lower-level event whose job a
higher-level store does. None of them is one hook; the port tool reports them as "not quite".

| NeoForge | Horizon |
| --- | --- |
| `RegisterMaterialAtlasesEvent` | A mod's own texture atlas: `register_texture_atlases`. |
| `RegisterMapDecorationRenderersEvent` | `map_decoration_draw`: asked for each decoration of a mod type on a held or framed map, with a draw context at the decoration (map pixels, turned by its rotation); cancel keeps vanilla's sprite out. The cartography screen keeps the sprite. Plain icons: `map_decorations`. |

## Made data

Events NeoForge dropped after 1.21.1 because vanilla 26.3 made what they built into data. A port writes the data
instead, from its package or `data_pack_files`.

| NeoForge 1.21.1 | Data in 26.3 |
| --- | --- |
| `VillagerTradesEvent`, `WandererTradesEvent` | the `trade_set` and `villager_trade` registries |
| `RegisterBrewingRecipesEvent` | `minecraft:brewing` recipe files |
| `RegisterDimensionSpecialEffectsEvent` | the `minecraft:visual/*` attributes of a `dimension_type` |
| `FurnaceFuelBurnTimeEvent` | an item's `minecraft:cooking_fuel` component |

## Answered by the load phases

Horizon has no common-setup, load-complete or intermod event (see [Load phases and access](../concepts/load-phases.md)).

| NeoForge | Horizon |
| --- | --- |
| `FMLConstructModEvent` | `Hooks::register` |
| `FMLCommonSetupEvent` | `Hooks::register`, then the first server reload |
| `FMLDedicatedServerSetupEvent` | `server_about_to_start`, when the server is dedicated |
| `FMLLoadCompleteEvent` | the edge after the initial config, before `server_about_to_start` |
| `InterModEnqueueEvent`, `InterModProcessEvent` | a direct call to the other mod, in dependency order ([Reading another mod's state](../concepts/dependencies.md#reading-another-mods-state)) |

## Renamed

A 1.21.1 event whose 26.3 name has the Horizon hook. The hook's documentation uses the newer name.

| NeoForge 1.21.1 | NeoForge 26.3 |
| --- | --- |
| `AddReloadListenerEvent` | `AddServerReloadListenersEvent` |
| `RegisterClientReloadListenersEvent` | `AddClientReloadListenersEvent` |
| `ModelEvent.RegisterAdditional` | `ModelEvent.RegisterStandalone` |
| `ModelEvent.RegisterGeometryLoaders` | `ModelEvent.RegisterLoaders` |
| `RegisterSpriteSourceTypesEvent` | `RegisterSpriteSourcesEvent` |
| `RegisterShadersEvent` | `RegisterRenderPipelinesEvent` |
| `RegisterColorHandlersEvent.Block` / `.Item` | `RegisterColorHandlersEvent.BlockTintSources` / `.ItemTintSources` |
| `BlockEvent.BreakEvent` | `BreakBlockEvent` |
| `EnderManAngerEvent` | `EndermanAngerEvent` |
| `EntityTeleportEvent.ChorusFruit` | `EntityTeleportEvent.ItemConsumption` |
| `RenderHighlightEvent.Block` | `ExtractBlockOutlineRenderStateEvent` |
| `RenderBlockScreenEffectEvent` | `ExtractBlockScreenEffectEvent` |
| `ContainerScreenEvent.Render.*` | `ScreenEvent.Render.*` |
| `ScreenEvent.BackgroundRendered` | `ScreenEvent.Render.Background` |
| `RecipesUpdatedEvent` | `RecipesReceivedEvent` |
| `RenderTooltipEvent.Color` | `RenderTooltipEvent.Texture` |
| `AnvilRepairEvent` | `AnvilCraftEvent.Pre` |
| `CustomizeGuiOverlayEvent.DebugText` | `RegisterDebugEntriesEvent` |

## No hook needed

| NeoForge | Why |
| --- | --- |
| `RegisterGameRuleEntryFactoryEvent` | Horizon's rules are only boolean and integer (`game_rule_bool`, `game_rule_int`), which the game rules screen already shows; there is no custom rule type or widget. |
| `AddDebugSubscriptionFlagsEvent` | Horizon has no server-to-client debug subscription channel; a debug renderer is client-side (`register_debug_renderers`) and a mod sends server data with its own payload. |
| `GatherDataEvent` | Data generation runs at development time, not in the game. |
| `Event` (a mod's own event types) | A Horizon library declares its own events as mod hooks. |
| `RegisterRenderBuffersEvent` | Horizon's draw submission has no shared buffer source to reserve a render type's buffer in; a mod's pipeline is `register_render_pipelines`'. |
| `FrameGraphSetupEvent` | Adds passes and resources to vanilla's per-frame Blaze3D frame graph. Horizon's wgpu renderer has no frame graph to add to; draw with `register_render_pipelines` or a render-level stage hook. |
| `PrepareRenderBuffersEvent` | Prepares render buffers before the frame draws. There is no shared buffer source; a render pipeline owns its buffers. |
| `RegisterLootContextParamsEvent` | Loot runs with the parameters the game supplies for each loot type; use loot modifiers. |
| `RegisterStructureConversionsEvent` | Horizon's datafixers upgrade structure files; ship templates in the current data version. |
| `RegisterPipelineModifiersEvent` | Horizon's renderer has no vanilla pipeline objects to modify; draw with your own pipeline from `register_render_pipelines`, and let a resource or shader pack change vanilla's look. |
| `IdMappingEvent`, `RegisterNamedRenderTypesEvent`, `RenderLevelStageEvent.RegisterStageEvent` | Not in NeoForge 26.3. |

## `ConfigureMainRenderTargetEvent`

Its hook is `configure_main_render_target`, asked once at startup; its one request is
`MainTargetRequest::Stencil` (a stencil aspect on the main depth attachment). Colour format, samples, extent and
other attachments are the renderer's and are not offered. A mod draws with the stencil through
`RenderPipeline::with_stencil` on its own `register_render_pipelines` pipelines, which a load refuses, naming the
pipeline, when stencil was not requested. Status: the request, the decision and the pipeline stencil state are
built and tested, but the renderer's other passes still draw into a `Depth32Float` target, so for now the main
target does not yet gain its stencil and a stencil pipeline is refused with that reason. See
`docs/design/mod-api/main-target-config.md`.

## `RegisterCustomEnvironmentEffectRendererEvent`

Its hooks are `register_environment_effect_renderers`, asked once at startup, and `render_environment_effect`.
A mod pushes an `EnvironmentEffectClaim` for each effect of a dimension type (by id, such as `minecraft:overworld`)
it draws itself: `EnvironmentEffect::Precipitation` (rain and snow) or `EnvironmentEffect::Clouds`. Vanilla then
skips that effect in dimensions of that type, and each frame `render_environment_effect` is asked for it with the
view's `WorldDrawContext`; its precipitation appears with the weather (`RenderLevelStage::AfterWeather`) and its
clouds just before it, as vanilla's do. Other
dimensions are unaffected, and with no claim nothing changes. The sky, sun, moon and stars stay vanilla's:
change their values with `sky_environment`, `sky_attributes` and `sky_body`, draw under them with `render_sky_backdrop`,
or over them at `RenderLevelStage::AfterSky`.

## `RegisterFeatureRenderersEvent`

Its hooks are `register_feature_renderers`, asked once at startup, and `render_features`. A mod pushes a
`FeatureRenderer` for each feature type it owns: a `namespace:path` id outside `minecraft`, the `RenderLevelStage`
its features draw after, and an order among that stage's renderers (an invalid or repeated type is logged and
dropped). Anything on the client, mod or vanilla-facing (an entity renderer, an entity layer, a block entity drawing
part, `submit_custom_geometry`), calls `ClientHost::submit_feature(type, &RenderFeature)` with a world origin, a
row-major 3x4 transform and a byte payload (at most 64 KiB; 4096 features a frame). Each frame, for each type with
features, `render_features` is asked once with all of them in submission order and the view's `WorldDrawContext`;
what it draws appears after that stage's own geometry. Every mod is asked about every type, so a mod ignores types
it does not own. A type nobody registered is refused with `FeatureError::UnknownType`. With no renderer registered
a frame costs one atomic load.

## `RegisterPictureInPictureRenderersEvent`

Its hooks are `register_picture_in_picture_renderers`, asked once at startup, and `render_picture_in_picture`.
A mod pushes the id of each element type (`mymod:gear_preview`) it draws. A screen, vanilla's or a mod's, draws
an element with `DrawContext::picture_in_picture(&PictureInPictureElement, rect)`: the element names the type
and carries its state as NBT. The game makes a texture of the rectangle's size in pixels (the rectangle times the
GUI scale; pooled and reused between frames, with a depth buffer of its own), asks `render_picture_in_picture`
with a `WorldDrawContext`, draws what it took into the texture, and then draws the texture at the rectangle, cut by
the screen's clips like any other GUI drawing. The draw context's coordinates are GUI pixels around the rectangle's
centre (x right, y down, z toward the viewer, orthographic); `event.size` is the rectangle's size in GUI pixels.
Lines and quads in plain colours draw, and so do items (`draw_item`, an `ItemStack` under a row-major 3x4 transform,
as a block entity draws one), living entities (`draw_entity`, a type with a pose and look as `DrawContext::entity` does,
a mod entity renderer and layers included), block states (`draw_block`), styled text (`draw_text`, in the transform's
x-y plane) and quads textured from an atlas sprite (`draw_sprite`); the picture composites premultiplied, so soft
edges blend exactly. With no element drawn nothing is created or drawn. A type nobody registered
refuses with `PictureInPictureError::UnknownElement`, a rectangle over 2048 pixels a side with `TooLarge`.
`DrawContext::entity` and `draw_scene` stay the direct route for an entity or a block scene.
