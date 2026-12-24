//! The `screen_texture` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The game is about to draw a stock screen's own texture (`GuiGraphicsExtractor.blit` in
    /// `extractBackground`): a container's panel, the creative tab's, a book's page or the recipe
    /// book's. `texture` names it as an atlas sprite, vanilla's path without `textures/` and
    /// `.png` (`gui/container/generic_54`, `gui/book`, `gui/recipe_book`). Set `replacement` to
    /// draw another in its place: a texture of the mod's (`mymod:gui/chest`) or the id of a
    /// dynamic texture (`create_dynamic_texture`). It has the stock texture's layout, at any
    /// size, and where it is clear the world shows, not the stock panel. A name the atlas lacks
    /// replaces nothing. Read the open screen from the host (`current_screen`, `screen_menu`).
    ///
    /// Asked for each blit, each frame: some textures are drawn in several parts. The sprites on
    /// a panel (`gui/sprites/...`: progress arrows, tabs, slots' icons) and a mod's own menu are
    /// not asked. Client-side; every listener sees what the ones before it wrote.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla GuiGraphicsExtractor.blit)"
    )]
    fn screen_texture(texture: &str, replacement: &mut Option<String>);
}
