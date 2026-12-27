//! The `player_cape_textures` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The cape and the wings of a player this frame (`AvatarRenderState.skin` and `showCape`, as
    /// `AvatarRenderer.extractRenderState` leaves them): asked once a frame for each player drawn,
    /// other players and this window's own, after its `render_player_pre` and `render_living_pre`
    /// were not canceled, for each mannequin (`who` has its profile's name, empty without one), and
    /// for each picture of a player on a screen (the inventory's, `DrawContext::entity`).
    /// Client-side. `player` is its render state and `who` its name and whether it is this
    /// window's own.
    /// `cape` is the texture `CapeLayer` draws, none for a player without one: the name of an atlas
    /// sprite, which `BlockEntityDrawContext::quad` and `model_part` take in `render_player_post`,
    /// so a mod that draws the cape itself keeps the name and sets `show_cape` false. Set it to a texture of the mod's
    /// (`mymod:entity/cape`) or to the id of a dynamic texture (`create_dynamic_texture`; an
    /// animated cape updates it or names another each frame). The whole picture is the cape's
    /// 64x32 layout, at any size twice as wide as high; see-through pixels show what is behind.
    /// A name the atlas lacks draws no cape. `elytra` is the texture worn wings draw
    /// (`PlayerSkin.elytra`), in the elytra's 64x32 layout; none, as it comes, leaves them the
    /// cape's while `show_cape`, else the elytra's own. `show_cape` is the player's Skin
    /// Customization: set it false to draw no cape, true to draw one the player hides. An
    /// invisible player, one with wings on and one whose cape `render_player_pre` hid draw no
    /// cape whatever it says. Every listener sees what the ones before it wrote.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla AvatarRenderer.extractRenderState)"
    )]
    fn player_cape_textures(
        player: &MobRender<'_>,
        who: &PlayerRender<'_>,
        cape: &mut Option<String>,
        elytra: &mut Option<String>,
        show_cape: &mut bool,
    );
}
