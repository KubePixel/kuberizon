//! Vanilla's context number providers (`ContextIntProviders`,
//! `ContextFloatProviders`), evaluated from data pack JSON. Both loot engines
//! and `/compute` read them here, each through its own [`NumberContext`].
use horizon_core::java_number::float_to_string;
use serde_json::{Map, Value};

/// `Registries.CONTEXT_INT_PROVIDER`: what a string names in an int provider.
pub const INT_PROVIDER: &str = "minecraft:context_int_provider";
/// `Registries.CONTEXT_FLOAT_PROVIDER`: the same for a float provider.
pub const FLOAT_PROVIDER: &str = "minecraft:context_float_provider";

/// An `ArithmeticException`'s message.
pub type Arithmetic = String;

/// What a number provider reads of its `LootContext`.
pub trait NumberContext {
    /// `RandomSource.nextFloat` of the context's random.
    fn next_float(&mut self) -> f32;
    /// `RandomSource.nextInt(bound)` of the context's random.
    fn next_int(&mut self, bound: i32) -> i32;
    /// The definition `id` names in `registry`.
    fn definition(&self, registry: &str, id: &str) -> Option<Value>;
    /// Whether a loot condition holds.
    fn holds(&mut self, condition: &Value) -> bool;
    /// `ScoreboardValue.getScoreInfo`: the provider's `target` in the
    /// objective its `score` names.
    fn score(&mut self, _target: &Value, _objective: &str) -> Option<i32> {
        None
    }
    /// `StoredNumberAccess.getNumericTag`: the one number at `path` of a
    /// command storage, as the int and the float it converts to.
    fn stored(&mut self, _storage: &str, _path: &str) -> Option<(i32, f32)> {
        None
    }
    /// The value of an environment attribute at the context's origin.
    fn environment_attribute(&mut self, _attribute: &str) -> Option<Value> {
        None
    }
    /// `LootContextParams.ENCHANTMENT_LEVEL`, 0 without one.
    fn enchantment_level(&self) -> i32 {
        0
    }
}

/// `ContextIntProvider.getInt`: 0 when the arithmetic fails.
pub fn int(ctx: &mut impl NumberContext, provider: &Value) -> i32 {
    int_unsafe(ctx, provider, 0).unwrap_or(0)
}

/// `ContextFloatProvider.getFloat`: 0 when the arithmetic fails or the result
/// is not finite.
pub fn float(ctx: &mut impl NumberContext, provider: &Value) -> f32 {
    float_unsafe(ctx, provider, 0)
        .ok()
        .filter(|v| v.is_finite())
        .unwrap_or(0.)
}

/// `Codec.INT` over a JSON number: `Number.intValue`, which cuts a decimal
/// toward zero and keeps the low 32 bits.
fn json_int(n: &serde_json::Number) -> i32 {
    match (n.as_i64(), n.as_u64()) {
        (Some(i), _) => i as i32,
        (_, Some(u)) => u as i32,
        _ => n.as_f64().unwrap_or(0.) as i128 as i32,
    }
}

/// The provider's type without `minecraft:`.
fn kind(o: &Map<String, Value>) -> &str {
    let kind = o.get("type").and_then(Value::as_str).unwrap_or("");
    kind.strip_prefix("minecraft:").unwrap_or(kind)
}

/// An aggregate's `inputs`: a list, or one provider alone.
// shortcut: a `#tag` of providers gives nothing, resolve it when a pack's
// provider names one.
fn inputs(o: &Map<String, Value>) -> &[Value] {
    match o.get("inputs") {
        Some(Value::Array(list)) => list,
        Some(one) => std::slice::from_ref(one),
        None => &[],
    }
}

fn overflow() -> Arithmetic {
    "integer overflow".to_owned()
}

fn long_to_int(v: i64) -> Result<i32, Arithmetic> {
    i32::try_from(v).map_err(|_| format!("Value {v} can't be safely converted to int"))
}

