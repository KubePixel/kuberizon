//! The `gui_layer_offset` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Where HUD layer `layer` goes, once per frame for each layer that drew something: `offset`,
    /// in GUI pixels, starts at `[0, 0]` and moves the layer's own drawing right and down (a pose
    /// translated around the layer). What mods draw in `gui_layer_pre` and `gui_layer_post` stays,
    /// and `hud_layer_bounds` tells the moved place. The ids are `gui_layer_pre`'s, a mod's own
    /// layers included. An `offset` that is not finite moves nothing. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "RenderGuiLayerEvent.Pre (its pose)"
    )]
    fn gui_layer_offset(layer: &str, offset: &mut [f32; 2]);
}
