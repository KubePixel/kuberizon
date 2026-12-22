//! What an experience orb's saved form can hold.
//!
//! `entity_nbt` writes `Count` as an NBT int, so an orb whose `count` is outside this
//! range would reload as a different total. The mod API's `set_experience_orb` refuses
//! such a write at the owning boundary, and the merge refuses a count it cannot save
//! instead of saturating it. (`Value` is a short with the whole int beside it when a
//! mod's value passes the short, so every `value` reloads.)

/// The most orbs one orb can count: `Count` is saved as an `i32`.
pub const MAX_COUNT: u32 = i32::MAX as u32;