/// `ContextIntProvider.getIntUnsafe`.
pub fn int_unsafe<C: NumberContext>(ctx: &mut C, v: &Value, depth: u32) -> Result<i32, Arithmetic> {
    if depth > 64 {
        return Ok(0);
    }
    let d = depth + 1;
    let o = match v {
        Value::Number(n) => return Ok(json_int(n)),
        Value::Bool(b) => return Ok(i32::from(*b)),
        Value::String(id) => {
            return match ctx.definition(INT_PROVIDER, id) {
                Some(def) => int_unsafe(ctx, &def, d),
                None => Ok(0),
            };
        }
        Value::Object(o) => o,
        _ => return Ok(0),
    };
    let all = |ctx: &mut C| -> Result<Vec<i32>, Arithmetic> {
        inputs(o).iter().map(|x| int_unsafe(ctx, x, d)).collect()
    };
    let field = |ctx: &mut C, key: &str| match o.get(key) {
        Some(x) => int_unsafe(ctx, x, d),
        None => Ok(0),
    };
    Ok(match kind(o) {
        "constant" => field(ctx, "value")?,
        "add" => long_to_int(all(ctx)?.iter().map(|&x| i64::from(x)).sum())?,
        "mul" => long_to_int(
            all(ctx)?
                .iter()
                .fold(1i64, |a, &x| a.wrapping_mul(i64::from(x))),
        )?,
        "avg" => {
            let xs = all(ctx)?;
            if xs.is_empty() {
                return Err("/ by zero".into());
            }
            let sum: i64 = xs.iter().map(|&x| i64::from(x)).sum();
            long_to_int(sum / xs.len() as i64)?
        }
        "max" => all(ctx)?.into_iter().fold(i32::MIN, i32::max),
        "min" => all(ctx)?.into_iter().fold(i32::MAX, i32::min),
        "sub" => {
            let (a, b) = (field(ctx, "left")?, field(ctx, "right")?);
            a.checked_sub(b).ok_or_else(overflow)?
        }
        op @ ("div" | "mod" | "floor_div" | "floor_mod") => {
            let (a, b) = (field(ctx, "left")?, field(ctx, "right")?);
            if b == 0 {
                return Err("/ by zero".into());
            }
            let rem = a.wrapping_rem_euclid(b);
            let below = b < 0 && rem != 0;
            match op {
                "div" => a.wrapping_div(b),
                "mod" => a.wrapping_rem(b),
                "floor_mod" => rem + if below { b } else { 0 },
                _ => a.checked_div_euclid(b).ok_or_else(overflow)? - i32::from(below),
            }
        }
        "pow" => {
            let (base, exp) = (field(ctx, "base")?, field(ctx, "exponent")?);
            if base == 0 && exp == 0 {
                return Err("Result of 0 to the power of 0 is undefined".into());
            }
            if exp < 0 {
                return Err("Negative exponent".into());
            }
            base.checked_pow(exp as u32).ok_or_else(overflow)?
        }
        // Math.absExact's message.
        "abs" => field(ctx, "input")?
            .checked_abs()
            .ok_or("Overflow to represent absolute value of Integer.MIN_VALUE")?,
        "negate" => field(ctx, "input")?.checked_neg().ok_or_else(overflow)?,
        "from_float" => {
            let f = match o.get("input") {
                Some(x) => float_unsafe(ctx, x, d)?,
                None => 0.,
            };
            finite(f)?;
            long_to_int(f as i64)?
        }
        "uniform" => {
            let (lo, hi) = (field(ctx, "min")?, field(ctx, "max")?);
            if lo >= hi {
                lo
            } else {
                ctx.next_int(hi.wrapping_sub(lo).wrapping_add(1)) + lo
            }
        }
        "binomial" => {
            let n = field(ctx, "n")?;
            let p = match o.get("p") {
                Some(x) => finite(float_unsafe(ctx, x, d)?)?,
                None => 0.,
            };
            (0..n).filter(|_| ctx.next_float() < p).count() as i32
        }
        "conditional" | "number_dispatcher" | "weighted_list" => match select(ctx, o) {
            Some(x) => int_unsafe(ctx, x, d)?,
            None => 0,
        },
        "score" => {
            let objective = o.get("score").and_then(Value::as_str).unwrap_or("");
            match ctx.score(o.get("target").unwrap_or(&Value::Null), objective) {
                Some(score) => score,
                None => field(ctx, "fallback")?,
            }
        }
        "storage" => match stored(ctx, o) {
            Some((number, _)) => number,
            None => field(ctx, "fallback")?,
        },
        "environment_attribute" => match attribute(ctx, o) {
            Some(Value::Number(n)) => json_int(&n),
            Some(Value::Bool(b)) => i32::from(b),
            _ => 0,
        },
        _ => 0,
    })
}

