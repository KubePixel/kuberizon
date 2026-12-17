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
    /// hid. Non-finite values leave the part as vanilla posed it. Every listener sees what the
    /// ones before it wrote.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla PlayerModel.setupAnim)"
    )]
    fn player_model_pose();
}
