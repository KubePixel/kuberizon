# Fabric API parity: tests

How strongly the Horizon route of each **covered** Fabric row is tested, found by the scanner of
`tools/neoforge_test_coverage.py`: **behaviour** asserts an effect, **dispatch** only shows the route is
reached, **none** has no test naming it, **data** is the vanilla data format itself. Rows come from
`docs/fabric-map.tsv` and `docs/fabric-injected-map.tsv`; regenerate with `python tools/fabric_test_coverage.py`.

| | rows | behaviour | dispatch | none | data |
| --- | ---: | ---: | ---: | ---: | ---: |
| Events | 192 | 192 | 0 | 0 | 0 |
| Injected interfaces | 47 | 44 | 0 | 0 | 3 |

## Events: without a behaviour test (0)

None.

## Injected interfaces: without a behaviour test (0)

None.

## Events: all covered rows

| row | strength | best test |
| --- | --- | --- |
| `AdvancementEvents.REPLACE` | behaviour | `crates/horizon-client/src/advancements/tests.rs::a_mod_changes_an_advancement_as_it_loads` |
| `AdvancementEvents.MODIFY` | behaviour | `crates/horizon-client/src/advancements/tests.rs::a_mod_changes_an_advancement_as_it_loads` |
| `AdvancementEvents.ALL_LOADED` | behaviour | `crates/horizon-client/src/game/modding/native_data_bound.rs::defaults_are_announced_bound_before_the_tags` |
| `FluidFlowEvents.ALLOW` | behaviour | `crates/horizon-client/src/game/blocks/neoforge_coverage_blocks_tests.rs::a_mod_cancels_a_bell_ring_and_the_bell_stays_silent` |
| `CommandRegistrationCallback.EVENT` | behaviour | `crates/horizon-client/src/game/administration/functions.rs::functions_name_mod_commands_from_the_first_world_open` |
| `ClientCommandRegistrationCallback.EVENT` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_players_tests.rs::a_mod_hears_the_close_of_the_menu_it_opened_for_a_guest` |
| `CreativeModeTabEvents.MODIFY_OUTPUT_ALL` | behaviour | `crates/horizon-client/src/game/entities/neoforge_coverage_entities_tests.rs::a_mod_adds_a_stack_to_a_creative_tab` |
| `DimensionEvents.MODIFY_ATTRIBUTES` | behaviour | `crates/horizon-client/src/game/world/dimension_attribute_tests.rs::a_mod_changes_a_vanilla_dimensions_attributes` |
| `EntityElytraEvents.ALLOW` | behaviour | `crates/horizon-client/src/game/entities/neoforge_coverage_entities_tests.rs::a_mod_can_refuse_a_players_glide` |
| `EntityElytraEvents.CUSTOM` | behaviour | `crates/horizon-client/src/game/entities/neoforge_coverage_entities_tests.rs::a_mod_lets_a_player_glide_without_an_elytra` |
| `EntitySleepEvents.ALLOW_SLEEPING` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_players_tests.rs::a_mod_hears_the_close_of_the_menu_it_opened_for_a_guest` |
| `EntitySleepEvents.START_SLEEPING` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_players_tests.rs::a_mod_hears_the_close_of_the_menu_it_opened_for_a_guest` |
| `EntitySleepEvents.STOP_SLEEPING` | behaviour | `crates/horizon-client/src/game/native_hooks/player_bed_leave.rs::bed_leave_carries_the_wake_flags_before_the_sleep_clears` |
| `EntitySleepEvents.ALLOW_BED` | behaviour | `crates/horizon-client/src/game/blocks/fabric_sleep_events_tests.rs::a_mod_takes_a_block_for_a_bed_lies_the_sleeper_its_way_and_refuses_a_bed` |
| `EntitySleepEvents.ALLOW_NEARBY_MONSTERS` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_players_tests.rs::a_mod_hears_the_close_of_the_menu_it_opened_for_a_guest` |
| `EntitySleepEvents.ALLOW_RESETTING_TIME` | behaviour | `crates/horizon-client/src/game/mobs/creatures/armor_destroy_tests.rs::body_armor_guards_and_break_event_are_preserved` |
| `EntitySleepEvents.MODIFY_SLEEPING_DIRECTION` | behaviour | `crates/horizon-client/src/game/blocks/fabric_sleep_events_tests.rs::a_mod_takes_a_block_for_a_bed_lies_the_sleeper_its_way_and_refuses_a_bed` |
| `EntitySleepEvents.ALLOW_SETTING_SPAWN` | behaviour | `crates/horizon-client/src/game/modding/native_guest_turn_tests.rs::a_vetoed_drop_gives_the_stack_back` |
| `EntitySleepEvents.SET_BED_OCCUPATION_STATE` | behaviour | `crates/horizon-client/src/game/blocks/fabric_sleep_events_tests.rs::a_mod_takes_a_block_for_a_bed_lies_the_sleeper_its_way_and_refuses_a_bed` |
| `EntitySleepEvents.MODIFY_WAKE_UP_POSITION` | behaviour | `crates/horizon-client/src/game/blocks/respawn_position_tests.rs::a_block_part_moves_or_refuses_the_respawn_spot` |
| `ServerEntityCombatEvents.AFTER_KILLED_OTHER_ENTITY` | behaviour | `crates/horizon-client/src/game/native_hooks/living_death_post.rs::living_death_post_fires_once_after_each_finished_death` |
| `ServerEntityLevelChangeEvents.AFTER_ENTITY_CHANGE_LEVEL` | behaviour | `crates/horizon-client/src/game/entities/vehicle_teleport/teleport_cross_tests.rs::tp_moves_a_frame_and_a_painting` |
| `ServerEntityLevelChangeEvents.AFTER_PLAYER_CHANGE_LEVEL` | behaviour | `crates/horizon-client/src/game/world/server_travel/changed_dimension_tests.rs::a_nether_portal_trip_is_heard_once_on_every_server` |
| `ServerLivingEntityEvents.ALLOW_DAMAGE` | behaviour | `crates/horizon-client-render/src/api_context/recipe_properties_tests.rs::typed_item_membership_reaches_the_owning_loop_generation` |
| `ServerLivingEntityEvents.AFTER_DAMAGE` | behaviour | `crates/horizon-client/src/game/entities/explosion_detonate.rs::an_entity_taken_out_is_neither_hurt_nor_pushed` |
| `ServerLivingEntityEvents.ALLOW_DEATH` | behaviour | `crates/horizon-client/src/crafting.rs::a_recipe_type_without_a_namespace_is_vanillas` |
| `ServerLivingEntityEvents.AFTER_DEATH` | behaviour | `crates/horizon-client/src/game/native_hooks/living_death_post.rs::living_death_post_fires_once_after_each_finished_death` |
| `ServerLivingEntityEvents.MOB_CONVERSION` | behaviour | `crates/horizon-client/src/game/entities/lightning.rs::conversion_post_reads_original_and_lightning_outcome` |
| `ServerPlayerEvents.COPY_FROM` | behaviour | `crates/horizon-client/src/game/modding/original_player.rs::death_clone_retains_original_and_expires_after_dispatch` |
| `ServerPlayerEvents.AFTER_RESPAWN` | behaviour | `crates/horizon-client/src/game/modding/native_player_respawn_tests.rs::a_dead_player_is_respawned_once` |
| `ServerPlayerEvents.JOIN` | behaviour | `crates/horizon-client/src/game/native_hooks/client_information_updated.rs::the_joined_client_information_is_heard_before_the_login` |
| `ServerPlayerEvents.LEAVE` | behaviour | `crates/horizon-client/src/game/modding/native_player_disconnect_tests.rs::wasm_disconnect_crosses_the_generated_forwarder` |
| `ServerPlayerEvents.ALLOW_DEATH` | behaviour | `crates/horizon-client/src/crafting.rs::a_recipe_type_without_a_namespace_is_vanillas` |
| `ServerMobEffectEvents.ALLOW_ADD` | behaviour | `crates/horizon-client/src/game/blocks/potent_sulfur.rs::nausea_listener_moving_a_mob_invalidates_the_pass_grid` |
| `ServerMobEffectEvents.BEFORE_ADD` | behaviour | `crates/horizon-client/src/game/entities/neoforge_coverage_entities_tests.rs::an_effect_given_to_the_player_is_reported_with_its_cause_and_newness` |
| `ServerMobEffectEvents.AFTER_ADD` | behaviour | `crates/horizon-client/src/game/entities/neoforge_coverage_entities_tests.rs::a_content_effect_is_announced_as_added_and_as_started` |
| `ServerMobEffectEvents.ALLOW_EARLY_REMOVE` | behaviour | `crates/horizon-client/src/game/entities/neoforge_coverage_entities_tests.rs::a_mod_can_keep_an_effect_the_game_removes` |
| `ServerMobEffectEvents.BEFORE_REMOVE` | behaviour | `crates/horizon-client/src/game/entities/neoforge_coverage_entities_tests.rs::a_mod_can_keep_an_effect_the_game_removes` |
| `ServerMobEffectEvents.AFTER_REMOVE` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_players_tests.rs::a_mod_hears_the_close_of_the_menu_it_opened_for_a_guest` |
| `AttackBlockCallback.EVENT` | behaviour | `crates/horizon-client/src/game/blocks/neoforge_coverage_blocks_tests.rs::a_mod_cancels_a_bell_ring_and_the_bell_stays_silent` |
| `AttackEntityCallback.EVENT` | behaviour | `crates/horizon-client/src/game/modding/native_server.rs::attack_entity_runs_before_the_blow_resets_the_attack_charge` |
| `BlockEvents.USE_ITEM_ON` | behaviour | `crates/horizon-client/src/game/native_hooks/flip_frame.rs::flip_frame_follows_render_frame_post_on_presented_frames_only` |
| `BlockEvents.USE_WITHOUT_ITEM` | behaviour | `crates/horizon-client/src/game/modding/block_use_completion_tests.rs::consuming_cancellation_has_one_outer_on_local_and_packet_routes` |
| `ItemEvents.USE_ON` | behaviour | `crates/horizon-client/src/game/native_hooks/flip_frame.rs::flip_frame_follows_render_frame_post_on_presented_frames_only` |
| `ItemEvents.USE` | behaviour | `crates/horizon-client/src/game/network/remote/interaction_event_tests.rs::right_click_block_forced_item_use_reaches_empty_hand_on_both_sides` |
| `PlayerBlockBreakEvents.BEFORE` | behaviour | `crates/horizon-client/src/game/entities/explosion.rs::explosion_and_mob_breaks_apply_block_drops` |
| `PlayerBlockBreakEvents.AFTER` | behaviour | `crates/horizon-client/src/game/modding/native_player_destroyed_block_tests.rs::a_players_completed_break_is_heard_once_with_the_removed_state` |
| `PlayerBlockBreakEvents.CANCELED` | behaviour | `crates/horizon-client/src/arrows_client_tests.rs::first_water_tick_moves_before_water_inertia_and_keeps_synced_flames` |
| `PlayerPickItemEvents.BLOCK` | behaviour | `crates/horizon-client/src/game/network/lan_actions/shared.rs::menu_rules_match_guest_packets_and_prediction` |
| `PlayerPickItemEvents.ENTITY` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_players_tests.rs::a_mod_hears_the_close_of_the_menu_it_opened_for_a_guest` |
| `UseBlockCallback.EVENT` | behaviour | `crates/horizon-client/src/game/modding/block_use_completion_tests.rs::consuming_cancellation_has_one_outer_on_local_and_packet_routes` |
| `UseEntityCallback.EVENT` | behaviour | `crates/horizon-client/src/game/creatures/spawn_egg_mob_tests.rs::an_egg_used_on_a_mob_posts_entity_interact` |
| `UseItemCallback.EVENT` | behaviour | `crates/horizon-client/src/game/network/remote/interaction_event_tests.rs::right_click_block_forced_item_use_reaches_empty_hand_on_both_sides` |
| `ClientHotbarScrollEvents.ALLOW` | behaviour | `crates/horizon-client/src/game/modding/native_replay_tests.rs::a_rebuilt_replay_player_model_ages_once_per_tick` |
| `ClientHotbarScrollEvents.BEFORE` | behaviour | `crates/horizon-client/src/game/modding/native_replay_tests.rs::a_rebuilt_replay_player_model_ages_once_per_tick` |
| `ClientHotbarScrollEvents.AFTER` | behaviour | `crates/horizon-client/src/game/modding/native_replay_tests.rs::a_rebuilt_replay_player_model_ages_once_per_tick` |
| `ClientPlayerBlockBreakEvents.AFTER` | behaviour | `crates/horizon-client/src/game/network/remote/effect_blend_tests.rs::ordinary_effect_blends_follow_the_client_lifecycle` |
| `ClientPreAttackCallback.EVENT` | behaviour | `crates/horizon-client/src/game/native_hooks/base_tests/screen_open_tests.rs::the_creative_screen_excludes_its_two_tab_rows` |
| `BlockTransformerEvents.MODIFY` | behaviour | `crates/horizon-client/src/game/modding/native_level_refs.rs::review_climate_literals` |
| `DefaultItemComponentEvents.MODIFY` | behaviour | `crates/horizon-client-render/src/api_context/recipe_properties_tests.rs::typed_item_membership_reaches_the_owning_loop_generation` |
| `EnchantmentEvents.ALLOW_ENCHANTING` | behaviour | `crates/horizon-client/src/game/items/enchant_pick_parts_tests.rs::primary_answers_are_asked_at_install_and_read_by_selection` |
| `EnchantmentEvents.MODIFY` | behaviour | `crates/horizon-client/src/native_client_hooks_tests.rs::a_mod_changes_an_enchantment_as_it_loads` |
| `EnchantmentEvents.MODIFY_WITH_LOOKUP` | behaviour | `crates/horizon-client/src/native_client_hooks_tests.rs::a_mod_changes_an_enchantment_as_it_loads` |
| `ItemClickBehaviorCallback.EVENT` | behaviour | `crates/horizon-client/src/game/modding/api_values/stacked_slot_tests.rs::invalid_cursor_rolls_back_insert_and_take_without_item_duplication` |
| `ItemTooltipCallback.EVENT` | behaviour | `crates/horizon-client/src/game/blocks/stations.rs::resource_tooltip_includes_mod_edits_and_falls_back_to_base_lines_reentrantly` |
| `CommonLifecycleEvents.TAGS_LOADED` | behaviour | `crates/horizon-client/src/game/modding/native_data_bound.rs::defaults_are_announced_bound_before_the_tags` |
| `ServerBlockEntityEvents.BLOCK_ENTITY_LOAD` | behaviour | `crates/horizon-client/src/game/native_hooks/block_entity_on_load_routes_tests.rs::block_entity_on_load_reentrant_replacement_is_bounded` |
| `ServerBlockEntityEvents.BLOCK_ENTITY_UNLOAD` | behaviour | `crates/horizon-client/src/game/native_hooks/on_chunk_unloaded_tests.rs::each_mod_block_entity_of_an_unloading_chunk_is_told_once` |
| `ServerChunkEvents.CHUNK_LOAD` | behaviour | `crates/horizon-client/src/game/world/neoforge_coverage_world_tests.rs::a_mod_hears_a_chunk_load_unload_and_a_level_save_in_a_real_world` |
| `ServerChunkEvents.CHUNK_GENERATE` | behaviour | `crates/horizon-client/src/game/world/neoforge_coverage_world_tests.rs::a_mod_hears_a_chunk_load_unload_and_a_level_save_in_a_real_world` |
| `ServerChunkEvents.CHUNK_UNLOAD` | behaviour | `crates/horizon-client/src/game/world/neoforge_coverage_world_tests.rs::a_mod_hears_a_chunk_load_unload_and_a_level_save_in_a_real_world` |
| `ServerChunkEvents.FULL_CHUNK_STATUS_CHANGE` | behaviour | `crates/horizon-client/src/arrows_client_tests.rs::first_water_tick_moves_before_water_inertia_and_keeps_synced_flames` |
| `ServerEntityEvents.ENTITY_LOAD` | behaviour | `crates/horizon-client/src/game/blocks/nether_portal/arrival_effects_tests.rs::portal_arrival_effects_merge_items_before_their_first_tick` |
| `ServerEntityEvents.ALLOW_LOAD` | behaviour | `crates/horizon-client/src/game/blocks/nether_portal/arrival_effects_tests.rs::portal_arrival_effects_merge_items_before_their_first_tick` |
| `ServerEntityEvents.ENTITY_UNLOAD` | behaviour | `crates/horizon-client/src/game/entities/passengers.rs::every_vehicle_removal_boundary_hides_queries_and_retires_once` |
| `ServerEntityEvents.EQUIPMENT_CHANGE` | behaviour | `crates/horizon-client/src/game/interface/stand_equipment_change_tests.rs::a_stands_body_and_saddle_writes_are_told_once_each` |
| `ServerLevelEvents.LOAD` | behaviour | `crates/horizon-client/src/game/world/runtime_levels_tests.rs::a_mod_opens_only_ids_in_its_own_namespace` |
| `ServerLevelEvents.UNLOAD` | behaviour | `crates/horizon-client/src/game/world/runtime_levels_tests.rs::a_mod_opens_only_ids_in_its_own_namespace` |
| `ServerLifecycleEvents.SERVER_STARTING` | behaviour | `crates/horizon-client/src/game/interface/client_reload/client_reload_tests.rs::the_lifecycle_moments_fire_once_each_in_order` |
| `ServerLifecycleEvents.SERVER_STARTED` | behaviour | `crates/horizon-client/src/game/interface/client_reload/client_reload_tests.rs::the_lifecycle_moments_fire_once_each_in_order` |
| `ServerLifecycleEvents.SERVER_STOPPING` | behaviour | `crates/horizon-client/src/game/interface/client_reload/client_reload_tests.rs::the_lifecycle_moments_fire_once_each_in_order` |
| `ServerLifecycleEvents.SERVER_STOPPED` | behaviour | `crates/horizon-client/src/game/interface/client_reload/client_reload_tests.rs::the_lifecycle_moments_fire_once_each_in_order` |
| `ServerLifecycleEvents.SYNC_DATA_PACK_CONTENTS` | behaviour | `crates/horizon-client/src/game/modding/native_recipe_sync_tests.rs::datapack_sync_selects_once_per_join_and_reload_for_each_recipient` |
| `ServerLifecycleEvents.START_DATA_PACK_RELOAD` | behaviour | `crates/horizon-client/src/game/modding/mods/mod_inventory_tests.rs::admission_uses_active_native_and_wasm_entries_and_accepted_content_not_startup_metadata` |
| `ServerLifecycleEvents.END_DATA_PACK_RELOAD` | behaviour | `crates/horizon-client/src/game/modding/native_data_bound.rs::defaults_are_announced_bound_before_the_tags` |
| `ServerLifecycleEvents.BEFORE_SAVE` | behaviour | `crates/horizon-client/src/game/world/neoforge_coverage_world_tests.rs::a_mod_hears_a_chunk_load_unload_and_a_level_save_in_a_real_world` |
| `ServerLifecycleEvents.AFTER_SAVE` | behaviour | `crates/horizon-client/src/game/world/neoforge_coverage_world_tests.rs::a_mod_hears_a_chunk_load_unload_and_a_level_save_in_a_real_world` |
| `ServerTickEvents.START_SERVER_TICK` | behaviour | `crates/horizon-client-render/src/crash.rs::reporting_threads_write_once_and_contained_server_panics_write_nothing` |
| `ServerTickEvents.END_SERVER_TICK` | behaviour | `crates/horizon-client-render/src/crash.rs::reporting_threads_write_once_and_contained_server_panics_write_nothing` |
| `ServerTickEvents.START_LEVEL_TICK` | behaviour | `crates/horizon-client-render/src/api_context/recipe_properties_tests.rs::typed_item_membership_reaches_the_owning_loop_generation` |
| `ServerTickEvents.END_LEVEL_TICK` | behaviour | `crates/horizon-client/src/game/native_hooks/block_entity_client_tick_tests.rs::a_clients_frames_tick_its_declared_copies_until_they_go` |
| `ClientBlockEntityEvents.BLOCK_ENTITY_LOAD` | behaviour | `crates/horizon-client/src/game/native_hooks/block_entity_on_load_routes_tests.rs::block_entity_on_load_reentrant_replacement_is_bounded` |
| `ClientBlockEntityEvents.BLOCK_ENTITY_UNLOAD` | behaviour | `crates/horizon-client/src/game/native_hooks/on_chunk_unloaded_tests.rs::each_mod_block_entity_of_an_unloading_chunk_is_told_once` |
| `ClientChunkEvents.CHUNK_LOAD` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::a_client_tells_a_chunk_packet_and_its_forget_once` |
| `ClientChunkEvents.CHUNK_UNLOAD` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::a_client_tells_a_chunk_packet_and_its_forget_once` |
| `ClientEntityEvents.ENTITY_LOAD` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::a_client_tells_a_chunk_packet_and_its_forget_once` |
| `ClientEntityEvents.ENTITY_UNLOAD` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::a_client_tells_a_chunk_packet_and_its_forget_once` |
| `ClientLevelEvents.AFTER_CLIENT_LEVEL_CHANGE` | behaviour | `crates/horizon-client/src/game/world/neoforge_coverage_world_tests.rs::a_client_tells_its_levels_made_replaced_and_left` |
| `ClientLifecycleEvents.CLIENT_STARTED` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_client_tests.rs::a_mod_acts_at_client_start_and_the_engine_keeps_what_it_set` |
| `ClientLifecycleEvents.CLIENT_STOPPING` | behaviour | `crates/horizon-client/src/game/interface/client_reload/client_reload_tests.rs::the_lifecycle_moments_fire_once_each_in_order` |
| `ClientTickEvents.START_CLIENT_TICK` | behaviour | `crates/horizon-client/src/game/interface/client_reload/client_reload_tests.rs::client_completion_runs_in_the_phase_the_reload_was_asked_in` |
| `ClientTickEvents.END_CLIENT_TICK` | behaviour | `crates/horizon-client/src/game/native_hooks/block_entity_client_tick_tests.rs::a_clients_frames_tick_its_declared_copies_until_they_go` |
| `ClientTickEvents.START_LEVEL_TICK` | behaviour | `crates/horizon-client-render/src/api_context/recipe_properties_tests.rs::typed_item_membership_reaches_the_owning_loop_generation` |
| `ClientTickEvents.END_LEVEL_TICK` | behaviour | `crates/horizon-client/src/game/native_hooks/block_entity_client_tick_tests.rs::a_clients_frames_tick_its_declared_copies_until_they_go` |
| `LootTableEvents.REPLACE` | behaviour | `crates/horizon-client-render/src/api_context/recipe_properties_tests.rs::typed_item_membership_reaches_the_owning_loop_generation` |
| `LootTableEvents.MODIFY` | behaviour | `crates/horizon-client-render/src/api_context/recipe_properties_tests.rs::typed_item_membership_reaches_the_owning_loop_generation` |
| `LootTableEvents.ALL_LOADED` | behaviour | `crates/horizon-client/src/game/modding/native_data_bound.rs::defaults_are_announced_bound_before_the_tags` |
| `LootTableEvents.MODIFY_DROPS` | behaviour | `crates/horizon-client/src/game/entities/explosion.rs::explosion_and_mob_breaks_apply_block_drops` |
| `ServerMessageDecoratorEvent.EVENT` | behaviour | `crates/horizon-client/src/game/network/lan/game_rule_sync_tests.rs::reduced_debug_info_gamerule_reaches_a_servers_players` |
| `ServerMessageEvents.ALLOW_CHAT_MESSAGE` | behaviour | `crates/horizon-client/src/game/network/lan/game_rule_sync_tests.rs::reduced_debug_info_gamerule_reaches_a_servers_players` |
| `ServerMessageEvents.ALLOW_GAME_MESSAGE` | behaviour | `crates/horizon-client/src/game/blocks/machines/storage_attempt_wasm_tests.rs::compiled_guest_storage_notifies_reentrantly_before_actual_hopper_abort` |
| `ServerMessageEvents.ALLOW_COMMAND_MESSAGE` | behaviour | `crates/horizon-client/src/game/entities/neoforge_coverage_entities_tests.rs::a_guest_with_a_glider_on_starts_gliding_and_the_change_is_reported` |
| `ServerMessageEvents.CHAT_MESSAGE` | behaviour | `crates/horizon-client/src/game/network/lan/game_rule_sync_tests.rs::reduced_debug_info_gamerule_reaches_a_servers_players` |
| `ServerMessageEvents.GAME_MESSAGE` | behaviour | `crates/horizon-client/src/game/blocks/machines/storage_attempt_wasm_tests.rs::compiled_guest_storage_notifies_reentrantly_before_actual_hopper_abort` |
| `ServerMessageEvents.COMMAND_MESSAGE` | behaviour | `crates/horizon-client/src/game/entities/neoforge_coverage_entities_tests.rs::a_guest_with_a_glider_on_starts_gliding_and_the_change_is_reported` |
| `ClientReceiveMessageEvents.ALLOW_CHAT` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::mods_replace_and_cancel_received_chat` |
| `ClientReceiveMessageEvents.ALLOW_GAME` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::mods_replace_and_cancel_received_chat` |
| `ClientReceiveMessageEvents.MODIFY_GAME` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::mods_replace_and_cancel_received_chat` |
| `ClientReceiveMessageEvents.CHAT` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::mods_replace_and_cancel_received_chat` |
| `ClientReceiveMessageEvents.GAME` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::mods_replace_and_cancel_received_chat` |
| `ClientReceiveMessageEvents.CHAT_CANCELED` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::a_client_tells_a_chunk_packet_and_its_forget_once` |
| `ClientReceiveMessageEvents.GAME_CANCELED` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::a_client_tells_a_chunk_packet_and_its_forget_once` |
| `ClientReceiveMessageEvents.ALLOW_TITLE` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::every_route_that_frees_a_column_tells_its_unload` |
| `ClientReceiveMessageEvents.MODIFY_TITLE` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::every_route_that_frees_a_column_tells_its_unload` |
| `ClientReceiveMessageEvents.TITLE` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::every_route_that_frees_a_column_tells_its_unload` |
| `ClientReceiveMessageEvents.TITLE_CANCELED` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::a_client_tells_a_chunk_packet_and_its_forget_once` |
| `ClientReceiveMessageEvents.ALLOW_SUBTITLE` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::every_route_that_frees_a_column_tells_its_unload` |
| `ClientReceiveMessageEvents.MODIFY_SUBTITLE` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::every_route_that_frees_a_column_tells_its_unload` |
| `ClientReceiveMessageEvents.SUBTITLE` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::every_route_that_frees_a_column_tells_its_unload` |
| `ClientReceiveMessageEvents.SUBTITLE_CANCELED` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::a_client_tells_a_chunk_packet_and_its_forget_once` |
| `ClientReceiveMessageEvents.CLEAR_TITLES` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::a_client_tells_a_chunk_packet_and_its_forget_once` |
| `ClientSendMessageEvents.ALLOW_CHAT` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_client_tests.rs::a_mod_rewrites_or_cancels_the_chat_the_server_receives` |
| `ClientSendMessageEvents.ALLOW_COMMAND` | behaviour | `crates/horizon-client-render/src/crash.rs::mod_lines_are_asked_when_the_report_is_written` |
| `ClientSendMessageEvents.MODIFY_CHAT` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_client_tests.rs::a_mod_rewrites_or_cancels_the_chat_the_server_receives` |
| `ClientSendMessageEvents.MODIFY_COMMAND` | behaviour | `crates/horizon-client-render/src/crash.rs::mod_lines_are_asked_when_the_report_is_written` |
| `ClientSendMessageEvents.CHAT` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_client_tests.rs::a_mod_rewrites_or_cancels_the_chat_the_server_receives` |
| `ClientSendMessageEvents.COMMAND` | behaviour | `crates/horizon-client-render/src/crash.rs::mod_lines_are_asked_when_the_report_is_written` |
| `ClientSendMessageEvents.CHAT_CANCELED` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::a_client_tells_a_chunk_packet_and_its_forget_once` |
| `ClientSendMessageEvents.COMMAND_CANCELED` | behaviour | `crates/horizon-client/src/game/native_hooks/client_chunk_hooks_tests.rs::a_client_tells_a_chunk_packet_and_its_forget_once` |
| `EntityTrackingEvents.START_TRACKING` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_players_tests.rs::a_mod_hears_the_close_of_the_menu_it_opened_for_a_guest` |
| `EntityTrackingEvents.STOP_TRACKING` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_players_tests.rs::a_mod_hears_the_close_of_the_menu_it_opened_for_a_guest` |
| `ServerConfigurationConnectionEvents.BEFORE_CONFIGURE` | behaviour | `crates/horizon-client/src/game/modding/payload_transport/config_tests.rs::a_configuration_task_holds_the_client_until_it_answers` |
| `ServerConfigurationConnectionEvents.CONFIGURE` | behaviour | `crates/horizon-client/src/game/modding/payload_transport/config_tests.rs::a_configuration_task_holds_the_client_until_it_answers` |
| `ServerConfigurationConnectionEvents.DISCONNECT` | behaviour | `crates/horizon-client/src/lan/conn.rs::a_client_leaving_in_configuration_is_told` |
| `ServerLoginConnectionEvents.INIT` | behaviour | `crates/horizon-client/src/lan/conn.rs::a_client_leaving_in_configuration_is_told` |
| `ServerLoginConnectionEvents.QUERY_START` | behaviour | `crates/horizon-client/src/game/modding/payload_transport/config_tests.rs::a_configuration_task_holds_the_client_until_it_answers` |
| `ServerLoginConnectionEvents.DISCONNECT` | behaviour | `crates/horizon-client/src/lan/conn.rs::a_client_leaving_in_configuration_is_told` |
| `ServerPlayConnectionEvents.INIT` | behaviour | `crates/horizon-client/src/game/native_hooks/client_information_updated.rs::the_joined_client_information_is_heard_before_the_login` |
| `ServerPlayConnectionEvents.JOIN` | behaviour | `crates/horizon-client/src/game/native_hooks/client_information_updated.rs::the_joined_client_information_is_heard_before_the_login` |
| `ServerPlayConnectionEvents.DISCONNECT` | behaviour | `crates/horizon-client/src/game/modding/native_entity_refs.rs::connectionless_guest_has_no_transport` |
| `ClientConfigurationConnectionEvents.INIT` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::a_mod_hears_the_login_and_configuration_phases_and_where_the_connection_ended` |
| `ClientConfigurationConnectionEvents.START` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::a_mod_hears_the_login_and_configuration_phases_and_where_the_connection_ended` |
| `ClientConfigurationConnectionEvents.COMPLETE` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::a_mod_hears_the_login_and_configuration_phases_and_where_the_connection_ended` |
| `ClientConfigurationConnectionEvents.DISCONNECT` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::a_mod_hears_the_login_and_configuration_phases_and_where_the_connection_ended` |
| `ClientConfigurationConnectionEvents.READY` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::a_mod_hears_the_login_and_configuration_phases_and_where_the_connection_ended` |
| `ClientLoginConnectionEvents.INIT` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::a_mod_hears_the_login_and_configuration_phases_and_where_the_connection_ended` |
| `ClientLoginConnectionEvents.QUERY_START` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::a_mod_hears_the_login_and_configuration_phases_and_where_the_connection_ended` |
| `ClientLoginConnectionEvents.DISCONNECT` | behaviour | `crates/horizon-client/src/game/network/remote/tests.rs::a_mod_hears_the_login_and_configuration_phases_and_where_the_connection_ended` |
| `ClientPlayConnectionEvents.INIT` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_client_tests.rs::a_mod_hears_the_client_log_in_with_its_entity_and_profile_once` |
| `ClientPlayConnectionEvents.JOIN` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_client_tests.rs::a_mod_hears_the_client_log_in_with_its_entity_and_profile_once` |
| `ClientPlayConnectionEvents.DISCONNECT` | behaviour | `crates/horizon-client/src/game/interface/neoforge_coverage_client_tests.rs::leaving_the_server_tells_mods_the_player_is_logging_out_then_disconnecting` |
| `FabricDefaultAttributeRegistry.MODIFY` | behaviour | `crates/horizon-client/src/game/modding/mods/mod.rs::a_mods_attribute_addition_reaches_new_vanilla_zombies` |
| `ParticleRenderEvents.ALLOW_TERRAIN_PARTICLE_TINT` | behaviour | `crates/horizon-client/src/game/network/neoforge_coverage_network_tests.rs::a_native_face_hider_is_kept_for_the_mesher_only_on_a_client` |
| `PermissionEvents.ON_REQUEST` | behaviour | `crates/horizon-client/src/game/modding/command_permission_tests.rs::a_command_node_defers_to_the_level_until_a_handler_is_selected` |
| `PermissionEvents.PREPARE_OFFLINE_PLAYER` | behaviour | `crates/horizon-client/src/game/modding/command_permission_tests.rs::a_command_node_defers_to_the_level_until_a_handler_is_selected` |
| `ClientRecipeSynchronizedEvent.EVENT` | behaviour | `crates/horizon-client/src/game/modding/neoforge_coverage_data_tests.rs::a_mod_sets_the_field_of_view_and_a_non_number_falls_back_to_vanilla` |
| `DynamicRegistrySetupCallback.EVENT` | behaviour | `crates/horizon-client/src/datapack_transport_tests.rs::incompressible_large_registry_snapshot_fits_each_frame_and_activates_only_when_complete` |
| `BuiltInBlockModelsCallback.EVENT` | behaviour | `crates/horizon-client/src/game/network/neoforge_coverage_network_tests.rs::a_native_face_hider_is_kept_for_the_mesher_only_on_a_client` |
| `ClientTooltipComponentCallback.EVENT` | behaviour | `crates/horizon-client/src/game/blocks/stations/tooltip.rs::rendered_image_callback_receives_whole_box` |
| `ExtractItemDecorationsCallback.EVENT` | behaviour | `crates/horizon-client/src/game/interface/advancements/icons/tests.rs::advancement_icons_reach_local_and_remote_ui_surfaces` |
| `InvalidateRenderStateCallback.EVENT` | behaviour | `crates/horizon-client/src/game/interface/client_reload/client_reload_tests.rs::stage_reads_resolved_asset_bytes_without_a_directory` |
| `LivingEntityFeatureRenderEvents.ALLOW_CAPE_RENDER` | behaviour | `crates/horizon-client/src/game/modding/native_render_pair_tests.rs::two_entities_are_asked_in_the_draw_queues_order` |
| `LivingEntityRenderLayerRegistrationCallback.EVENT` | behaviour | `crates/horizon-client/src/game/modding/native_entity_layers_tests.rs::a_living_type_draws_its_layers_in_the_order_they_were_added` |
| `LevelExtractionEvents.AFTER_BLOCK_OUTLINE_EXTRACTION` | behaviour | `crates/horizon-client/src/game/native_hooks/shared.rs::generated_fire_matches_dispatch` |
| `LevelExtractionEvents.END_EXTRACTION` | behaviour | `crates/horizon-client/src/game/modding/native_render_data_tests.rs::data_set_at_extraction_is_read_by_the_same_frames_draw` |
| `LevelRenderEvents.BEFORE_RENDER_PASS` | behaviour | `crates/horizon-client/src/game/modding/code_block_owners.rs::a_turned_off_code_mods_blocks_are_suppressed_until_it_is_on_again` |
| `LevelRenderEvents.START_MAIN` | behaviour | `crates/horizon-client/src/game/native_hooks/flip_frame.rs::flip_frame_follows_render_frame_post_on_presented_frames_only` |
| `LevelRenderEvents.AFTER_OPAQUE_TERRAIN` | behaviour | `crates/horizon-client/src/game/modding/code_block_owners.rs::a_turned_off_code_mods_blocks_are_suppressed_until_it_is_on_again` |
| `LevelRenderEvents.COLLECT_SUBMITS` | behaviour | `crates/horizon-client/src/game/modding/code_block_owners.rs::a_turned_off_code_mods_blocks_are_suppressed_until_it_is_on_again` |
| `LevelRenderEvents.AFTER_SOLID_FEATURES` | behaviour | `crates/horizon-client/src/game/modding/code_block_owners.rs::a_turned_off_code_mods_blocks_are_suppressed_until_it_is_on_again` |
| `LevelRenderEvents.AFTER_TRANSLUCENT_FEATURES` | behaviour | `crates/horizon-client/src/game/modding/code_block_owners.rs::a_turned_off_code_mods_blocks_are_suppressed_until_it_is_on_again` |
| `LevelRenderEvents.BEFORE_BLOCK_OUTLINE` | behaviour | `crates/horizon-client/src/game/native_hooks/shared.rs::generated_fire_matches_dispatch` |
| `LevelRenderEvents.BEFORE_GIZMOS` | behaviour | `crates/horizon-client/src/game/modding/debug_renderer_tests.rs::the_renderer_list_refreshes_with_the_selection_and_leaves_nothing_behind` |
| `LevelRenderEvents.BEFORE_TRANSLUCENT_TERRAIN` | behaviour | `crates/horizon-client/src/game/modding/code_block_owners.rs::a_turned_off_code_mods_blocks_are_suppressed_until_it_is_on_again` |
| `LevelRenderEvents.AFTER_TRANSLUCENT_TERRAIN` | behaviour | `crates/horizon-client/src/game/modding/code_block_owners.rs::a_turned_off_code_mods_blocks_are_suppressed_until_it_is_on_again` |
| `LevelRenderEvents.AFTER_RENDER_PASS` | behaviour | `crates/horizon-client-render/tests/gpu_hand_drawn.rs::a_hand_drawn_listener_runs_after_the_world_and_its_draw_is_in_the_picture` |
| `LevelRenderEvents.END_MAIN` | behaviour | `crates/horizon-client-render/tests/gpu_hand_drawn.rs::a_hand_drawn_listener_runs_after_the_world_and_its_draw_is_in_the_picture` |
| `LevelRenderEvents.AFTER_BLOCK_OUTLINE_EXTRACTION` | behaviour | `crates/horizon-client/src/game/native_hooks/shared.rs::generated_fire_matches_dispatch` |
| `LevelRenderEvents.END_EXTRACTION` | behaviour | `crates/horizon-client/src/game/modding/native_render_data_tests.rs::data_set_at_extraction_is_read_by_the_same_frames_draw` |
| `ScreenEvents.BEFORE_INIT` | behaviour | `crates/horizon-client/src/game/native_hooks/base_tests/screen_open_tests.rs::the_creative_screen_excludes_its_two_tab_rows` |
| `ScreenEvents.AFTER_INIT` | behaviour | `crates/horizon-client/src/game/native_hooks/base_tests/screen_open_tests.rs::the_creative_screen_excludes_its_two_tab_rows` |
| `FluidStorage.GENERAL_COMBINED_PROVIDER` | behaviour | `crates/horizon-mod-api/src/parts/capabilities.rs::every_item_fluid_providers_join_into_one_handler (checked by hand)` |

