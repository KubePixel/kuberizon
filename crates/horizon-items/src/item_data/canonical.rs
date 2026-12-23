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
    /// `ComponentSerialization.CODEC`.
    Text,
}
use Kind::{Bool, Byte, Double, Float, Id, Int, Text};

/// Where a value is (`a.b`, `list[].c`, or nothing for the component itself), its kind and
/// the default its codec leaves out.
type Field = (&'static str, Kind, Option<f32>);

const SWING: &[Field] = &[("duration", Int, Some(6.0))];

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
            ("equip_sound", Id, None),
            ("asset_id", Id, None),
            ("camera_overlay", Id, None),
            ("allowed_entities", Id, None),
            ("shearing_sound", Id, None),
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
            ("sound", Id, None),
            ("has_consume_particles", Bool, Some(1.0)),
        ],
        _ => &[],
    }
}

/// Puts component `id`'s value in the form its codec writes. A value the codec refuses keeps
/// the parts that do not decode.
pub(super) fn canonicalize(id: &str, value: &mut Tag) {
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
}

/// Converts what `path` names under `value`; true when that is `value` itself and it holds
/// the default.
fn walk(value: &mut Tag, path: &str, kind: Kind, default: Option<f32>) -> bool {
    if path.is_empty() {
        convert(value, kind);
        return default.is_some_and(|default| match value {
            Tag::Float(bits) => f32::from_bits(*bits) == default,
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
        Id => {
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
