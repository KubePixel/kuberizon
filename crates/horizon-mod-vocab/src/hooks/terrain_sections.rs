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
    /// Sections that replace far terrain appear whole and are not asked for, nor are those whose
    /// first mesh has nothing to draw (air, solid rock). Under a shader pack or
    /// Improved Transparency only `visibility` and the transform's translation apply, `visibility`
    /// from 32 blocks out as vanilla's does. Frames with a changed section in view draw the
    /// terrain without GPU culling. With no listener nothing is kept or asked. Client-side.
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
```

For an effect inside a section, give the terrain's shader functions of your own once, with
`host.set_terrain_shader(Some(WGSL))`: `terrain_position` moves each corner and `terrain_color`
colours each pixel, both told the section's age and visibility (`terrain_fog` changes the fog over
it, `terrain_sky` tells the sky behind it). Sections that build up from the
ground, and a world that curves away:

```wgsl
fn terrain_color(point: TerrainPoint, color: vec4<f32>) -> vec4<f32> {
    if point.block.y > point.age * 16.0 { discard; }
    return color;
}
fn terrain_position(point: TerrainPoint) -> vec3<f32> {
    let p = point.position;
    return p - vec3(0.0, dot(p.xz, p.xz) / 2048.0, 0.0);
}
```"#]
    fn terrain_sections(camera: [f64; 3], sections: &mut Vec<TerrainSection>);
}
