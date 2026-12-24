use super::*;

impl Game<'_> {
    /// The creative search tab worked out its list again for `query`
    /// (`CreativeModeInventoryScreen.refreshSearchResults`): mods may change `items`, the stacks
    /// the grid shows. Client-side.
    pub(in crate::game) fn native_creative_search_refreshed(
        &self,
        query: &str,
        items: &mut Vec<ItemStack>,
        tab: &str,
    ) {
        self.fire_creative_search_refreshed(query, items, tab);
    }
}
