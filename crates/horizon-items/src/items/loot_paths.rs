//! The NBT path reads of loot data (`horizon_world::loot::world::NbtPaths`).
use horizon_client_core::nbt_path::{NbtPath, merge_compound};
use horizon_core::nbt::Tag;
use horizon_world::loot::world::NbtPaths;
use serde_json::Value;

/// What the game publishes with its loot world.
pub const LOOT_PATHS: NbtPaths = NbtPaths { number, copy };

/// `Number.intValue` and `floatValue` of the one number at `path`.
fn number(tag: &Tag, path: &str) -> Option<(i32, f32)> {
    let found = NbtPath::parse(path).ok()?.get(tag).ok()?;
    let [number] = found.as_slice() else {
        return None;
    };
    Some(match number {
        Tag::Byte(v) => (i32::from(*v), f32::from(*v)),
        Tag::Short(v) => (i32::from(*v), f32::from(*v)),
        Tag::Int(v) => (*v, *v as f32),
        Tag::Long(v) => (*v as i32, *v as f32),
        Tag::Float(v) => (f32::from_bits(*v) as i32, f32::from_bits(*v)),
        Tag::Double(v) => (f64::from_bits(*v) as i32, f64::from_bits(*v) as f32),
        _ => return None,
    })
}

fn copy(ops: &Value, source: &Tag, data: &mut Tag) -> bool {
    let mut wrote = false;
    for op in ops.as_array().into_iter().flatten() {
        let path = |key: &str| NbtPath::parse(op[key].as_str()?).ok();
        let (Some(from), Some(to)) = (path("source"), path("target")) else {
            continue;
        };
        let Ok(found) = from.get(source) else {
            continue;
        };
        let Some(last) = found.last() else {
            continue;
        };
        wrote = true;
        // A path that cannot be written leaves the data as it is.
        let _ = match op["op"].as_str() {
            Some("append") => to.get_or_create(data, &|| Tag::List(Vec::new()), &mut |target| {
                if let Tag::List(list) = target {
                    list.extend(found.iter().cloned());
                }
            }),
            Some("merge") => to.get_or_create(
                data,
                &|| Tag::compound(Vec::<(&str, Tag)>::new()),
                &mut |target| {
                    for source in &found {
                        if let (Tag::Compound(target), Tag::Compound(source)) =
                            (&mut *target, source)
                        {
                            merge_compound(target, source);
                        }
                    }
                },
            ),
            _ => to.set(data, last).map(drop),
        };
    }
    wrote
}
