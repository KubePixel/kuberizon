//! What a mod changes of a terrain section that just appeared (`Hooks::terrain_sections`).

/// A terrain section still coming in, as this frame draws it. The game fills it with vanilla's
/// own fade-in; a mod changes the fields it wants, or none.
#[derive(Clone, Copy, Debug, PartialEq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct TerrainSection {
    /// The section's lowest corner, in blocks. Read only: a changed value is ignored.
    pub origin: [i32; 3],
    /// Seconds since its first mesh was uploaded (`RenderSection.uploadedTime`); meshing it again
    /// does not start it over. Read only.
    pub age: f32,
    /// How much of it shows, 0 to 1: it is drawn mixed that far from `mix` to its own colours.
    /// Vanilla's (`RenderSection.getVisibility`) on entry, which holds only from 32 blocks out and
    /// is lost over the 16 before (`terrain.vsh`'s `chunkVisibility`); a value a mod gives holds
    /// at any distance. The section's block entities wait for 0.3, as vanilla's.
    pub visibility: f32,
    /// The colour it comes out of, `0xRRGGBB`; `None` is the fog's colour, vanilla's.
    pub mix: Option<u32>,
    /// How its geometry is moved: a row-major 3x4 matrix in blocks from `origin`, axes along the
    /// world's, the identity on entry. It is still culled where it stands, and its block entities
    /// and entities stay there (`block_entity_pose` and `entity_draw` move those).
    pub transform: [f32; 12],
    /// Nothing more is asked about it: from the next frame it is whole and in its place. On entry
    /// whether vanilla's fade-in is over, so a mod with a longer one sets it false until its own
    /// is. It is asked again only when its column is loaded again.
    pub done: bool,
}

impl TerrainSection {
    /// [`Self::transform`] of a section in its place.
    pub const IN_PLACE: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

    /// A section as the game hands it: whole in shape and place.
    pub fn new(origin: [i32; 3], age: f32, visibility: f32, done: bool) -> Self {
        Self {
            origin,
            age,
            visibility,
            mix: None,
            transform: Self::IN_PLACE,
            done,
        }
    }
}
