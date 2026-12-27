//! The one form a component's value has after its `DataComponents` codec: a number has the
//! codec's type (a table's JSON `6161`, a command's `6161` and a template's `6161.0f` are the
//! same float), an identifier its namespace, and an optional field that holds its default is
//! left out.
use super::{collapsed_text, component_bool, custom_model_data};
use crate::properties::{component_float, component_int};
use horizon_core::nbt::{JavaString, Tag};

#[derive(Clone, Copy)]
enum Kind {
    /// `ExtraCodecs.UNSIGNED_BYTE`.
    Byte,
    Int,
    Float,
    Double,
    Bool,
    /// An `Identifier`, a `#tag`, or a list of them.
    Id,
    /// An `Id` whose default is this one.
    IdOr(&'static str),
    /// A name of an enum, and its default.
    Name(&'static str),
    /// A list or a map that is empty by default.
    Empty,
    /// `ComponentSerialization.CODEC`.
    Text,
}
use Kind::{Bool, Byte, Double, Empty, Float, Id, IdOr, Int, Name, Text};

/// Where a value is (`a.b`, `list[].c`, or nothing for the component itself), its kind and
/// the number its codec leaves out as the default.
type Field = (&'static str, Kind, Option<f32>);

const SWING: &[Field] = &[("type", Name("whack"), None), ("duration", Int, Some(6.0))];

/// The typed fields of component `id`. What has no row (arbitrary NBT, enums) stays as it is.
fn fields(id: &str) -> &'static [Field] {
    match id {
        "minecraft:max_stack_size"
        | "minecraft:max_damage"
        | "minecraft:damage"
        | "minecraft:repair_cost"
        | "minecraft:map_id"
        | "minecraft:ominous_bottle_amplifier" => &[("", Int, None)],
        "minecraft:minimum_attack_charge" | "minecraft:potion_duration_scale" => {
            &[("", Float, None)]
        }
        "minecraft:enchantment_glint_override" => &[("", Bool, None)],
        "minecraft:item_model"
        | "minecraft:tooltip_style"
        | "minecraft:note_block_sound"
        | "minecraft:damage_type"
        | "minecraft:instrument"
        | "minecraft:jukebox_playable"
        | "minecraft:provides_trim_material"
        | "minecraft:provides_banner_patterns"
        | "minecraft:break_sound"
        | "minecraft:recipes" => &[("", Id, None)],
        "minecraft:item_name" => &[("", Text, None)],
        "minecraft:lore" => &[("[]", Text, None)],
        "minecraft:use_effects" => &[
            ("can_sprint", Bool, Some(0.0)),
            ("interact_vibrations", Bool, Some(1.0)),
            ("speed_multiplier", Float, Some(0.2)),
        ],
        "minecraft:use_cooldown" => &[("seconds", Float, None), ("cooldown_group", Id, None)],
        "minecraft:food" => &[
            ("nutrition", Int, None),
            ("saturation", Float, None),
            ("can_always_eat", Bool, Some(0.0)),
        ],
        "minecraft:tool" => &[
            ("rules[].blocks", Id, None),
            ("rules[].speed", Float, None),
            ("rules[].correct_for_drops", Bool, None),
            ("default_mining_speed", Float, Some(1.0)),
            ("damage_per_block", Int, Some(1.0)),
            ("can_destroy_blocks_in_creative", Bool, Some(1.0)),
        ],
        "minecraft:weapon" => &[
            ("item_damage_per_attack", Int, Some(1.0)),
            ("disable_blocking_for_seconds", Float, Some(0.0)),
        ],
        "minecraft:attack_range" => &[
            ("min_reach", Float, Some(0.0)),
            ("max_reach", Float, Some(3.0)),
            ("min_creative_reach", Float, Some(0.0)),
            ("max_creative_reach", Float, Some(5.0)),
            ("hitbox_margin", Float, Some(0.3)),
            ("mob_factor", Float, Some(1.0)),
        ],
        "minecraft:enchantable" => &[("value", Int, None)],
        "minecraft:damage_resistant" => &[("types", Id, None)],
        "minecraft:repairable" => &[("items", Id, None)],
        "minecraft:equippable" => &[
            (
                "equip_sound",
                IdOr("minecraft:item.armor.equip_generic"),
                None,
            ),
            ("asset_id", Id, None),
            ("camera_overlay", Id, None),
            ("allowed_entities", Id, None),
            ("shearing_sound", IdOr("minecraft:item.shears.snip"), None),
            ("dispensable", Bool, Some(1.0)),
            ("swappable", Bool, Some(1.0)),
            ("damage_on_hurt", Bool, Some(1.0)),
            ("equip_on_interact", Bool, Some(0.0)),
            ("can_be_sheared", Bool, Some(0.0)),
        ],
        "minecraft:blocks_attacks" => &[
            ("block_delay_seconds", Float, Some(0.0)),
            ("disable_cooldown_scale", Float, Some(1.0)),
            (
                "damage_reductions[].horizontal_blocking_angle",
                Float,
                Some(90.0),
            ),
            ("damage_reductions[].type", Id, None),
            ("damage_reductions[].base", Float, None),
            ("damage_reductions[].factor", Float, None),
            ("item_damage.threshold", Float, None),
            ("item_damage.base", Float, None),
            ("item_damage.factor", Float, None),
            ("bypassed_by", Id, None),
            ("block_sound", Id, None),
            ("disabled_sound", Id, None),
        ],
        "minecraft:piercing_weapon" => &[
            ("deals_knockback", Bool, Some(1.0)),
            ("dismounts", Bool, Some(0.0)),
            ("sound", Id, None),
            ("hit_sound", Id, None),
        ],
        "minecraft:attack_animation" | "minecraft:interact_animation" => SWING,
        "minecraft:attribute_modifiers" => &[
            ("[].type", Id, None),
            ("[].id", Id, None),
            ("[].amount", Double, None),
        ],
        "minecraft:tooltip_display" => &[
            ("hide_tooltip", Bool, Some(0.0)),
            ("hidden_components", Id, None),
            ("hidden_components", Empty, None),
        ],
        "minecraft:mob_visibility" => &[
            ("targeting_entity_types", Id, None),
            ("visibility", Float, None),
        ],
        "minecraft:potion_contents" => &[
            ("custom_color", Int, None),
            ("custom_effects[].id", Id, None),
            ("custom_effects[].amplifier", Byte, Some(0.0)),
            ("custom_effects[].duration", Int, Some(0.0)),
            ("custom_effects[].ambient", Bool, Some(0.0)),
            ("custom_effects[].show_particles", Bool, Some(1.0)),
            ("custom_effects[].show_icon", Bool, None),
        ],
        "minecraft:consumable" => &[
            ("consume_seconds", Float, Some(1.6)),
            ("animation", Name("eat"), None),
            ("sound", IdOr("minecraft:entity.generic.eat"), None),
            ("has_consume_particles", Bool, Some(1.0)),
            ("on_consume_effects", Empty, None),
        ],
        "minecraft:death_protection" => &[("death_effects", Empty, None)],
        "minecraft:kinetic_weapon" => &[
            ("contact_cooldown_ticks", Int, Some(10.0)),
            ("delay_ticks", Int, Some(0.0)),
            ("dismount_conditions.max_duration_ticks", Int, None),
            ("dismount_conditions.min_speed", Float, Some(0.0)),
            ("dismount_conditions.min_relative_speed", Float, Some(0.0)),
            ("knockback_conditions.max_duration_ticks", Int, None),
            ("knockback_conditions.min_speed", Float, Some(0.0)),
            ("knockback_conditions.min_relative_speed", Float, Some(0.0)),
            ("damage_conditions.max_duration_ticks", Int, None),
            ("damage_conditions.min_speed", Float, Some(0.0)),
            ("damage_conditions.min_relative_speed", Float, Some(0.0)),
            ("forward_movement", Float, Some(0.0)),
            ("damage_multiplier", Float, Some(1.0)),
            ("sound", Id, None),
            ("hit_sound", Id, None),
        ],
        _ => &[],
    }
}

/// `ConsumeEffect.CODEC`, the entries of `on_consume_effects` and `death_effects`. The kinds
/// share no field name but `effects`: a list of effects, or the ids of those to remove.
// shortcut: a `hidden_effect` keeps the text's form, walk into it when a stack carries one.
const CONSUME_EFFECT: &[Field] = &[
    ("[].type", Id, None),
    ("[].effects", Id, None),
    ("[].effects[].id", Id, None),
    ("[].effects[].amplifier", Byte, Some(0.0)),
    ("[].effects[].duration", Int, Some(0.0)),
    ("[].effects[].ambient", Bool, Some(0.0)),
    ("[].effects[].show_particles", Bool, Some(1.0)),
    ("[].effects[].show_icon", Bool, None),
    ("[].probability", Float, Some(1.0)),
    ("[].diameter", Float, Some(16.0)),
    ("[].directional_particles", Bool, Some(1.0)),
    ("[].sound", Id, None),
];

/// Puts component `id`'s value in the form its codec writes. A value the codec refuses keeps
/// the parts that do not decode.
pub(crate) fn canonicalize(id: &str, value: &mut Tag) {
    if id == "minecraft:custom_model_data" {
        if let Some(Tag::Compound(mut lists)) = custom_model_data::decode(value) {
            lists.retain(|_, list| !matches!(list, Tag::List(list) if list.is_empty()));
            *value = Tag::Compound(lists);
        }
        return;
    }
    for (path, kind, default) in fields(id) {
        walk(value, path, *kind, *default);
    }
    let effects = match id {
        "minecraft:consumable" => "on_consume_effects",
        "minecraft:death_protection" => "death_effects",
        _ => return,
    };
    if let Tag::Compound(map) = value
        && let Some(effects) = map.get_mut(&JavaString::from(effects))
    {
        for (path, kind, default) in CONSUME_EFFECT {
            walk(effects, path, *kind, *default);
        }
    }
}

/// Converts what `path` names under `value`; true when that is `value` itself and it holds
/// the default.
fn walk(value: &mut Tag, path: &str, kind: Kind, default: Option<f32>) -> bool {
    if path.is_empty() {
        convert(value, kind);
        if let IdOr(default) | Name(default) = kind {
            return matches!(value, Tag::String(text) if *text == JavaString::from(default));
        }
        if matches!(kind, Empty) {
            return matches!(value, Tag::List(list) if list.is_empty());
        }
        return default.is_some_and(|default| match value {
            // `Objects.equals` of two `Float`s: a negative zero stays, for the codec to refuse.
            Tag::Float(bits) => *bits == default.to_bits(),
            // The defaults of the whole numbers are exact in a float.
            Tag::Byte(_) | Tag::Int(_) => component_int(value) == Some(default as i32),
            _ => false,
        });
    }
    if let Some(rest) = path.strip_prefix("[]") {
        if let Tag::List(items) = value {
            for item in items {
                walk(item, rest.trim_start_matches('.'), kind, default);
            }
        }
        return false;
    }
    let end = path.find(['.', '[']).unwrap_or(path.len());
    let rest = path[end..].trim_start_matches('.');
    if let Tag::Compound(map) = value {
        let key = JavaString::from(&path[..end]);
        if map
            .get_mut(&key)
            .is_some_and(|child| walk(child, rest, kind, default))
        {
            map.remove(&key);
        }
    }
    false
}

fn convert(value: &mut Tag, kind: Kind) {
    let converted = match kind {
        Byte => component_int(value).map(|v| Tag::Byte(v as i8)),
        Int => component_int(value).map(Tag::Int),
        Float => component_float(value).map(|v| Tag::Float(v.to_bits())),
        Double => horizon_world::datafix::dynamic::as_number(value)
            .map(|v| Tag::Double(v.double_value().to_bits())),
        Bool => component_bool(value).map(|v| Tag::Byte(i8::from(v))),
        Text => Some(collapsed_text(std::mem::replace(value, Tag::End))),
        Name(_) | Empty => None,
        Id | IdOr(_) => {
            match value {
                Tag::String(name) => *name = identifier(name),
                Tag::List(names) => {
                    for name in names {
                        if let Tag::String(name) = name {
                            *name = identifier(name);
                        }
                    }
                }
                _ => {}
            }
            None
        }
    };
    if let Some(converted) = converted {
        *value = converted;
    }
}

/// `Identifier.parse` with an optional `#`; a name that is none stays.
fn identifier(name: &JavaString) -> JavaString {
    let Ok(text) = name.to_string() else {
        return name.clone();
    };
    let (hash, id) = text
        .strip_prefix('#')
        .map_or(("", text.as_str()), |id| ("#", id));
    if id.is_empty() {
        return name.clone();
    }
    format!("{hash}{}", horizon_world::datafix::dynamic::namespaced(id))
        .as_str()
        .into()
}

#[cfg(test)]
mod tests {
    use crate::item_data::{command_components, decode_components};
    use crate::items::ItemStack;

    /// `ComponentSerialization.CODEC`: a list is its first part with siblings, a colour its
    /// number, whatever form a command wrote.
    #[test]
    fn a_text_is_the_component_it_decodes_to() {
        let stack = |lore: &str| {
            let components = command_components(&format!("[lore=[{lore}]]")).unwrap();
            let mut stack = ItemStack::new("minecraft:stone", 1);
            (stack.damage, stack.extra) = decode_components(Some(&components));
            stack
        };
        for (one, other, same) in [
            (
                r##"{text:"a",color:"#EAA7FF"}"##,
                r##"{text:"a",color:"#eaa7ff"}"##,
                true,
            ),
            (
                r##"{text:"a",color:"#EAA7FF"}"##,
                r##"{text:"a",color:"#eaa7fe"}"##,
                false,
            ),
            (r#"["a","b"]"#, r#"{text:"a",extra:["b"]}"#, true),
            (
                r#"["a",["b","c"]]"#,
                r#"{text:"a",extra:[{text:"b",extra:["c"]}]}"#,
                true,
            ),
            (
                r#"[{text:"a",extra:["b"]},"c"]"#,
                r#"{text:"a",extra:["b","c"]}"#,
                true,
            ),
            (r#"["a"]"#, r#"{text:"a"}"#, true),
            (r#"["a","b"]"#, r#""ab""#, false),
        ] {
            let (left, right) = (stack(one), stack(other));
            assert_eq!(
                left.same_item_same_components(&right),
                same,
                "{one} {other}"
            );
        }
    }

    /// `ItemStack.isSameItemSameComponents` compares what the codecs decoded: a field that
    /// holds its default, another number type and a short id are the same value.
    #[test]
    fn values_are_compared_not_their_text() {
        let stack = |components: &str| {
            let components = command_components(components).unwrap();
            let mut stack = ItemStack::new("minecraft:chorus_fruit", 1);
            (stack.damage, stack.extra) = decode_components(Some(&components));
            stack
        };
        for (short, long) in [
            (
                "[consumable={consume_seconds:5.0f}]",
                r#"[consumable={consume_seconds:5.0f,animation:"eat",sound:"entity.generic.eat",on_consume_effects:[]}]"#,
            ),
            (
                r#"[consumable={on_consume_effects:[{type:"minecraft:teleport_randomly",diameter:300.0f}]}]"#,
                r#"[consumable={consume_seconds:1.6d,on_consume_effects:[{type:"teleport_randomly",diameter:300s,directional_particles:true}]}]"#,
            ),
            (
                r#"[consumable={on_consume_effects:[{type:"minecraft:teleport_randomly"}]}]"#,
                r#"[consumable={on_consume_effects:[{type:"teleport_randomly",diameter:16}]}]"#,
            ),
            (
                r#"[death_protection={death_effects:[{type:"minecraft:apply_effects",effects:[{id:"minecraft:speed",duration:100}]}]}]"#,
                r#"[death_protection={death_effects:[{type:"apply_effects",probability:1,effects:[{id:"speed",duration:100s,amplifier:0b,ambient:false,show_particles:true}]}]}]"#,
            ),
            (
                "[attack_animation={duration:9}]",
                r#"[attack_animation={type:"whack",duration:9s}]"#,
            ),
            (
                r#"[equippable={slot:"head"}]"#,
                r#"[equippable={slot:"head",equip_sound:"item.armor.equip_generic",shearing_sound:"item.shears.snip"}]"#,
            ),
            (
                "[kinetic_weapon={damage_conditions:{max_duration_ticks:20}}]",
                "[kinetic_weapon={contact_cooldown_ticks:10,damage_multiplier:1,damage_conditions:{max_duration_ticks:20s,min_speed:0}}]",
            ),
        ] {
            let (short, long) = (stack(short), stack(long));
            assert!(
                short.same_item_same_components(&long),
                "{short:?} is not {long:?}"
            );
        }
        let eat = stack("[consumable={consume_seconds:5.0f}]");
        let drink = stack(r#"[consumable={consume_seconds:5.0f,animation:"drink"}]"#);
        assert!(!eat.same_item_same_components(&drink));
        let below = super::Tag::compound([("min_reach", super::Tag::Float((-0.0f32).to_bits()))]);
        let mut kept = below.clone();
        super::canonicalize("minecraft:attack_range", &mut kept);
        assert_eq!(kept, below);
    }
}
