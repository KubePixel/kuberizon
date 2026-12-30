//! Host method declarations; access defaults and game forwarders are generated.
#![allow(unused_variables)]
use crate::*;
/// The client host's methods of the `client_render` area, implemented by the game and reached through [`crate::ClientHost`].
#[horizon_mod_api_macros::host_area]
pub trait ClientRenderClientHost {
    /// Atomically overwrite retained model copies; use [`InstanceGroupRef::write`].
    #[access(PublishedResources)]
    fn instance_group_write(
        &self,
        group: InstanceGroupRef,
        first: u32,
        instances: &[ModelInstance],
    ) -> Result<(), GroupError>;
    /// Set the drawn length; use [`InstanceGroupRef::set_len`].
    #[access(PublishedResources)]
    fn instance_group_set_len(&self, group: InstanceGroupRef, len: u32) -> Result<(), GroupError>;
    /// Replace the group pose; use [`InstanceGroupRef::set_group_transform`].
    #[access(PublishedResources)]
    fn instance_group_set_transform(
        &self,
        group: InstanceGroupRef,
        transform: [f32; 12],
    ) -> Result<(), GroupError>;
    /// Retire retained model copies; use [`InstanceGroupRef::destroy`].
    #[access(PublishedResources)]
    fn instance_group_destroy(&self, group: InstanceGroupRef) -> Result<(), GroupError>;
    /// Side: client.
    /// Asks `block_render_visibility` again for every state and, when the answers differ
    /// from those in use, remeshes every loaded section with them. Call it when your answer changes (a toggle key, a scan
    /// finishing) and once when the player joins, not every frame: a rebuild takes the workers a
    /// few seconds. With no part answering, nothing is asked and the mesher keeps its no-mod path.
    #[access(WorldOnly)]
    fn refresh_render_visibility(&mut self);
    /// Side: client.
    /// Asks `biome_colors` again for every biome and, when the colours
    /// differ from those in use, rebuilds every loaded section and the far
    /// terrain with them (`LevelRenderer.allChanged`, as changing Biome Blend
    /// does). Call it when your colours change (a new season, a new day of a
    /// slow fade) and once when the player joins, not every frame: a rebuild
    /// takes the workers a few seconds.
    #[access(WorldOnly)]
    fn refresh_biome_colors(&mut self);
    /// Side: client.
    /// Vanilla's `LevelRenderer.allChanged`, as F3+A: every loaded section is dropped and built again, and
    /// comes in anew (`terrain_sections` and the shader's `age` start over). For a change that no other
    /// refresh sees, such as another way to come in; not every frame, as it takes the workers a few seconds.
    #[access(WorldOnly)]
    fn rebuild_terrain(&mut self);
    /// Side: client.
    /// `Display.getBrightnessOverride` of a display this client is told of: block and sky light, 0 to 15 each.
    /// None without one, for another kind of entity or a stale handle.
    #[access(WorldOnly)]
    fn display_light_override(&self, entity: EntityRef) -> Option<(u8, u8)>;
    /// Side: client.
    /// NeoForge's `IBlockEntityExtension.requestModelDataUpdate`: the model data of the mod block
    /// entity at `pos` changed, ask `block_model_data` again and remesh the sections that can show
    /// it. Batched: the answer is asked once at the end of the tick however many requests came,
    /// and nothing is remeshed when it equals the last one. Nothing happens at a position with no
    /// mod block entity, or when no mod registered a model property.
    #[access(WorldOnly)]
    fn request_model_data_update(&mut self, pos: [i32; 3]);
    /// Side: client.
    /// Vanilla's `LevelExtractor.setBlocksDirty(x0, y0, z0, x1, y1, z1)`: every loaded section of
    /// this client's level holding a block of the box `min..=max` grown by one block on each side
    /// remeshes, even when none of its blocks changed. For a mod whose section geometry
    /// (an `add_section_geometry` renderer) or render answers changed at a position without a block write there:
    /// pass `(pos, pos)` for one block, as vanilla's `setBlocksDirty` after a block update does.
    /// Sections outside the loaded columns or the level's height are skipped.
    #[access(WorldOnly)]
    fn set_blocks_dirty(&mut self, min: [i32; 3], max: [i32; 3]);
    /// Side: client.
    /// NeoForge's `ILevelExtension.getModelDataManager().getAt(pos)`: the model data stored for
    /// the block at `pos`, by property id, as `block_model_data` last answered; empty where none
    /// is set. For code outside meshing: a mesh job reads the data it captured at dispatch through
    /// `BlockAndTintGetter::model_data`.
    #[access(WorldOnly)]
    fn level_model_data(&self, pos: [i32; 3]) -> Vec<ModelEntry>;
    /// Side: client.
    /// A mod's own RGBA image, uploaded into the HUD atlas slot
    /// `MOD_IMAGE_SPRITE` and drawn with
    /// `native_sprite`: its own source rectangle crops and stretches it. `rgba`
    /// is `width * height` pixels of four bytes, each side at most
    /// `MOD_IMAGE_SIZE`; false when it is not that
    /// size. The upload costs a texture patch of the image, so send one when the
    /// image changed, not every frame.
    ///
    /// The slot exists whenever a client mod, native or wasm, is loaded: the atlas packs it at
    /// load and on a resource reload, with no mixin and no opt-in. It is one image for all mods
    /// together: a second mod's write replaces the first's.
    #[access(WorldOnly)]
    fn mod_image(&mut self, width: u32, height: u32, rgba: &[u8]) -> bool;
    /// Side: client.
    /// Vanilla's `TextureManager.register(id, new DynamicTexture(...))`, without a resource
    /// reload: the calling mod's image `id` from `rgba`, `width * height` pixels of four bytes, row
    /// by row from the top left, placed in the mod's half of the GUI atlas's page for dynamic
    /// textures (a mod's first image picks the half fewer mods use, so a second mod gets the half
    /// the first does not). `id` names it as a GUI sprite of `width` x `height` pixels:
    /// `DrawContext::sprite`, an inline `TextObject::Atlas` of `minecraft:gui` and
    /// [`gui_sprite`](Self::gui_sprite) draw and find it as they do any GUI sprite, and its pixels
    /// reach the GPU with the next frame. It lasts, through resource reloads, until
    /// [`free_dynamic_texture`](Self::free_dynamic_texture) or the game's end.
    ///
    /// An image longer than 1024 on a side, or that finds no room in the half (about 4 MiB), gets a
    /// texture of its own, which the GPU holds only while a frame draws it. `DrawContext::sprite`
    /// and `texture`, `WorldDrawContext::textured_quads` and `screen_texture` draw it as any other;
    /// what needs a place in the atlas does not find it: `gui_sprite`, inline text objects, capes.
    ///
    /// With an empty `rgba` the image starts transparent. Make a large one so and paint the parts
    /// that change with [`update_dynamic_texture_part`](Self::update_dynamic_texture_part): 2048 x
    /// 2048 pixels are 16 MiB, about 30 ms of the 100 ms a wasm mod's hook has, and more than all
    /// of it in an unoptimized game.
    ///
    /// Refused by name, with nothing changed and nothing allocated, as [`DynamicTextureError`]
    /// lists: `Unavailable` when the atlas has no page, `NotOwned` for an id outside the mod's
    /// namespaces, `BadSize` for a side of 0 or pixels, if any, that are not `width * height * 4` bytes,
    /// `TooLarge` for a side past [`DYNAMIC_TEXTURE_MAX_SIDE`], `NameTaken` for an id that
    /// already names an image or a GUI sprite in either of its forms (`ns:path` and
    /// `ns:gui/sprites/path`), and `OverBudget` past the mod's [`DYNAMIC_TEXTURE_MOD_IMAGES`]
    /// images or [`DYNAMIC_TEXTURE_MOD_BYTES`] of pixels. The game keeps a copy of the pixels, counted in the byte
    /// budget, to upload them again into a rebuilt atlas.
    #[access(WorldOnly)]
    fn create_dynamic_texture(
        &mut self,
        id: &Identifier,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), DynamicTextureError>;
    /// Side: client.
    /// Vanilla's `DynamicTexture.upload` of new pixels: the calling mod's image `id` takes
    /// `rgba`, `width * height` pixels of four bytes, from the next frame on. The size may change:
    /// the sprite `id` takes the new size, in the place the image holds when it fits there, or in
    /// a new one. Each update is one copy into the kept pixels and one upload of the image, so send
    /// one when the image changed, not every frame, and
    /// [`update_dynamic_texture_part`](Self::update_dynamic_texture_part) when only a part did.
    ///
    /// Refused by name, with nothing changed, as [`DynamicTextureError`] lists: `Unavailable`,
    /// `NotOwned`, `Unknown` for an id that names no image, `BadSize`, `TooLarge`, and `OverBudget`
    /// when the new size would pass [`DYNAMIC_TEXTURE_MOD_BYTES`].
    #[access(WorldOnly)]
    fn update_dynamic_texture(
        &mut self,
        id: &Identifier,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), DynamicTextureError>;
    /// Side: client.
    /// Vanilla's `TextureManager.release`: frees the calling mod's image `id`. The GUI sprite
    /// `id` is gone at once, its room goes back to the mod's half of the page, and the image and
    /// its bytes go back to the mod's budget. Refused by name, with nothing changed:
    /// `Unavailable`, `NotOwned` for an id outside the mod's namespaces or another mod's image,
    /// and `Unknown` for one that names no image.
    #[access(WorldOnly)]
    fn free_dynamic_texture(&mut self, id: &Identifier) -> Result<(), DynamicTextureError>;
    /// Side: client.
    /// Shows your own cube behind the title and its screens (`PanoramaRenderer`): `faces` are six PNG
    /// files in the order of `panorama_0.png` to `panorama_5.png`, squares of one size, at most 2048
    /// pixels a side; an empty list brings the game's own back. The new cube fades in over the old
    /// one in `fade` seconds, or appears at once with 0; a call during a fade starts from the cube
    /// that was coming in. It turns as the game's does, survives a resource reload and stays until
    /// another call, from any mod, or the game's end.
    ///
    /// False, with nothing changed, for anything else than six such files or none, and where no
    /// window draws. The files are decoded in the call, about a frame's time for 1024 pixels, so send
    /// them once, not every frame.
    #[access(ClientSetup)]
    fn set_title_panorama(&mut self, faces: &[Vec<u8>], fade: f32) -> bool;
    /// Side: client.
    /// What the calling mod may still create: images and bytes of pixels left of its
    /// [`DYNAMIC_TEXTURE_MOD_IMAGES`] and [`DYNAMIC_TEXTURE_MOD_BYTES`]. These are limits of the
    /// game's, which vanilla's `TextureManager` does not have. `Unavailable` when the atlas has no page, `NotOwned` when no
    /// mod is calling.
    #[access(WorldOnly)]
    fn dynamic_texture_budget(&self) -> Result<DynamicTextureBudget, DynamicTextureError>;
    /// Side: client.
    /// For a client mod drawing a block's faces itself (a copycat drawing its material's, from
    /// `block_sprites`): the 0xRRGGBB colour a face of `state` with tint index `tint_index`
    /// (`FaceSprite::tint_index`) is multiplied by at `pos`, as the chunk mesher tints it there
    /// (`BlockColors.getColor`, biome blend included: grass, foliage and water follow the biome
    /// around `pos`). None for an untinted face (-1, or an index past the state's tints). Reads
    /// this client's copy of the world.
    #[access(WorldOnly)]
    fn block_tint_color(&self, state: BlockState, tint_index: i32, pos: [i32; 3]) -> Option<u32>;
    /// Side: client.
    /// Published asset/data read: available in Setup, Reloading and World.
    /// For a client mod: what each resolved block state draws on its six sides, preserving
    /// its properties without reparsing names. Resolve states once at load. Each face's sprite (array and
    /// layer, as `WorldDrawn::block_sprites` cuts them) and its texture by the name `cube` and `quad` take,
    /// where it lies on the side, how its texture runs across it (`FaceSprite::quad_on` draws it on another
    /// block's box, turned as its model turns it), its tint source and index (`block_tint_color`) and
    /// whether it is cut out, translucent or animated; its particle sprite; whether it is a plain
    /// cube. None for a block the game does not know. The model is the state's first random variant. API
    /// 380.
    #[access(PublishedResources)]
    fn block_sprites(&self, blocks: &[BlockState]) -> Vec<Option<BlockSprites>>;
    /// Side: client.
    /// Published asset/data read: available in Setup, Reloading and World.
    /// For a client mod: each texture's sprite by name (`minecraft:block/stone`, `block/stone`), none for one no
    /// model uses. API 380.
    #[access(PublishedResources)]
    fn texture_sprites(&self, textures: &[&str]) -> Vec<Option<SpriteRef>>;
    /// Side: client.
    /// Published asset/data read: available in Setup, Reloading and World.
    /// For a client mod reading an animation (AE2 and GuideME copy or draw it, Fusion's connected
    /// textures follow it): the frame list of the animated sprite `sprite` (a name as
    /// `texture_sprites` takes it), what `SpriteContents.AnimatedTexture`'s `frames` and
    /// `interpolateFrames` hold: each step's frame index and tick count, in order, and
    /// whether frames blend. None for a sprite no model uses or one that does not animate. The arrays
    /// always hold the frame being shown; `FrameInfo.index` counts frames of the texture's strip.
    #[access(PublishedResources)]
    fn sprite_animation(&self, sprite: &str) -> Option<SpriteAnimation>;
    /// Side: client.
    /// Published asset/data read: available in Setup, Reloading and World.
    /// For a client mod reading the player's own block textures (resource packs included) on the CPU: a map
    /// averaging each block's top colour, a software renderer. Each sprite's (`block_sprites`, `texture_sprites`)
    /// RGBA8, rows top to bottom, square, every one the arrays' edge (`rgba.len()` is edge × edge × 4): the pixels
    /// the arrays were filled with when the resources loaded, so an animated sprite's is the frame it starts on.
    /// None for a sprite past the arrays' layers, and for all of them on a client that loaded no pixels. The
    /// pixels are kept compressed once the GPU has them: one call uncompresses them all once, so ask for every
    /// sprite at once and again only when `block_sprites_version` changes. `Err`, reading nothing, for more than
    /// 256 MiB of pixels in one call (`MAX_SPRITE_PIXEL_BYTES`, the default texture budget: every layer fits
    /// unless the player raised `textureBudgetMiB`; ask in parts then).
    #[access(PublishedResources)]
    fn sprite_pixels(&self, sprites: &[SpriteRef]) -> Result<Vec<Option<Vec<u8>>>, String>;
    /// Side: client.
    /// Published asset/data read: available in Setup, Reloading and World.
    /// For a client mod: where GUI sprite `sprite` lies in the GUI atlas and its size, none for one the atlas lacks
    /// (a server's metrics-only atlas lacks them all). The atlas names vanilla's sprites by path alone
    /// (`gui/sprites/container/slot`) and a mod's with its namespace (`mymod:gui/panel`).
    #[access(PublishedResources)]
    fn gui_sprite(&self, sprite: &Identifier) -> Option<AtlasRegion>;
    /// Side: client.
    /// For a client mod drawing a player's model itself (a 3D map, a portrait): where the player's
    /// skin and cape lie in the GUI atlas, and whether the model is slim, as this client draws that
    /// player: the downloaded skin once it is in the atlas, the profile's default until then. The
    /// regions hold for this frame (a later download or another player's skin can take a slot),
    /// so ask each frame you draw. None for an entity that is not a player or a mannequin this
    /// client shows, and for a stale handle.
    #[access(WorldOnly)]
    fn player_skin(&self, entity: EntityRef) -> Option<PlayerSkin>;
    /// Side: client.
    /// Published asset/data read: available in Setup, Reloading and World.
    /// For a client mod: changes each time the resources load (a resource pack turned on or off can move every
    /// sprite): ask `native_block_sprites` again then. API 380.
    #[access(PublishedResources)]
    fn block_sprites_version(&self) -> u64;
    /// Side: client.
    /// The torch light flicker the lightmap adds to block light (vanilla's
    /// `LightTexture.blockLightRedFlicker`, `LightmapRenderStateExtractor.blockLightFlicker` in 26.3,
    /// which Fabric mods such as Polytone and Wakes shadow): a value near 0 that every client tick
    /// moves by a small random step and then keeps 90% of. 0 before any world ticks.
    #[access(ClientSetup)]
    fn block_light_flicker(&self) -> f32;
    /// Side: client.
    /// Set the torch light flicker [`Self::block_light_flicker`] reads. The next frames light blocks
    /// with it and the next client ticks go on from it (a random step, then 90% kept), so a value a
    /// mod wants to hold is set again every tick. A value that is not finite changes nothing.
    #[access(ClientSetup)]
    fn set_block_light_flicker(&mut self, flicker: f32);
    /// Side: client.
    /// Submit a feature of `feature_type` (see `Hooks::register_feature_renderers`) from an
    /// entity renderer, layer, block entity drawing part or `submit_custom_geometry`. It is
    /// drawn this frame by the type's renderer; `FeatureError::UnknownType` when no mod
    /// registered the type.
    #[access(WorldOnly)]
    fn submit_feature(
        &self,
        feature_type: &str,
        feature: &RenderFeature,
    ) -> Result<(), FeatureError>;
    /// Side: client.
    /// Leaves the block at `pos` out of its section's mesh (`hidden`) or puts it back: the
    /// mesher sees air there, so the block draws nothing, its neighbours' faces toward it show
    /// and it occludes nothing (`SectionCompiler.compile` with `getRenderShape` INVISIBLE and
    /// `isSolidRender` false for that position, as A Good Place hides a block while its
    /// placement animation draws it). Its section and the ones beside it remesh. The block
    /// itself, its collision and its block entity stay; a block entity is still drawn. The mark
    /// stays through block changes until it is cleared, and goes with the chunk when it
    /// unloads. False where the chunk is not loaded, `pos` is outside the build height or
    /// nothing changes.
    #[access(WorldOnly)]
    fn set_block_render_hidden(&mut self, pos: [i32; 3], hidden: bool) -> bool;
    /// Side: client.
    /// For a client mod drawing another player with that player's skin
    /// (`BlockEntityDrawContext::model_part`, as `local_player_arm_skin` gives this window's
    /// own): `(sprite, slim)`, the atlas sprite of the skin this client draws for `entity` (as
    /// [`Self::player_skin`] has it: the downloaded skin once it is in the atlas, the profile's
    /// default until then) and whether the model is slim; draw `minecraft:player_slim#main` when
    /// `slim`, `minecraft:player#main` otherwise. None for an entity that is not a player or a
    /// mannequin this client shows, and for a stale handle. A later download can change the
    /// sprite: ask each frame you draw.
    #[access(WorldOnly)]
    fn player_skin_sprite(&self, entity: EntityRef) -> Option<(&str, bool)>;
    /// Side: client.
    /// For a client mod building geometry from a skin (`NativeImage.getPixel` of a player's
    /// `SkinTextureDownloader` image; 3D skin layers): the pixels of the skin atlas sprite `skin`
    /// (`player_skin_sprite`'s, `skull_draw`'s or [`Self::head_item_skin`]'s), RGBA8 with rows top
    /// to bottom, and its width and height: 64 by 64, a legacy 64 by 32 skin laid out anew as
    /// vanilla does, or a resource pack's own size for a default skin. A cape's sprite answers
    /// too. None for a sprite the atlas lacks. It can copy a whole atlas: ask once for each sprite
    /// and again after `block_sprites_version` changes; a downloaded skin's sprite names its image,
    /// so another download is another sprite.
    #[access(WorldOnly)]
    fn skin_pixels(&self, skin: &str) -> Option<(Vec<u8>, [u32; 2])>;
    /// Side: client.
    /// The atlas sprite of the skin the player head `stack` is drawn with
    /// (`PlayerHeadSpecialRenderer.extractArgument`): its profile's once downloaded, the
    /// profile's default until then, steve without a profile. None for any other item.
    #[access(WorldOnly)]
    fn head_item_skin(&self, stack: &ItemStack) -> Option<String>;
    /// Side: client.
    /// The picture of `stack` as a slot draws it (`GuiGraphicsExtractor.item`), read back: `size`
    /// by `size` RGBA8 pixels, rows top to bottom, straight alpha, for a mod that takes an item's
    /// colours. The model with its tints and GUI light, cut to the slot; no glint, count or
    /// damage bar. 16 gives a flat item's own texels at vanilla's resolution. None for an empty
    /// stack or a `size` outside 1 to 256. It is drawn on the CPU and can copy a whole atlas: ask
    /// once for each item, not each frame.
    #[access(WorldOnly)]
    fn item_pixels(&self, stack: &ItemStack, size: u32) -> Option<Vec<u8>>;
    /// Side: client.
    /// Vanilla's `CommandEncoder.writeToTexture` of a part of a `DynamicTexture`: the calling mod's
    /// image `id` takes `rgba`, `size` (width, height) pixels of four bytes, at `at` from its top
    /// left, from the next frame on. Only the parts written upload, so an image of many cells that
    /// change one at a time (a map, a trail on water) costs its changed cells. Refused with nothing
    /// changed: `Unavailable`, `NotOwned`, `Unknown`, and `BadSize` for a side of 0, pixels that
    /// are not `width * height * 4` bytes and a part past the image's edges.
    #[access(WorldOnly)]
    fn update_dynamic_texture_part(
        &mut self,
        id: &Identifier,
        at: [u32; 2],
        size: [u32; 2],
        rgba: &[u8],
    ) -> Result<(), DynamicTextureError>;
    /// Side: client.
    /// Draws `meshes` in place of cubes on every model that wears the skin sprite `skin`
    /// (`player_skin_sprite`'s, or [`Self::head_item_skin`]'s for a player head), as a mod does that
    /// swaps `ModelPart.render` of a skin's outer layer for one with depth. The faces go through all
    /// the part goes through: its pose, the hurt colour, the opacity of a player only its team sees,
    /// the glowing outline, Skin Customization and what `render_player_pre` hides. So they show on
    /// players, mannequins, the player drawn in a screen, the bare first-person arm, and, with
    /// [`SkinMeshes::skull_hat`], player heads worn or drawn as an item (a placed one is
    /// `skull_draw`'s). Set once for a skin, not each frame: they stay until set anew, until None
    /// takes them away, or until the player leaves the world. False with nothing changed for more
    /// than [`SKIN_MESH_POLYGONS`](crate::SKIN_MESH_POLYGONS) faces, a number that is not finite, a
    /// 513th skin, and None for a skin without meshes.
    #[access(WorldOnly)]
    fn set_skin_meshes(&mut self, skin: &str, meshes: Option<SkinMeshes>) -> bool;
    /// Side: client.
    /// Give the terrain's shader functions of this mod's own, in WGSL, from the next frame on;
    /// `None` takes them back. One or more of:
    ///
    /// - `fn terrain_position(point: TerrainPoint) -> vec3<f32>`, for each corner: where it is
    ///   drawn, in blocks from the camera. Vanilla's is `point.position`.
    /// - `fn terrain_color(point: TerrainPoint, color: vec4<f32>) -> vec4<f32>`, for each pixel:
    ///   its lit texel before the fog, in place of vanilla's fade-in,
    ///   `vec4(mix(point.fade, color.rgb, point.visibility), color.a)`.
    /// - `fn terrain_fog(point: TerrainPoint, color: vec3<f32>, fog: vec4<f32>) -> vec3<f32>`, for
    ///   each pixel: that colour in the fog, whose own is `fog.rgb` and whose part here `fog.a`.
    ///   Vanilla's is `mix(color, fog.rgb, fog.a)`.
    ///
    /// They can call `terrain_sky(point: TerrainPoint) -> vec3<f32>`, the sky's colour behind the
    /// point with its sunrise, for land that comes out of the sky or ends in it; without the sun,
    /// moon, stars and custom skies, and the fog's colour where the sky has no disc (the Nether,
    /// the End, under water).
    ///
    /// `TerrainPoint` has `position` (from the camera) and `block` (from the section's lowest
    /// corner), in blocks, `visibility` (0 to 1) and `fade`, the colour it comes out of, as the
    /// `terrain_sections` hook left them, `age`, seconds since the section's first mesh came (3600
    /// at most, and for far terrain), `seen`, seconds since the section was first in view (0 before
    /// that, 3600 once `terrain_sections` lists it no more), `time`, seconds of game time that
    /// start over every 1200, and
    /// `section`, the section's coordinates, each from 0 to 1023 and over again (0 for far
    /// terrain): the same for all its points, whatever the camera does.
    /// Start any other name with the mod's id. A function that does not compile is refused with
    /// its line and why, and nothing changes; one the graphics device refuses is logged and the
    /// terrain draws as before. One mod's at a time: refused while another's is there.
    ///
    /// Terrain blocks and fluids alone: entities, block entities and the block outline stay where
    /// they are, and a section is culled where it stands. Not under a shader pack or Improved
    /// Transparency. Functions that move no corner and name neither `age`, `seen` nor
    /// `section` cost little: only a frame with a section still coming in (`terrain_sections`) in
    /// view draws without GPU culling. With any other, every frame does. The pipelines are
    /// built in the frame after: set it once, not each tick.
    #[access(PublishedResources)]
    fn set_terrain_shader(&mut self, functions: Option<&str>) -> Result<(), String>;
    /// Side: client.
    /// Seconds since the section whose lowest corner is `origin` (`TerrainSection::origin`) was
    /// first in view, for land that comes in when the player first looks at it. None before that,
    /// and for a section the `terrain_sections` hook does not list. Counted while a mod changes
    /// some section or the terrain's shader: one that waits to be seen keeps `visibility` 0 (or
    /// its start) and `done` false until then.
    #[access(WorldOnly)]
    fn terrain_section_seen(&self, origin: [i32; 3]) -> Option<f32>;
}