/// `ContextFloatProvider.getFloatUnsafe`.
pub fn float_unsafe<C: NumberContext>(
    ctx: &mut C,
    v: &Value,
    depth: u32,
) -> Result<f32, Arithmetic> {
    if depth > 64 {
        return Ok(0.);
    }
    let d = depth + 1;
    let o = match v {
        Value::Number(n) => return Ok(n.as_f64().unwrap_or(0.) as f32),
        Value::String(id) => {
            return match ctx.definition(FLOAT_PROVIDER, id) {
                Some(def) => float_unsafe(ctx, &def, d),
                None => Ok(0.),
            };
        }
        Value::Object(o) => o,
        _ => return Ok(0.),
    };
    let all = |ctx: &mut C| -> Result<Vec<f32>, Arithmetic> {
        inputs(o).iter().map(|x| float_unsafe(ctx, x, d)).collect()
    };
    let field = |ctx: &mut C, key: &str| match o.get(key) {
        Some(x) => float_unsafe(ctx, x, d),
        None => Ok(0.),
    };
    Ok(match kind(o) {
        "constant" => field(ctx, "value")?,
        "add" => all(ctx)?.iter().fold(0f32, |a, &x| a + x),
        "mul" => all(ctx)?.iter().fold(1f32, |a, &x| a * x),
        "avg" => {
            let xs = all(ctx)?;
            xs.iter().fold(0f32, |a, &x| a + x) / xs.len() as f32
        }
        "length" => all(ctx)?.iter().fold(0f32, |a, &x| a + x * x).sqrt(),
        "max" => all(ctx)?.into_iter().fold(-f32::MAX, f32::max),
        "min" => all(ctx)?.into_iter().fold(f32::MAX, f32::min),
        "sub" => field(ctx, "left")? - field(ctx, "right")?,
        "div" => field(ctx, "left")? / field(ctx, "right")?,
        // The right side first, and the left only when it is not 0.
        "mod" => {
            let right = field(ctx, "right")?;
            if right == 0. {
                f32::NAN
            } else {
                field(ctx, "left")? % right
            }
        }
        "pow" => {
            let (base, exp) = (field(ctx, "base")?, field(ctx, "exponent")?);
            if base == 0. && exp == 0. {
                f32::NAN
            } else {
                f64::from(base).powf(f64::from(exp)) as f32
            }
        }
        "abs" => field(ctx, "input")?.abs(),
        "negate" => -field(ctx, "input")?,
        "floor" => field(ctx, "input")?.floor(),
        // Mth.ceil returns an int.
        "ceil" => field(ctx, "input")?.ceil() as i32 as f32,
        "round" => horizon_core::jmath::round_f32(field(ctx, "input")?) as f32,
        "truncate" => field(ctx, "input")?.trunc(),
        "sqrt" => field(ctx, "input")?.sqrt(),
        "sin" => horizon_core::geometry::trig::sin(f64::from(field(ctx, "input")?)),
        "cos" => horizon_core::geometry::trig::cos(f64::from(field(ctx, "input")?)),
        "from_int" => match o.get("input") {
            Some(x) => int_unsafe(ctx, x, d)? as f32,
            None => 0.,
        },
        "uniform" => {
            let (lo, hi) = (field(ctx, "min")?, field(ctx, "max")?);
            if lo >= hi {
                lo
            } else {
                ctx.next_float() * (hi - lo) + lo
            }
        }
        "conditional" | "number_dispatcher" | "weighted_list" => match select(ctx, o) {
            Some(x) => float_unsafe(ctx, x, d)?,
            None => 0.,
        },
        "storage" => match stored(ctx, o) {
            Some((_, number)) => number,
            None => field(ctx, "fallback")?,
        },
        "environment_attribute" => match attribute(ctx, o) {
            Some(Value::Number(n)) => n.as_f64().unwrap_or(0.) as f32,
            Some(Value::Bool(b)) => f32::from(u8::from(b)),
            _ => 0.,
        },
        "enchantment_level" => super::level_value(
            o.get("amount").unwrap_or(&Value::Null),
            ctx.enchantment_level(),
        ),
        _ => 0.,
    })
}

