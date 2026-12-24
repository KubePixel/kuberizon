//! The `creative_search_refreshed` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The creative inventory's search tab worked out its list again for `query` (vanilla's
    /// `CreativeModeInventoryScreen.refreshSearchResults`, which Fabric mods patch with Mixin to
    /// react to or reorder the results): `items` comes in as the stacks the search found, in the
    /// grid's order (every search item for an empty query, tag matches after `#`, name and tooltip
    /// matches otherwise). Remove, reorder, replace or add stacks and the grid shows the new list
    /// until the query, the tab or the language changes; empty stacks disappear. Told once per new
    /// list, when the search tab next shows or is clicked after its query changed. `tab` is
    /// `minecraft:search`, or the id of a mod's tab with `"search": true`, whose list starts from
    /// that tab's own stacks and may hold empty stacks, which show as empty cells. Not told for the
    /// tabs without a search box. Client-side.
    #[hook(
        side = "client",
        contract = "collect",
        version = 2,
        out = "items",
        neoforge = "none (vanilla CreativeModeInventoryScreen.refreshSearchResults; NeoForge adds no event for it)"
    )]
    fn creative_search_refreshed();
}