## Injected interfaces: all covered rows

| row | strength | best test |
| --- | --- | --- |
| `FabricAdvancementBuilder` | behaviour | `crates/horizon-client/src/advancements/tests.rs::a_mod_changes_an_advancement_as_it_loads` |
| `FabricBlock` | behaviour | `crates/horizon-client/src/game/native_hooks/block_appearance_tests.rs::a_part_answers_the_state_its_block_looks_like` |
| `FabricBlockState` | behaviour | `crates/horizon-client/src/game/native_hooks/block_appearance_tests.rs::a_part_answers_the_state_its_block_looks_like` |
| `FabricBlockGetter` | behaviour | `crates/horizon-client-render/src/mesher/dynamic_tint_tests.rs::dynamic_tint_values_colour_the_face_and_follow_the_data` |
| `RenderDataBlockEntity` | behaviour | `crates/horizon-client/src/game/modding/model_data_tests.rs::a_request_remeshes_the_sections_that_can_show_the_data_and_a_job_captures_it` |
| `FabricEntitySelectorParser` | behaviour | `crates/horizon-client/src/game/modding/native_entity_selectors.rs::a_mod_option_parsed_from_the_command_keeps_only_the_entities_its_predicate_matches` |
| `FabricTagKey` | behaviour | `crates/horizon-client/src/game/native_hooks/translate.rs::lookup_returns_the_template_with_placeholders_and_none_for_unknown_keys (checked by hand)` |
| `FabricCreativeModeInventoryScreen` | behaviour | `crates/horizon-client/src/game/interface/client_ui_gap_tests.rs::a_mod_reads_selects_and_hears_the_creative_tab_and_the_destroy_slot` |
| `AttachmentTarget` | behaviour | `crates/horizon-client-render/src/block_entities.rs::attachments_follow_block_entity_lifetime` |
| `GlobalAttachmentsProvider` | behaviour | `crates/horizon-client-render/src/block_entities.rs::attachments_follow_block_entity_lifetime` |
| `FabricMobEffect` | behaviour | `crates/horizon-client/src/game/entities/neoforge_coverage_entities_tests.rs::a_content_effect_is_announced_as_added_and_as_started` |
| `FabricItem` | behaviour | `crates/horizon-client/src/crafting.rs::a_recipe_type_without_a_namespace_is_vanillas` |
| `FabricItem.Properties` | behaviour | `crates/horizon-client-render/src/api_context/recipe_properties_tests.rs::typed_item_membership_reaches_the_owning_loop_generation` |
| `FabricItemStack` | behaviour | `crates/horizon-client/src/game/modding/native_block_states.rs::item_and_block_registry_facts_use_the_loaded_tables` |
| `FabricComponentMapBuilder` | behaviour | `crates/horizon-client-render/src/api_context/recipe_properties_tests.rs::typed_item_membership_reaches_the_owning_loop_generation` |
| `FabricTooltipFlag` | behaviour | `crates/horizon-client/src/game/blocks/stations.rs::resource_tooltip_includes_mod_edits_and_falls_back_to_base_lines_reentrantly` |
| `EntityLoadData` | behaviour | `crates/horizon-client/src/game/blocks/nether_portal/arrival_effects_tests.rs::portal_arrival_effects_merge_items_before_their_first_tick` |
| `FabricLootTableBuilder` | behaviour | `crates/horizon-client-render/src/api_context/recipe_properties_tests.rs::typed_item_membership_reaches_the_owning_loop_generation` |
| `FabricLootPoolBuilder` | behaviour | `crates/horizon-client-render/src/api_context/recipe_properties_tests.rs::typed_item_membership_reaches_the_owning_loop_generation` |
| `FabricMenuProvider` | behaviour | `crates/horizon-client/src/game/modding/native_menus.rs::a_mod_menu_opened_in_place_sends_no_close_and_still_closes_the_old_menu (checked by hand)` |
| `FabricModelManager` | behaviour | `crates/horizon-client/src/game/modding/mods/mod.rs::fluid_models_recollection_changes_model_identifiers` |
| `FabricServerConfigurationPacketListenerImpl` | behaviour | `crates/horizon-client/src/game/modding/payload_transport/config_tests.rs::a_configuration_task_holds_the_client_until_it_answers` |
| `FabricEntityType.Builder` | behaviour | `crates/horizon-client/src/game/entities/general/save_load_tests.rs::general_tree_loads_joins_and_saves_one_record` |
| `FabricBlockEntityType` | behaviour | `crates/horizon-client/src/game/blocks/block_entity_ticks.rs::vanilla_template_membership_creates_ticks_and_saves` |
| `FabricBlockParticleOption` | behaviour | `crates/horizon-client-render/src/particles/polytone/tests.rs::a_block_emitter_spawns_a_custom_particle_its_values_seed` |
| `PermissionContextOwner` | behaviour | `crates/horizon-client/src/game/modding/permission_nodes_tests.rs::a_node_answers_its_default_by_the_players_level (checked by hand)` |
| `FabricIngredient` | behaviour | `crates/horizon-client/src/crafting/custom_data_tests.rs::custom_ingredient_tags_reach_hook_and_matching_record (checked by hand)` |
| `FabricRecipeManager` | behaviour | `crates/horizon-client/src/game/modding/native_recipes.rs::recipes_matching_lists_every_match_in_order (checked by hand)` |
| `FabricRecipeAccess` | behaviour | `crates/horizon-client/src/game/modding/native_recipe_sync_tests.rs::datapack_sync_selects_once_per_join_and_reload_for_each_recipient` |
| `FabricRegistry` | behaviour | `crates/horizon-client/src/game/modding/registry_aliases_tests.rs::a_bad_alias_refuses_the_mods` |
| `FabricBlockStateModel` | behaviour | `crates/horizon-client/src/game/modding/model_data_tests.rs::a_request_remeshes_the_sections_that_can_show_the_data_and_a_job_captures_it` |
| `FabricBlockStateModelPart` | behaviour | `crates/horizon-client-render/src/mesher/model_emit_tests.rs::an_emitter_adds_a_quad_whose_height_follows_the_position (checked by hand)` |
| `FabricBlockStateModelSet` | behaviour | `crates/horizon-client/src/game/native_hooks/client_extension_tests.rs::an_item_part_names_the_font_of_the_items_texts` |
| `FabricBlockModelRenderState` | behaviour | `crates/horizon-client/src/game/modding/native_terrain_model.rs::the_tint_multiplies_only_quads_with_a_tint_index (checked by hand)` |
| `FabricLayerRenderState` | behaviour | `crates/horizon-assets/src/item_model/tests.rs::custom_condition_is_evaluated_per_stack_at_branch_selection` |
| `FabricOrderedSubmitNodeCollector` | behaviour | `crates/horizon-client/src/game/modding/native_block_entity_draw.rs::a_breaking_block_draws_its_model_and_the_stage_crack (checked by hand)` |
| `FabricTextureAtlas` | behaviour | `crates/horizon-client/src/game/modding/native_block_sprites.rs::a_client_mod_reads_a_textures_pixels (checked by hand)` |
| `FabricRenderPipeline` | behaviour | `crates/horizon-client-render/src/gfx/mod_pipelines.rs::gui_draws_take_the_pipeline_draw_mode_only_when_it_asks (checked by hand)` |
| `FabricRenderPipeline.Builder` | behaviour | `crates/horizon-client-render/src/gfx/mod_pipelines.rs::gui_draws_take_the_pipeline_draw_mode_only_when_it_asks` |
| `FabricModel` | behaviour | `crates/horizon-client/src/game/modding/native_block_entity_draw.rs::a_model_part_draws_turned_about_its_pivot_and_carries_its_children (checked by hand)` |
| `FabricRenderState` | behaviour | `crates/horizon-client/src/game/modding/native_render_data_tests.rs::data_set_at_extraction_is_read_by_the_same_frames_draw` |
| `DataResourceStore` | behaviour | `crates/horizon-client/src/game/modding/mods/mod_inventory_tests.rs::admission_uses_active_native_and_wasm_entries_and_accepted_content_not_startup_metadata` |
| `FabricResource` | behaviour | `crates/horizon-client/src/game/modding/native_resources.rs::resource_pack_names_the_pack_the_winning_file_comes_from` |
| `FabricValueInput` | data | - |
| `FabricValueOutput` | data | - |
| `FabricSoundInstance` | behaviour | `crates/horizon-client/src/game/modding/native_local_sounds.rs::a_client_mod_stream_is_checked_and_a_stopped_one_is_let_go_unread` |
| `FabricTagFile` | data | - |
