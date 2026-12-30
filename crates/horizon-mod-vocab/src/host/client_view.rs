//! Host method declarations; access defaults and game forwarders are generated.
#![allow(unused_variables)]
use crate::*;
/// The host's methods both sides share of the `client_view` area, implemented by the game and reached through [`Host`].
#[horizon_mod_api_macros::host_area]
pub trait ClientViewHost {
    /// Side: both.
    /// Collision boxes in block-local coordinates with an empty collision context.
    #[access(WorldOnly)]
    fn block_collision(&self, pos: [i32; 3]) -> Vec<[f64; 6]>;
}
/// The client host's methods of the `client_view` area, implemented by the game and reached through [`crate::ClientHost`].
#[horizon_mod_api_macros::host_area]
pub trait ClientViewClientHost {
    /// Side: client.
    /// Store `value` under `key` in the calling mod's session data for this connection
    /// (`IClientPacketListenerExtension.getSessionData`). It lives until the client leaves
    /// the server or world, and no other mod can read it. False with no calling mod.
    #[access(WorldOnly)]
    fn client_session_set(&mut self, key: &str, value: Vec<u8>) -> bool;
    /// Side: client.
    /// The fluid at `pos` in this client's copy of its level (`ClientLevel.getFluidState`): its
    /// fluid (`minecraft:lava` for a source, `minecraft:flowing_lava` otherwise), `amount` (8 for
    /// a source or a falling fluid, `8 - level` for a flowing one), `source` and `falling`; the
    /// empty fluid where there is none. Vanilla's `FluidState.getHeight` is `amount / 9`, or 1
    /// when the same fluid is at `pos` one block up. None where no chunk is loaded or `y` is
    /// outside the level: a read never loads a chunk.
    #[access(WorldOnly)]
    fn client_fluid_state(&self, pos: [i32; 3]) -> Option<FluidState>;
    /// Side: client.
    /// The calling mod's session value under `key`, if set during this connection.
    #[access(WorldOnly)]
    fn client_session_get(&self, key: &str) -> Option<Vec<u8>>;
    /// Side: client.
    /// Remove the calling mod's session value under `key`; whether there was one.
    #[access(WorldOnly)]
    fn client_session_remove(&mut self, key: &str) -> bool;
    /// Side: client.
    /// Read effective HUD visibility independently of first-person hands.
    #[access(ClientSetup)]
    fn hud_mode(&self) -> HudMode;
    /// Side: client.
    /// Whether F3's debug screen leaves `corner` free this frame for a box `render_gui_post`
    /// places: false for a corner it takes (`DebugScreenOverlay`), both top corners while it
    /// is open (its left and right columns) and a bottom corner while one of its charts is
    /// drawn there. Only F3: read [`Self::hud_mode`] for whether the HUD is drawn at all (F1).
    #[access(ClientSetup)]
    fn native_corner_shown(&self, corner: Corner) -> bool;
    /// Side: client.
    /// Select HUD and hand visibility, including after vanilla F1 input handling.
    /// Other first-person hand restrictions and render cancellation still apply.
    #[access(ClientSetup)]
    fn set_hud_mode(&mut self, mode: HudMode);
    /// Side: client.
    /// Whether the cinematic camera is on (`Options.smoothCamera`, which its key toggles).
    #[access(ClientSetup)]
    fn smooth_camera(&self) -> bool;
    /// Side: client.
    /// Turns the cinematic camera on or off (`Options.smoothCamera = on`), as its key does, from
    /// the next mouse turn. Nothing on a server or during a LAN guest's turn.
    #[access(ClientSetup)]
    fn set_smooth_camera(&mut self, on: bool);
    /// Side: client.
    /// Show styled `line` in this client's action bar, replacing the previous overlay
    /// message and restarting its normal 60-tick lifetime. Available while playing,
    /// including from local key callbacks on a remote server; sends nothing to the server.
    /// An invalid component returns [`TextFormError`] without changing the overlay.
    #[access(WorldOnly)]
    fn show_action_bar(&mut self, line: Text) -> Result<(), TextFormError>;
    /// Side: client.
    /// The name and UUID the player joins worlds with (`Minecraft.getUser().getName()` and
    /// `getProfileId()`), on the title screen too: the signed-in account's, or, played offline, the
    /// player's name with the UUID vanilla makes from it. Only those two: the account's token is
    /// out of any mod's reach. Treat them as private player data. None on a server and during a LAN
    /// guest's turn.
    #[access(ClientSetup)]
    fn account(&self) -> Option<(String, u128)>;
    /// Side: client.
    /// Proves the player's identity to a web service of the mod's, as vanilla does to a server
    /// (`MinecraftSessionService.joinServer(uuid, accessToken, serverId)`): the engine tells the
    /// session service, off the main thread, that this window's account joins the server of
    /// `server_hash`, a hash the web service made; that service then asks `hasJoined` with it. The
    /// access token stays in the engine and goes to the session service alone.
    ///
    /// Read the outcome later with `identity_proof`. One call at a time and at most one every 10
    /// seconds for each mod, and each one is written in the log with the mod's id: whoever made
    /// the hash can pass for the player to what checks it, so take it from your own service only.
    ///
    /// Not on wasm: it vouches for the player, which only a native mod may do.
    #[access(ClientSetup)]
    fn prove_identity(&mut self, server_hash: &str) -> Result<(), IdentityProofError>;
    /// Side: client.
    /// How the calling mod's last `prove_identity` went. None before its first call.
    ///
    /// Not on wasm: it vouches for the player, which only a native mod may do.
    #[access(ClientSetup)]
    fn identity_proof(&self) -> Option<IdentityProof>;
    /// Side: client.
    /// `SystemToast.addOrUpdate`: a system toast, a yellow `title` over a white `message`, wrapped
    /// at 200 GUI pixels, for 5 seconds times the Notification Time option. While the toast of the
    /// same `id` is still up it takes the new text and its time starts again; toasts of other ids
    /// take the next slots, five at most, the rest wait. Name `id` with the mod's
    /// (`mymod:script_error`). It enters at the next frame drawn, on any screen, and is told to
    /// `toast_add` as the game's own. An invalid component returns [`TextFormError`] and shows
    /// nothing.
    #[access(ClientSetup)]
    fn show_toast(
        &mut self,
        id: &str,
        title: Text,
        message: Option<Text>,
    ) -> Result<(), TextFormError>;
    /// Side: client.
    /// `SystemToast.forceHide`: the toast shown with `id` slides out now, whatever time it has
    /// left; one still waiting for a slot never enters. Whether there was one. The hook
    /// `mod_toast_draw` draws over a toast.
    #[access(ClientSetup)]
    fn hide_toast(&mut self, id: &str) -> bool;
    /// Side: client.
    /// `DebugScreenEntryList.toggleStatus(id)`, as F3+B does for the hitboxes: the F3 entry `id`
    /// (vanilla's or a mod's) goes on, or off when it showed, and the choice is saved. Whether it
    /// is on afterwards; false, changing nothing, for an id no entry has.
    #[access(ClientSetup)]
    fn toggle_debug_entry(&mut self, id: &str) -> bool;
    /// Side: client.
    /// `DebugScreenEntryList.isCurrentlyEnabled(id)`: whether the F3 entry `id` shows now, as
    /// `entity_hitboxes` does after F3+B. False for an id no entry has.
    #[access(ClientSetup)]
    fn debug_entry_shown(&self, id: &str) -> bool;
    /// Side: client.
    /// The window's camera type (`Options.getCameraType`), including its latest pending request.
    #[access(ClientSetup)]
    fn camera_type(&self) -> CameraType;
    /// Side: client.
    /// Request the window's camera type without cycling, also from shared-host callbacks.
    /// The last request wins and [`Self::camera_type`] reports it immediately. Requests before
    /// or during `camera_pose` apply to that frame's camera, FOV and spectator post effects;
    /// later requests apply at the next frame's camera extraction. Explicit pose overrides
    /// remain unchanged when vanilla placement is refreshed. No cycle hook is emitted.
    #[access(WorldOnly)]
    fn set_camera_type(&self, camera_type: CameraType);
    /// Side: client.
    /// The applied client pause state, not whether a pause screen is open.
    #[access(ClientSetup)]
    fn is_paused(&self) -> bool;
    /// Side: client.
    /// The clock of the world this window shows, for client mods: its game
    /// time and time of day as the server last sent them
    /// (`ClientboundSetTimePacket`), advanced each tick between packets; none
    /// on the title screen.
    #[access(ClientSetup)]
    fn clock(&self) -> Option<Clock>;
    /// Side: client.
    /// Sets the time of day of this client's copy of the level, in ticks (the clock its dimension
    /// goes by): a clock in the hand, the sky and everything here that reads the time follow, as a
    /// night that rolls by smoothly while the player sleeps. It runs on from there at the clock's
    /// own rate, and the server's next word on the time replaces it (its next time packet; keep
    /// setting it each frame or tick to hold it). The server and its world keep theirs, and nothing
    /// is sent. `sky_environment` changes the sky alone. False, changing nothing, on a server,
    /// outside a world and in a dimension without a clock.
    #[access(WorldOnly)]
    #[default_on_unavailable]
    fn set_client_day_time(&mut self, ticks: i64) -> bool;
    /// Side: client.
    /// The first block along the view within `distance` (at most 1024), past the loaded chunks over the distant terrain.
    #[access(ClientSetup)]
    fn raycast(&self, distance: f32) -> Option<Hit>;
    /// Side: client.
    /// The first block along the view within `RAYCAST_MAX`, and its distance.
    #[access(ClientSetup)]
    fn view_hit(&self) -> Option<(f32, Hit)>;
    /// Side: client.
    /// Where a point of the item held in `hand` showed in the last drawn frame's first-person view,
    /// as a world position (a mod drawing a fishing line from the drawn rod's tip): the corner of
    /// the item model's quads with the greatest x + y in the model's own space (the tip of a rod
    /// or a sword; quads covering half the model or more both ways, a flat item's two faces, are
    /// skipped), after the frame's whole hand pose (sway, bob, equip, swing, use animation, the
    /// display transform and the mods' hand poses), moved from the hand's projection
    /// (`GameRenderer.getFov(.., false)`) to the world's at the same view depth, so a line drawn
    /// in the world to it meets the drawn item on screen. None in third person, with that hand
    /// hidden or empty, for a map, and for an item without baked quads (a special model or a
    /// mod's drawer). The world projection's nausea warp is not undone.
    #[access(ClientSetup)]
    fn first_person_item_tip(&self, hand: Hand) -> Option<[f64; 3]>;
    /// Side: client.
    /// The most recently extracted world frame's camera, if one exists.
    /// During GUI rendering this is the current frame, including bob/spin and FOV.
    #[access(ClientSetup)]
    fn camera(&self) -> Option<Camera>;
    /// Side: client.
    /// World point `at` projected on this frame's screen (`GameRenderer.projectPointToScreen`):
    /// normalised device x and y, -1 to 1 across the screen (x to the right, y up), and depth z
    /// (reversed: nearer is larger). The view is the camera's rotation without bob or spin, as
    /// vanilla's. Unlike vanilla, None for a point behind the camera or a non-finite `at`; also None
    /// outside a world, before extraction, and between render frames. Supported during GUI,
    /// screen and world drawing after camera extraction. In GUI pixels of a [`DrawContext`] of size
    /// `[w, h]`: `((x + 1) / 2 * w, (1 - y) / 2 * h)`.
    #[access(ClientSetup)]
    fn project(&self, at: [f64; 3]) -> Option<[f32; 3]>;
    /// Side: client.
    /// The local player's item use as the client sees it: the hand, ticks used and ticks left
    /// (`isUsingItem`, `getUsedItemHand`, `getTicksUsingItem`, `getUseItemRemainingTicks`).
    /// None when the player uses no item or no client world is open. Sends nothing.
    #[access(ClientSetup)]
    fn local_item_use(&self) -> Option<ItemUse>;
    /// Side: client.
    /// Turns the local player's view to `yaw` and `pitch` (degrees), as `setYRot` and `setXRot`
    /// store them: yaw as given (not wrapped; the server wraps it), pitch `% 360` then clamped to
    /// -90..90. The previous-frame angles move by the same amount, as `Entity.turn` does for the
    /// mouse, so the view doesn't jump for a frame. Sends no packet: the game's own player sync of
    /// this client tick sends the look in its one move packet, only while the camera is the player
    /// (the rotation-only packet when riding); a call after that step goes out the next tick.
    /// `NotFinite`, changing nothing, for a NaN or infinite value; `NoWorld` outside a client world.
    #[access(WorldOnly)]
    fn set_local_rotation(&mut self, yaw: f32, pitch: f32) -> Result<(), LocalRotationError>;
    /// Side: client.
    /// `set_local_rotation` without moving the last tick's angles, as a mod that calls `setYRot`
    /// and `setXRot` alone: the player's own body, a leash it holds and the first-person hand turn
    /// there over the rest of the tick. The first-person camera is at the new look at once.
    #[access(WorldOnly)]
    fn ease_local_rotation(&mut self, yaw: f32, pitch: f32) -> Result<(), LocalRotationError>;
    /// Side: client.
    /// Sends the local player's look to the server now (`ServerboundMovePlayerPacket.Rot`), as a
    /// mod that turns the player right before a use does: the furnace the use then places faces
    /// the new look. Call it after `set_local_rotation`; the tick's own player sync still follows.
    /// False, sending nothing, outside a client world and while the camera is another entity.
    #[access(WorldOnly)]
    fn send_local_rotation(&mut self) -> bool;
    /// Side: client.
    /// Moves the local player's feet to `position` (`Entity.setPos`), through blocks as vanilla's
    /// does: velocity, look and fall distance stay, and the frame eases there from the last tick's
    /// position. Sends no packet of its own: this client tick's player sync tells the server, which
    /// judges the move as any other and may put the player back when it is too far or into a block.
    /// A rider is put back on its seat by its vehicle's next tick. False, changing nothing, outside a
    /// client world and for a value that is not finite.
    #[access(WorldOnly)]
    fn set_local_position(&mut self, position: [f64; 3]) -> bool;
    /// Side: client.
    /// The entity the view follows (`Minecraft.getCameraEntity`): the entity a server attached
    /// the camera to, else the local player. None outside a client world.
    #[access(ClientSetup)]
    fn camera_entity(&self) -> Option<EntityRef>;
    /// Side: client.
    /// Each column's height by `heightmap` in the world this window shows
    /// (`LevelReader.getHeight(type, x, z)` on a client level): one above the highest block that
    /// counts on that map, from the blocks the server has sent, none for a column whose chunk this
    /// client does not hold. `Err`, reading nothing, for no client world (the title screen) or more
    /// than 65,536 columns (`MAX_COLUMNS`).
    #[access(WorldOnly)]
    fn client_surface_heights(
        &self,
        columns: &[(i32, i32)],
        heightmap: Heightmap,
    ) -> Result<Vec<Option<i32>>, String>;
    /// Side: client.
    /// The surface of each requested `(x, z)` column, in input order (including repeats).
    /// Uses the same first free Y as `client_surface_heights`; block, biome and light are
    /// read from the client level's retained data at the surface, not from generation.
    /// None for a column whose chunk this client does not hold; never loads a chunk.
    /// `Err` without reading any column if there is no client world or more than 65,536
    /// columns (`MAX_COLUMNS`) were requested.
    #[access(WorldOnly)]
    fn client_surface_columns(
        &self,
        columns: &[(i32, i32)],
        heightmap: Heightmap,
    ) -> Result<Vec<Option<SurfaceColumn>>, String>;
    /// Side: client.
    /// Chunk arrivals, changes and removals in the current client level (including
    /// singleplayer). Each touched key occurs once with its current residency.
    /// Pass None for a full snapshot; a cursor from another level or map, or outside
    /// the retained history, also returns a full snapshot. A stale or unavailable
    /// level handle returns None. Loads nothing.
    #[access(WorldOnly)]
    fn level_chunk_deltas(
        &self,
        level: LevelRef,
        since: Option<ChunkDeltaCursor>,
    ) -> Option<ChunkDeltas>;
    /// Side: client.
    /// For a client mod drawing a map past the loaded chunks: each column's surface as this window's far
    /// terrain (the LOD Distance setting) holds it, whether or not the chunk is loaded. It is the finest
    /// far tile sampled there, so a far column is the reduced surface of a cell up to many blocks wide, and
    /// it comes from wherever the far terrain does (this world's generator, the server's offer, the chunks
    /// kept from earlier visits). None for a column no tile covers yet, and for every
    /// column while far terrain is off or not started; the tiles follow the camera, so a column far from it
    /// can go back to None. Inside the loaded chunks read them instead (`client_surface_heights`): a tile can
    /// lag an edit. `Err`, reading nothing, for no client world (the title screen) or more than 65,536
    /// columns (`MAX_COLUMNS`).
    #[access(WorldOnly)]
    fn client_far_surface(
        &self,
        columns: &[(i32, i32)],
    ) -> Result<Vec<Option<TerrainColumn>>, String>;
    /// Side: client.
    /// Read the CPU footprints of exact far-terrain tiles by `(tile_x, tile_z, level)`.
    /// A tile's world origin is `(tile_x, tile_z) * (16 << level)`; each response
    /// corresponds to one input. `None` means that exact tile is unavailable
    /// or far terrain is off, not that its cells are empty. A ready tile still
    /// covers the terrain the renderer keeps, which can lag live chunk edits.
    /// It does not generate, request, or load anything and never substitutes
    /// another level. Returns `Err` before reading if there is no client
    /// world or more than 256 tiles (65,536 cells) were requested.
    #[access(WorldOnly)]
    fn client_lod_columns(
        &self,
        tiles: &[(i32, i32, u8)],
    ) -> Result<Vec<Option<LodTileFootprint>>, String>;
    /// Side: client.
    /// Points the view at `entity` (`Minecraft.setCameraEntity`), as a server's camera packet
    /// does; the local player's own ref puts it back. True when the view now follows it; false,
    /// with nothing changed, for a stale ref, an entity this window is not shown, or one the
    /// camera cannot follow (only the local player and mobs). While the view is off the player,
    /// the player sends no moves (`LocalPlayer.isControlledCamera`). When the camera entity is
    /// removed, the view returns to the local player. A mod can also release the view by calling
    /// this with the player's ref; this client-only selection does not notify the server.
    #[access(WorldOnly)]
    fn set_camera_entity(&mut self, entity: EntityRef) -> bool;
    /// Side: client.
    /// The ordinary block-or-entity pick (Minecraft.hitResult), using the
    /// game's targeting ray, reach and occlusion. None without a client world
    /// or on a miss. Entity hits carry this client level's epoch. Unlike
    /// native_view_hit, this never traces distant terrain.
    #[access(ClientSetup)]
    fn crosshair_target(&self) -> Option<CrosshairTarget>;
    /// Side: client.
    /// Current targeting controls. Stale entity overrides are omitted. Reach comes from the
    /// player's vanilla interaction-range attributes, including server and equipment modifiers:
    /// this is the read for the player's block and entity reach.
    #[access(WorldOnly)]
    fn targeting(&self) -> ClientTargeting;
    /// Side: client.
    /// Set the window's targeting controls for subsequent picks. False, without changing any
    /// control, outside a client world or for a stale/self entity. Entity range, item attack
    /// range and (unless enabled here) occlusion are checked again when attacking. This does
    /// not change server reach checks or attack cooldowns. None clears an entity override.
    #[access(WorldOnly)]
    fn set_targeting(&self, targeting: ClientTargeting) -> bool;
    /// Side: client.
    /// The chunk sections the last drawn frame's camera sees (`LevelRenderer.visibleSections`):
    /// resident sections within the render distance that are inside the camera's frustum and
    /// reachable through the cave-culling occlusion graph, nearest the camera first, as
    /// `[x, y, z]` section coordinates (block position >> 4, so `y` is negative below block 0). Empty with no world, on the title screen, or before a frame
    /// has been drawn. Worked out on the call by one column walk, as the frame's own: call it
    /// once a frame, not per block.
    #[access(WorldOnly)]
    fn visible_sections(&self) -> Vec<[i32; 3]>;
    /// Side: client.
    /// The action bar line on screen (`Gui.overlayMessageString`, set by `show_action_bar` or a
    /// server's overlay message). None once it has timed out (`overlayMessageTime` reached
    /// 0, as vanilla stops drawing it) or when nothing was shown.
    #[access(WorldOnly)]
    fn action_bar_message(&self) -> Result<Option<Text>, TextFormError>;
    /// Side: client.
    /// The action bar line's ticks left (`overlayMessageTime`: 60 when it is shown, each time it
    /// is, and gone at 0; it fades over the last 20) and whether it cycles through the colours
    /// (`animateOverlayMessageColor`, a jukebox's "Now Playing"). None with no line on screen.
    #[access(WorldOnly)]
    fn action_bar_ticks(&self) -> Option<(i32, bool)>;
    /// Side: client.
    /// The bar vanilla puts above the hotbar now (`Hud.nextContextualInfoState`): with waypoints
    /// to show the locator bar, unless the mount is jumping or the experience changed in the last
    /// 100 ticks; without them the mount's jump bar, else the experience bar, else none.
    #[access(WorldOnly)]
    fn contextual_bar(&self) -> ContextualBar;
    /// Side: client.
    /// Ticks the selected item's name still shows above the hotbar (`Gui.toolHighlightTimer`):
    /// 0 when it is not showing. It counts down from the Notification Display Time option's
    /// ticks (40 at vanilla's default) and restarts when the selected stack changes.
    #[access(WorldOnly)]
    fn selected_item_name_ticks(&self) -> i32;
    /// Side: client.
    /// The creative screen's selected tab (`CreativeModeInventoryScreen.selectedTab`) as the tab's
    /// id (`minecraft:inventory` for the survival inventory tab, `minecraft:search`, a mod
    /// tab's registered id). None when the creative screen is not open.
    #[access(WorldOnly)]
    fn creative_selected_tab(&self) -> Option<Identifier>;
    /// Side: client.
    /// Every stack of the creative search tab, in its order (`CreativeModeTabs.searchTab()
    /// .getDisplayItems()`), with the stacks mods add to the tabs and the player's own permissions
    /// (`tryRebuildTabContents`). The creative screen need not be open, nor the player creative.
    #[access(WorldOnly)]
    fn creative_search_items(&mut self) -> Vec<ItemStack>;
    /// Side: client.
    /// Selects creative tab `tab` of the open creative screen (`CreativeModeInventoryScreen.selectTab`),
    /// as a click on it does: the search box empties on a different tab and the scrollbar goes to
    /// the top. False, with nothing changed, when the creative screen is not open or has no such
    /// tab. Fires `creative_tab_selected`.
    #[access(WorldOnly)]
    fn creative_select_tab(&mut self, tab: &Identifier) -> bool;
    /// Side: client.
    /// Builds the creative tabs again (`CreativeModeTabs.buildAllTabContents`), so that
    /// `build_creative_mode_tab_contents` is asked for its stacks anew, as after a change of the
    /// mod's settings. Done when the creative screen next ticks or opens, or the tabs are next
    /// read; the open tab keeps its first row.
    #[access(WorldOnly)]
    fn rebuild_creative_tabs(&mut self);
    /// Side: client.
    /// The page of tabs the open creative screen shows, from 0 (Fabric's
    /// `FabricCreativeModeInventoryScreen.getCurrentPage`). None when the creative screen is not
    /// open.
    #[access(WorldOnly)]
    fn creative_page(&self) -> Option<u32>;
    /// Side: client.
    /// How many pages of tabs the open creative screen has (`getPageCount`): 1 unless mods' tabs
    /// fill more. None when the creative screen is not open.
    #[access(WorldOnly)]
    fn creative_page_count(&self) -> Option<u32>;
    /// Side: client.
    /// Shows page `page` of the open creative screen (`switchToPage`), as its page buttons do: the
    /// page's first tab is selected unless the selected tab shows on every page. False, with
    /// nothing changed, when the creative screen is not open or has no such page.
    #[access(WorldOnly)]
    fn creative_set_page(&mut self, page: u32) -> bool;
    /// Side: client.
    /// Whether the pointer is over the creative screen's destroy item slot
    /// (`CreativeModeInventoryScreen.destroyItemSlot`, the bin at the survival inventory
    /// tab's lower right). False on every other tab and screen. A click there with the
    /// carried stack destroys it; a mod that has to act when that happens (Curios destroys
    /// worn curios) reads this from `screen_mouse_button_pressed_pre`.
    #[access(WorldOnly)]
    fn creative_destroy_slot_hovered(&self) -> bool;
    /// Side: client.
    /// Whether the world-space box `min`..`max` (block coordinates, `min` below `max` on each
    /// axis) touches the camera's view frustum of the last drawn frame
    /// (`Frustum.isVisible(AABB)` on `LevelRenderer.cullingFrustum`, or `capturedFrustum`): what a
    /// mod's own drawing tests before it submits geometry. Conservative as vanilla's is: a box
    /// near an edge may count as inside. The frustum includes the water mirror's. False on the
    /// title screen, before a frame has been drawn, or for a corner that is not finite.
    #[access(WorldOnly)]
    fn frustum_contains_box(&self, min: [f64; 3], max: [f64; 3]) -> bool;
    /// Side: client.
    /// Has the world drawn through the post chain `effect` (`post_effect/<path>.json` of a
    /// resource pack, as the server's `ClientboundPostEffects` and a spectated creeper name theirs;
    /// `GameRenderer.postEffect` with `effectActive`) after the server's chains and before the
    /// spectated mob's, composed with them, and None clears it. Only the world is drawn through
    /// it, not the GUI. A chain id no pack has draws nothing and is logged by the renderer. False,
    /// with nothing changed, on the title screen or with no world; the choice also ends when the
    /// world does.
    #[access(WorldOnly)]
    fn set_screen_post_effect(&mut self, effect: Option<&Identifier>) -> bool;
    /// Side: client.
    /// The chain `set_screen_post_effect` set (`GameRenderer.postEffect`), None when none is set.
    /// The server's and a spectated mob's chains are not reported here.
    #[access(WorldOnly)]
    fn screen_post_effect(&self) -> Option<Identifier>;
    /// Side: client.
    /// Writes the uniform block `block` of the post chains drawn from the next frame on, as a
    /// Java mod writes a `PostPass`'s `customUniforms` buffer every frame (Kairos Vibrance's
    /// sliders): `std140` is the block's bytes in std140 layout, in place of the values the
    /// chain's JSON gives it; an empty slice gives the JSON's back. It reaches every pass whose
    /// own GLSL declares a block of that name (the mod's chain, and a server's or pack's that
    /// shares the name). False, with nothing changed, past 128 bytes (vanilla's block size), for
    /// a length that isn't a whole number of 4-byte values, on the title screen or with no
    /// world; the values end when the world does.
    #[access(WorldOnly)]
    fn set_screen_post_effect_uniforms(&mut self, block: &str, std140: &[u8]) -> bool;
    /// Side: client.
    /// Has every finished frame drawn through the post chain `effect`, the HUD, the screens and the
    /// title included, as a mod does that runs one at the end of `GameRenderer.render`; None stops
    /// it. It needs no world and stays from one to the next, until a mod sets another. The
    /// chain's `minecraft:main` has no depth there: it reads 1. A chain id no pack has draws
    /// nothing and is logged by the renderer. `set_screen_post_effect` is the same for the world
    /// alone, under the HUD.
    #[access(WorldOnly)]
    fn set_frame_post_effect(&mut self, effect: Option<&Identifier>);
    /// Side: client.
    /// `set_screen_post_effect_uniforms` for the chain of `set_frame_post_effect`: the block
    /// `block` as `std140` bytes from the next frame on, an empty slice for the JSON's own
    /// values. It reaches that chain only, needs no world and stays until it is set again. False,
    /// with nothing changed, past 128 bytes and for a length that isn't a whole number of 4-byte
    /// values.
    #[access(WorldOnly)]
    fn set_frame_post_effect_uniforms(&mut self, block: &str, std140: &[u8]) -> bool;
    /// Side: client.
    /// The colour bytes of map `id` as this client has them (`MapItemSavedData.colors`, what
    /// `MapRenderer.MapInstance.data` holds): 128 by 128, row by row, each byte the base colour id
    /// times 4 plus a shade 0 to 3 (0 is no colour). None for a map no packet or save has
    /// given this client. `level_map_data` is the server's copy and needs a server.
    #[access(WorldOnly)]
    fn map_colors(&self, id: i32) -> Option<Vec<u8>>;
    /// Side: client.
    /// What map `id` marks as this client has it (`MapItemSavedData.getDecorations`), in drawing
    /// order: the players' arrows, banners with their names, frames and structures. A map held in
    /// hand shows them all, one in an item frame those with `shown_on_frame`. `MapRenderer` draws
    /// each sprite 8 map pixels wide about `(x / 2 + 64, y / 2 + 64)`, turned by `rot`. None for a
    /// map this client has not been sent. What mods add with the `map_decorations` hook is not here.
    #[access(WorldOnly)]
    fn map_decorations(&self, id: i32) -> Option<Vec<MapMarker>>;
    /// Side: client.
    /// How far the local player is through advancement `id`, as the client knows it
    /// (`ClientAdvancements.progress`, from the server's `ClientboundUpdateAdvancements`;
    /// the player's own state in single player): whether it is done and each criterion's state.
    /// None for an advancement this client was not sent, or with no world.
    #[access(WorldOnly)]
    fn advancement_progress(&self, id: &Identifier) -> Option<AdvancementProgressView>;
    /// Side: client.
    /// Replaces this client tick's crosshair block (`Minecraft.hitResult`) with one the mod traced
    /// itself, as a mod handing `GameRenderer.pick` its own `BlockHitResult` does (a block only the
    /// mod knows, such as an overlay drawn under another block). `pos` and `hit` are what the
    /// game's targeting reads from then on (`crosshair_target`, Pick Block, the clicks), and
    /// `outline` (block-local boxes `[min_x, min_y, min_z, max_x, max_y, max_z]`) is drawn as the
    /// selection outline instead of the block's, as each box's twelve edges. A held attack treats
    /// it as a block even where the world holds air, so `interaction_key_mapping_triggered` hears
    /// `Attack` with `InteractionAttempt::Held` every tick the button stays down; the game's own
    /// mining, use and pick act on the world's block at `pos` unless a mod cancels them there.
    /// It lasts until the next client tick starts: set it from each `client_tick_pre` the mod's
    /// trace finds its block. False, with nothing changed, without a client world, for a face that
    /// is not a unit axis, or a point or box that is not finite.
    #[access(WorldOnly)]
    fn set_crosshair_block(&mut self, pos: [i32; 3], hit: BlockHit, outline: &[[f64; 6]]) -> bool;
    /// Side: client.
    /// Replaces the ray that finds what the crosshair is on (`GameRenderer.pick`), for a camera
    /// that aims from beside the player: from the first point toward the second, met by blocks,
    /// fluids and every entity, other players too, within the player's reach counted from the
    /// first point. `None` is a ray that meets nothing: a miss. The outline, `crosshair_target`,
    /// the clicks and Pick Block follow it; the player's look, what F3 reads and an entity of
    /// `set_targeting` do not, and a block of `set_crosshair_block` goes before it. It lasts until
    /// the next client tick starts: set it from each `client_tick_pre`, and again between ticks for
    /// an outline that follows the frame. False, with nothing changed, without a client world and
    /// for two points that give no direction (the same one, or not finite).
    #[access(WorldOnly)]
    fn set_crosshair_ray(&mut self, ray: Option<[[f64; 3]; 2]>) -> bool;
    /// Side: client.
    /// `MultiPlayerGameMode.destroyDelay`: the ticks a held attack waits before it mines again
    /// (5 after a creative break or a finished block). 0 without a client world.
    #[access(WorldOnly)]
    fn destroy_delay(&self) -> u32;
    /// Side: client.
    /// Sets `MultiPlayerGameMode.destroyDelay`, as a mod breaking its own crosshair block from a
    /// held attack does: 5 after each break. The game counts it down only in a held attack it
    /// mines itself, so a mod that cancels the held attack counts it down there. False without a
    /// client world.
    #[access(WorldOnly)]
    fn set_destroy_delay(&mut self, ticks: u32) -> bool;
    /// Side: client.
    /// `Minecraft.rightClickDelay`: the ticks before a held use key uses again (4 after each
    /// use). 0 without a client world.
    #[access(WorldOnly)]
    fn use_delay(&self) -> u32;
    /// Side: client.
    /// Sets `Minecraft.rightClickDelay`, as a mod that places for the player does after its own
    /// placement (Bridging Mod's `delayPostBridging`). The game sets 4 as each use starts, before
    /// `interaction_key_mapping_triggered` and the use hooks, so a value set from those, or after
    /// the use, stands; the game counts it down once a client tick. False without a client world.
    #[access(WorldOnly)]
    fn set_use_delay(&mut self, ticks: u32) -> bool;
    /// Side: client.
    /// Replaces `Minecraft.hitResult` for the use key alone, as a mod's Mixin on
    /// `startUseItem` turning a miss into its own block hit does (Bridging Mod's assisted
    /// placement): the next uses act on the block at `pos` with `hit` (`useItemOn`), even with an
    /// entity in the crosshair. The crosshair, its outline, attack and Pick Block keep the game's
    /// own target (`set_crosshair_block` replaces it for all of them). It lasts until the next
    /// client tick starts: set it from each `client_tick_pre`. False, with nothing changed,
    /// without a client world, for a face that is not a unit axis, or a point that is not finite.
    #[access(WorldOnly)]
    fn set_use_target_block(&mut self, pos: [i32; 3], hit: BlockHit) -> bool;
    /// Side: client.
    /// What slot `slot` of the local player's inventory holds, as this client has it
    /// (`Inventory.getItem`): 0 to 8 the hotbar, 9 to 35 the rows above it, 36 to 39 the feet, legs,
    /// chest and head, 40 the off hand. None for an empty or unknown slot, and with no client world
    /// open. Sends nothing.
    #[access(ClientSetup)]
    fn local_inventory_slot(&self, slot: u32) -> Option<ItemStack>;
    /// Side: client.
    /// Whether the firework rocket `entity` was shot at an angle, from a crossbow or a dispenser
    /// (`FireworkRocketEntity.isShotAtAngle`), and so is drawn along its flight; one that flies
    /// straight up is not. None for anything else.
    #[access(WorldOnly)]
    fn firework_rocket_angled(&self, entity: u32) -> Option<bool>;
    /// Side: client.
    /// The coat of a horse, or the kind of a llama or trader llama (`Horse.getVariant`,
    /// `Llama.getVariant`), by its serialized name: `white`, `creamy`, `chestnut`, `brown`,
    /// `black`, `gray` or `dark_brown`; `creamy`, `white`, `brown` or `gray`. None for anything else.
    #[access(WorldOnly)]
    fn horse_variant(&self, entity: EntityRef) -> Option<&'static str>;
    /// Side: client.
    /// The kind of a mob its server tells every client. Of a chicken, a cow, a pig, a frog, a cat, a
    /// wolf and a zombie nautilus (`getVariant`) the id in its registry, `minecraft:warm`; of an
    /// axolotl, a parrot, a rabbit, a fox and a mooshroom the serialized name: `lucy`,
    /// `yellow_blue`, `white_splotched`, `snow`, `brown`; of a panda the gene it shows (`weak`);
    /// of a copper golem its weathering (`unaffected`, `exposed`, `weathered`, `oxidized`). None
    /// for anything else.
    #[access(WorldOnly)]
    fn mob_variant(&self, entity: EntityRef) -> Option<String>;
    /// Side: client.
    /// The dye colour of a sheep's wool, by its name (`light_blue`), and whether it is shorn
    /// (`Sheep.getColor`, `Sheep.isSheared`). None for anything else.
    #[access(WorldOnly)]
    fn sheep_wool(&self, entity: EntityRef) -> Option<(String, bool)>;
    /// Side: client.
    /// The type and the profession of a villager or a zombie villager, by their ids
    /// (`minecraft:plains`, `minecraft:shepherd`; `minecraft:none` for no work), and its level, from
    /// 1 to 5 (`VillagerData`). None for anything else.
    #[access(WorldOnly)]
    fn villager_data(&self, entity: EntityRef) -> Option<(String, String, i32)>;
    /// Side: client.
    /// Whether a wolf, a cat, a parrot or another animal of a `TamableAnimal`'s kind sits
    /// (`isInSittingPose`): the pose it is seen in, not the order it was given. None for anything
    /// else.
    #[access(WorldOnly)]
    fn in_sitting_pose(&self, entity: EntityRef) -> Option<bool>;
    /// Side: client.
    /// The radius of an area effect cloud now, in blocks, and whether it still waits to work
    /// (`AreaEffectCloud.getRadius`, `isWaiting`): a thrown potion's waits half a second.
    /// None for anything else.
    #[access(WorldOnly)]
    fn effect_cloud(&self, entity: EntityRef) -> Option<(f32, bool)>;
    /// Side: client.
    /// Whether the main arm of a player or a mob is the left one (`LivingEntity.getMainArm`), the
    /// window's own player's by its setting. None for anything else.
    #[access(WorldOnly)]
    fn main_arm_left(&self, entity: EntityRef) -> Option<bool>;
    /// Side: client.
    /// Whether a witch drinks a potion (`Witch.isDrinkingPotion`), which is no use of an item:
    /// `living_used_item_hand` has none for it. None for anything else.
    #[access(WorldOnly)]
    fn witch_drinking(&self, entity: EntityRef) -> Option<bool>;
    /// Side: client.
    /// Whether a panda is about to sneeze (`Panda.isSneezing`); None for anything else.
    #[access(WorldOnly)]
    fn panda_sneezing(&self, entity: EntityRef) -> Option<bool>;
    /// Side: client.
    /// Whether a panda is free to do something (`Panda.canPerformAction`): not on its back,
    /// scared, eating, rolling or sitting. None for anything else.
    #[access(WorldOnly)]
    fn panda_can_act(&self, entity: EntityRef) -> Option<bool>;
    /// Side: client.
    /// The sprite of a state's model that its crumbs are cut from
    /// (`BlockStateModelSet.getParticleMaterial`), `minecraft:block/stone`: its texture is the file
    /// `textures/<path>.png` of that namespace. A block part's `block_particle_sprite` is not
    /// asked. None for an unknown state or a model with no texture.
    #[access(WorldOnly)]
    fn block_state_particle_sprite(&self, state: BlockState) -> Option<String>;
    /// Side: client.
    /// Whether a camel or camel husk dashes (`Camel.isDashing`); None for anything else.
    #[access(WorldOnly)]
    fn camel_dashing(&self, entity: EntityRef) -> Option<bool>;
    /// Side: client.
    /// A horse's markings (`Horse.getMarkings`): `none`, `white`, `white_field`, `white_dots` or
    /// `black_dots`. None for anything else.
    #[access(WorldOnly)]
    fn horse_markings(&self, entity: EntityRef) -> Option<&'static str>;
    /// Side: client.
    /// Asked from `held_item_draw`: whether the hand belongs to an entity a screen draws (the
    /// inventory's player, a mod's `gui_entity`; `PictureInPictureRenderer`), not to the world's.
    /// False outside a draw.
    #[access(ClientSetup)]
    fn drawing_on_screen(&self) -> bool;
}
