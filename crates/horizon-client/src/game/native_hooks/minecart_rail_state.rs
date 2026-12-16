use super::*;

impl Game<'_> {
    /// The minecart `cart` reads `state` at `pos` for its rail logic; a mod may write another.
    /// Server-side, read-only host.
    pub(in crate::game) fn native_minecart_rail_state(
        &self,
        cart: EntityRef,
        pos: [i32; 3],
        state: &mut BlockStateId,
    ) {
        self.fire_minecart_rail_state(cart, pos, state);
    }
}