/// `getFloatOrThrow`: the float when it is finite.
fn finite(f: f32) -> Result<f32, Arithmetic> {
    if f.is_finite() {
        return Ok(f);
    }
    Err(format!(
        "Value {} can't be safely converted to int",
        float_to_string(f)
    ))
}

fn stored(ctx: &mut impl NumberContext, o: &Map<String, Value>) -> Option<(i32, f32)> {
    ctx.stored(o.get("storage")?.as_str()?, o.get("path")?.as_str()?)
}

fn attribute(ctx: &mut impl NumberContext, o: &Map<String, Value>) -> Option<Value> {
    ctx.environment_attribute(o.get("attribute")?.as_str()?)
}

/// The branch a conditional, dispatcher or weighted list provider picks; none
/// is the default of 0.
fn select<'v>(ctx: &mut impl NumberContext, o: &'v Map<String, Value>) -> Option<&'v Value> {
    let list = |key: &str| o.get(key).and_then(Value::as_array).into_iter().flatten();
    let null = &Value::Null;
    match kind(o) {
        "conditional" => {
            let holds = ctx.holds(o.get("condition").unwrap_or(null));
            o.get(if holds { "on_true" } else { "on_false" })
        }
        "number_dispatcher" => list("cases")
            .find(|case| ctx.holds(&case["condition"]))
            .map(|case| &case["value"])
            .or_else(|| o.get("default")),
        // WeightedList.getRandomOrThrow.
        _ => {
            let weight = |e: &Value| e["weight"].as_i64().unwrap_or(1) as i32;
            let total: i32 = list("distribution").map(weight).sum();
            if total <= 0 {
                return None;
            }
            let mut pick = ctx.next_int(total);
            list("distribution")
                .find(|e| {
                    pick -= weight(e);
                    pick < 0
                })
                .map(|e| &e["data"])
        }
    }
}

/// `IntRangePredicate.test`: an exact provider, or `min` then `max`.
pub fn int_range(ctx: &mut impl NumberContext, range: &Value, input: i32) -> bool {
    match range.as_object().filter(|o| !o.contains_key("type")) {
        None => int(ctx, range) == input,
        Some(o) => {
            o.get("min").is_none_or(|min| input >= int(ctx, min))
                && o.get("max").is_none_or(|max| input <= int(ctx, max))
        }
    }
}

