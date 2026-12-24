//! A world's packs change vanilla's own block tags, and the plants, stems and fluids that already
//! read them follow, until another world's members replace them.
use super::*;
use crate::level::{
    BlockId,
    tests::{World, fixture},
};
use std::collections::{BTreeSet, HashMap};

#[test]
fn a_worlds_tag_members_decide_what_the_behaviours_find_in_the_tag() {
    let Some(f) = fixture() else { return };
    let mut w = World::new(f);
    let b = w.b();
    // A block no other level test plants on: the fixture's behaviours are shared.
    let sponge = w.id("sponge", &[]);
    let dandelion = w.id("dandelion", &[]);
    let stem = w.id("melon_stem", &[("age", "0")]);
    let at = BlockPos::new(4, 8, 4);
    w.put(at.offset(0, -1, 0), sponge);
    // Read by name for the flower, by the block's own tag for the stem.
    let tags = [
        "minecraft:supports_vegetation",
        "minecraft:supports_melon_stem",
    ];
    let vanilla: HashMap<&str, BTreeSet<String>> = tags
        .iter()
        .map(|tag| {
            let set = b.tag(tag).unwrap();
            let blocks = (0..b.table.block_count()).map(|i| BlockId(i as _));
            let members = blocks.filter(|block| set.contains(*block));
            (
                *tag,
                members.map(|m| b.table.info(m).name.to_string()).collect(),
            )
        })
        .collect();
    let mut survive = |state| b.sim(&mut w.level, &mut w.ticks).can_survive(state, at);
    assert!(!survive(dandelion) && !survive(stem));

    let mut world = vanilla.clone();
    for members in world.values_mut() {
        members.insert("minecraft:sponge".into());
    }
    b.set_block_tags(|tag| world.get(tag));
    let with_pack = (survive(dandelion), survive(stem));
    b.set_block_tags(|tag| vanilla.get(tag));
    assert_eq!(with_pack, (true, true));
    assert!(!survive(dandelion) && !survive(stem), "the pack is gone");
}
