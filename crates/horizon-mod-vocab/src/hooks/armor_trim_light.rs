//! The `armor_trim_light` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The light the trim of the worn `stack` is drawn in, on players, mobs, armour stands and in
    /// screen previews, the armour under it left as it is (`EquipmentLayerRenderer.renderLayers`'
    /// trim submit, whose packed light a mod changes). `light` arrives as None, the light of what
    /// wears it; set a packed one for the trim's own: 16 times sky light in bits 0..8 and 16 times
    /// block light in bits 8..16, as `held_item_draw` has it (`0xF0F0` is full bright, not
    /// vanilla's `0xF000F0`). Asked each frame a trimmed piece is drawn, of every item; a baby's
    /// armour draws no trim. Every listener sees what the ones before it wrote. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla EquipmentLayerRenderer.renderLayers)"
    )]
    fn armor_trim_light(stack: &ItemStack, light: &mut Option<u32>);
}