/// `FloatRangePredicate.test`.
pub fn float_range(ctx: &mut impl NumberContext, range: &Value, input: f32) -> bool {
    match range.as_object().filter(|o| !o.contains_key("type")) {
        None => float(ctx, range) == input,
        Some(o) => {
            o.get("min").is_none_or(|min| input >= float(ctx, min))
                && o.get("max").is_none_or(|max| input <= float(ctx, max))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_core::random::{LegacyRandom, RandomSource};
    use serde_json::json;

    struct Fixture(LegacyRandom);
    impl NumberContext for Fixture {
        fn next_float(&mut self) -> f32 {
            self.0.next_float()
        }
        fn next_int(&mut self, bound: i32) -> i32 {
            self.0.next_int_bound(bound).unwrap()
        }
        fn definition(&self, registry: &str, id: &str) -> Option<Value> {
            match (registry, id) {
                (INT_PROVIDER, "test:seven") => Some(json!(7)),
                (FLOAT_PROVIDER, "test:half") => Some(json!(0.5)),
                _ => None,
            }
        }
        fn holds(&mut self, condition: &Value) -> bool {
            condition == &json!("yes")
        }
        fn score(&mut self, target: &Value, objective: &str) -> Option<i32> {
            (target == &json!("this") && objective == "kills").then_some(12)
        }
        fn stored(&mut self, storage: &str, path: &str) -> Option<(i32, f32)> {
            (storage == "test:s" && path == "a.b").then_some((2, 2.75))
        }
    }

    fn fixture() -> Fixture {
        Fixture(LegacyRandom::new(42))
    }

    /// Every int provider type, by the arithmetic of its Java class.
    #[test]
    fn int_providers_follow_java() {
        let of = |provider: Value| int(&mut fixture(), &provider);
        let two = |kind: &str, left: i32, right: i32| {
            of(json!({"type": format!("minecraft:{kind}"), "left": left, "right": right}))
        };
        let many =
            |kind: &str, xs: Value| of(json!({"type": format!("minecraft:{kind}"), "inputs": xs}));
        assert_eq!(of(json!(2.9)), 2);
        assert_eq!(of(json!("test:seven")), 7);
        assert_eq!(many("add", json!([1, 2, "test:seven"])), 10);
        assert_eq!(many("mul", json!([3, 4])), 12);
        assert_eq!(many("avg", json!([1, 2])), 1);
        assert_eq!(many("avg", json!([])), 0);
        assert_eq!(many("max", json!([3, 9])), 9);
        assert_eq!(many("min", json!([3, 9])), 3);
        assert_eq!(two("sub", 3, 9), -6);
        assert_eq!(
            [two("div", -7, 2), two("mod", -7, 2)],
            [-3, -1],
            "cut toward zero"
        );
        assert_eq!([two("floor_div", -7, 2), two("floor_mod", -7, 2)], [-4, 1]);
        assert_eq!([two("floor_div", 7, -2), two("floor_mod", 7, -2)], [-4, -1]);
        assert_eq!(two("floor_mod", i32::MIN, -1), 0);
        assert_eq!(two("floor_div", i32::MIN, -1), 0, "an overflow gives 0");
        assert_eq!(two("div", 1, 0), 0, "a division by zero gives 0");
        assert_eq!(
            of(json!({"type": "minecraft:pow", "base": 3, "exponent": 4})),
            81
        );
        assert_eq!(of(json!({"type": "minecraft:abs", "input": -4})), 4);
        assert_eq!(of(json!({"type": "minecraft:negate", "input": 4})), -4);
        assert_eq!(
            of(json!({"type": "minecraft:from_float", "input": -2.9})),
            -2
        );
        let score = |target: &str| {
            of(
                json!({"type": "minecraft:score", "target": target, "score": "kills",
                "fallback": 5}),
            )
        };
        assert_eq!([score("this"), score("attacker")], [12, 5]);
        let storage = |path: &str| {
            of(
                json!({"type": "minecraft:storage", "storage": "test:s", "path": path,
                "fallback": 5}),
            )
        };
        assert_eq!([storage("a.b"), storage("c")], [2, 5]);
        let choice = |condition: &str| {
            of(json!({"type": "minecraft:conditional", "condition": condition, "on_true": 3}))
        };
        assert_eq!([choice("yes"), choice("no")], [3, 0]);
        let cases = json!([{"condition": "no", "value": 1}, {"condition": "yes", "value": 2}]);
        assert_eq!(
            of(json!({"type": "minecraft:number_dispatcher", "cases": cases})),
            2
        );
    }

    /// Every float provider type whose result is not the int one's.
    #[test]
    fn float_providers_follow_java() {
        let of = |provider: Value| float(&mut fixture(), &provider);
        let one = |kind: &str, x: f64| of(json!({"type": format!("minecraft:{kind}"), "input": x}));
        assert_eq!(of(json!("test:half")), 0.5);
        assert_eq!(one("floor", -1.5), -2.);
        assert_eq!(one("ceil", -1.5), -1.);
        assert_eq!(one("round", -1.5), -1.);
        assert_eq!(one("truncate", -1.5), -1.);
        assert_eq!(one("sqrt", 9.), 3.);
        assert_eq!(one("sqrt", -9.), 0., "not a number gives 0");
        assert_eq!([one("sin", 0.), one("cos", 0.)], [0., 1.]);
        assert_eq!(one("from_int", 3.7), 3.);
        assert_eq!(
            of(json!({"type": "minecraft:length", "inputs": [3, 4]})),
            5.
        );
        assert_eq!(
            of(json!({"type": "minecraft:mod", "left": -5.5, "right": 2})),
            -1.5
        );
        assert_eq!(
            of(json!({"type": "minecraft:div", "left": 1, "right": 0})),
            0.
        );
        assert_eq!(
            of(json!({"type": "minecraft:storage", "storage": "test:s", "path": "a.b"})),
            2.75
        );
        // Without an ENCHANTMENT_LEVEL the level is 0.
        let amount = json!({"type": "minecraft:linear", "base": 2, "per_level_above_first": 1});
        assert_eq!(
            of(json!({"type": "minecraft:enchantment_level", "amount": amount})),
            1.
        );
    }

    /// The draws: none for an empty range, one for a weighted list, `n` for a
    /// binomial, with the providers evaluated before them.
    #[test]
    fn providers_draw_as_java_does() {
        let mut random = LegacyRandom::new(42);
        let expected = (
            random.next_int_bound(6).unwrap() + 5,
            random.next_float() * 2. + 1.,
            random.next_int_bound(4).unwrap(),
            (0..3).filter(|_| random.next_float() < 0.5).count() as i32,
        );
        let ctx = &mut fixture();
        assert_eq!(
            int(
                ctx,
                &json!({"type": "minecraft:uniform", "min": 4, "max": 4})
            ),
            4
        );
        assert_eq!(
            int(
                ctx,
                &json!({"type": "minecraft:uniform", "min": 5, "max": 10})
            ),
            expected.0
        );
        assert_eq!(
            float(
                ctx,
                &json!({"type": "minecraft:uniform", "min": 1, "max": 3})
            ),
            expected.1
        );
        let list = json!([{"data": 0, "weight": 1}, {"data": 1, "weight": 3}]);
        assert_eq!(
            int(
                ctx,
                &json!({"type": "minecraft:weighted_list", "distribution": list})
            ),
            i32::from(expected.2 >= 1)
        );
        assert_eq!(
            int(
                ctx,
                &json!({"type": "minecraft:binomial", "n": 3, "p": 0.5})
            ),
            expected.3
        );
        assert_eq!(ctx.0.next_long(), random.next_long());
    }

    #[test]
    fn ranges_take_a_number_or_two_ends() {
        let ctx = &mut fixture();
        assert!(int_range(ctx, &json!(7), 7) && !int_range(ctx, &json!(7), 8));
        assert!(int_range(
            ctx,
            &json!({"type": "minecraft:constant", "value": 7}),
            7
        ));
        assert!(int_range(ctx, &json!({"min": 3, "max": "test:seven"}), 7));
        assert!(!int_range(ctx, &json!({"min": 3, "max": 7}), 8));
        assert!(float_range(ctx, &json!({"max": 0.5}), 0.5));
        assert!(!float_range(ctx, &json!({"min": 0.5}), 0.25));
    }
}
