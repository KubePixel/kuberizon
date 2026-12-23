use super::*;
use serde_json::json;

fn levels(stack: &LootStack) -> Vec<(&str, i32)> {
    let levels = stack.enchantments.iter();
    levels.map(|(id, level)| (id.as_str(), *level)).collect()
}

/// `SetEnchantmentsFunction`: a book becomes an enchanted book and each level
/// replaces the one the stack had, or adds to it.
#[test]
fn set_enchantments_replaces_or_adds_to_the_levels() {
    let book = || LootStack {
        enchantments: vec![
            ("minecraft:sharpness".into(), 1),
            ("minecraft:mending".into(), 1),
        ],
        ..LootStack::new("minecraft:book")
    };
    let map = json!({"minecraft:sharpness": 2, "minecraft:unbreaking": 3});
    let level = |v: &Value| v.as_i64().unwrap() as i32;
    for (add, sharpness) in [(false, 2), (true, 3)] {
        let mut stack = book();
        set_enchantments(&mut stack, map.as_object().unwrap(), add, level);
        assert_eq!(stack.item, "minecraft:enchanted_book");
        let expected = [
            ("minecraft:sharpness", sharpness),
            ("minecraft:mending", 1),
            ("minecraft:unbreaking", 3),
        ];
        assert_eq!(levels(&stack), expected);
    }
}
