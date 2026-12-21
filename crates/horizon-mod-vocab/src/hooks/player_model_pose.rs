//! The `player_model_pose` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The pose of a player's model this frame, written by a mod after vanilla's animation
    /// (`PlayerModel.setupAnim`'s return, as Player Animation Library animates every player):
    /// asked once a frame for each player drawn, other players and this window's own (third
    /// person, or first person when `render_first_person_body` opted in), after its
    /// `render_player_pre` and `render_living_pre` were not canceled. Client-side.
    /// `player` is its render state and `who` its name and whether it is this window's own.
    /// `parts` holds the humanoid parts as vanilla posed them (`PosedParts`, the same values
    /// `render_player_post` reads): write a part's `pose` (position in texels relative to its
    /// parent, rotation in radians, scale) through `parts.get_mut(part)`. Every model drawn for
    /// the player then takes the written parts, as vanilla's copy their pose from the body: the
    /// body, its armour, its cape and ears, and the arms its held items follow. The overlay
    /// parts (`Hat`, `Jacket`, the sleeves and pants) are children of the part they cover and
    /// move with it. Setting `visible` false leaves the part (and its children) out of the body
    /// as `render_player_pre`'s `hidden` does; setting it true does not show a part vanilla
    /// hid. Non-finite values leave the part as vanilla posed it. `transform` moves the whole
    /// model and every layer drawn on it (armour, held items, cape, elytra), as a mod bends the
    /// body with the pose stack where `LivingEntityRenderer.submit` calls `scale`: a row-major
    /// 3x4 matrix, the identity on entry, in blocks in the model's space there (origin at the
    /// feet, turned with the body; +x the player's left, +y down, -z ahead), before the player's
    /// 0.9375 scale. `right_item` and `left_item` move what that hand holds, in the hand's space
    /// right after `translateToHand` (the arm's pivot, turned with the arm), before
    /// `ItemInHandLayer` turns the item; `cape` and `elytra` move those layers' models where
    /// they start drawing (the cape after its step out over a chestplate), in the model's space.
    /// All are row-major 3x4 matrices in blocks, the identity on entry; one with a non-finite
    /// value is ignored. Every listener sees what the ones before it wrote.
    /// `body_yaw` is the body's yaw in degrees (`LivingEntityRenderState.bodyRot`, the
    /// player's `yBodyRot` this frame): set it and the whole model turns to it, as a mod's
    /// write of `yBodyRot` before `setupAnim` turns it (Not Enough Animations' rotation lock
    /// and ladder turn), while the head keeps looking where it did (its `y_rot` is turned back
    /// by the same amount, vanilla's head yaw being relative to the body). A non-finite value
    /// is ignored.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla PlayerModel.setupAnim)"
    )]
    fn player_model_pose(
        player: &MobRender<'_>,
        who: &PlayerRender<'_>,
        parts: &mut PosedParts,
        transform: &mut [f32; 12],
        right_item: &mut [f32; 12],
        left_item: &mut [f32; 12],
        cape: &mut [f32; 12],
        elytra: &mut [f32; 12],
        body_yaw: &mut f32,
    );
}
