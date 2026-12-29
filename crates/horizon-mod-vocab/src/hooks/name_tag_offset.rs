//! The `name_tag_offset` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Where the name tag of `entity`, of type `kind`, is drawn this frame, once it is known to
    /// show (after `render_name_tag`): `offset`, in blocks along the world's axes, moves it from
    /// its place over the entity (`EntityAttachment.NAME_TAG`), with the lines under the name.
    /// Asked for mobs, players, armor stands and item frames. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla EntityRenderState.nameTagAttachment)"
    )]
    fn name_tag_offset(entity: u32, kind: &str, offset: &mut [f64; 3]);
}
