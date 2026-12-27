//! The `terrain_sections` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The terrain sections still coming in, before the world is drawn (vanilla's chunk fade-in,
    /// `LevelRenderer.extractSectionDrawGroups` and `terrain.vsh`'s `ChunkVisibility`): asked once a
    /// frame, with all of them, while there is one. A section is in the list from its first upload
    /// until its [`TerrainSection::done`](mod_api::TerrainSection::done) is left true, wherever the
    /// camera looks, in no order. Change its
    /// `visibility`, `mix` and `transform` to make it come in another way: sections that rise in half
    /// a second set `transform[7]` (blocks up) by `age` and `done` from 0.5 on. Each listener sees what
    /// the ones before it wrote; the list's length and order must stay. A value that is not finite
    /// leaves vanilla's for that section.
    ///
    /// Sections that replace far terrain appear whole and are not asked for. Under a shader pack or
    /// Improved Transparency only `visibility` and the transform's translation apply, `visibility`
    /// from 32 blocks out as vanilla's does. Frames with a changed section draw the terrain without
    /// GPU culling. With no listener nothing is kept or asked. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla SectionRenderDispatcher.RenderSection.getVisibility)"
    )]
    #[notes = r#"## Sections that come in

`terrain_sections` lists the chunk sections whose first mesh just arrived, once a frame, and lets a
mod choose how they appear: fade from another colour, rise, grow. A section leaves the list when
`done` stays true, so a mod keeps it false until its own animation is over:

```rust,ignore
fn terrain_sections(&self, _: &dyn ClientHost, event: &mut TerrainSectionsEvent<'_>) {
    for section in event.sections.iter_mut() {
        let t = (section.age / 0.5).min(1.0);
        section.visibility = t;
        section.transform[7] = -16.0 * (1.0 - t) * (1.0 - t);
        section.done = t >= 1.0;
    }
}
```"#]
    fn terrain_sections(camera: [f64; 3], sections: &mut Vec<TerrainSection>);
}
