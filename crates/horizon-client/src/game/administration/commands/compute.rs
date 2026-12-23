//! `/compute` (ComputeCommand): context number providers
//! (`context_int_provider`, `context_float_provider`) evaluated in a loot
//! context of the source, optionally with a block or a target entity.
use super::execute::Source;
use super::{Arg, Context, Game, R, Target, err};
use horizon_client::{command::CommandError, text::Text};
use horizon_core::java_number::float_to_string;
use horizon_core::random::RandomSource;
use horizon_world::loot::numbers::{self, Arithmetic, NumberContext};
use serde_json::Value;

/// The loot context parameters of `LootContextSources`.
#[derive(Clone, Copy, Default)]
pub(in crate::game) struct ComputeContext {
    /// `BLOCK_STATE` (`compute block <pos>`).
    pub block: Option<[i32; 3]>,
    /// `TARGET_ENTITY` (`compute entity <target>`).
    pub target: Option<Target>,
}

/// The game as the loot context of a [`ComputeContext`].
struct Compute<'a, 'g> {
    game: &'a mut Game<'g>,
    c: &'a ComputeContext,
}
impl NumberContext for Compute<'_, '_> {
    fn next_float(&mut self) -> f32 {
        self.game.world.random.next_float()
    }
    fn next_int(&mut self, bound: i32) -> i32 {
        self.game.world.random.next_int_bound(bound).unwrap_or(0)
    }
    fn definition(&self, registry: &str, id: &str) -> Option<Value> {
        self.game.provider_file(registry, id)
    }
    fn holds(&mut self, condition: &Value) -> bool {
        self.game.compute_condition(condition, self.c)
    }
    fn score(&mut self, target: &Value, objective: &str) -> Option<i32> {
        let holder = match target["name"].as_str().filter(|_| target.is_object()) {
            Some(name) => name.to_owned(),
            None => {
                let entity = match target.as_str().or_else(|| target["target"].as_str())? {
                    "this" => self.game.this_source().entity,
                    "target_entity" => self.c.target,
                    _ => None,
                };
                self.game.holder_name(entity?)?
            }
        };
        let score = self.game.score.board.score(&holder, objective)?;
        Some(score.value)
    }
    fn stored(&mut self, storage: &str, path: &str) -> Option<(i32, f32)> {
        let storage = self.game.score.storage.get(storage);
        (horizon_client::items::LOOT_PATHS.number)(&storage, path)
    }
    fn environment_attribute(&mut self, attribute: &str) -> Option<Value> {
        let origin = self.game.this_source().pos;
        self.game.loot_attribute(attribute, origin)
    }
}

impl Game<'_> {
    /// A provider argument: its registry id (None when inline) and value.
    pub(in crate::game) fn provider_arg(
        &self,
        ctx: &Context,
        registry: &str,
    ) -> R<(Option<String>, Value)> {
        let raw = match ctx.get("provider") {
            Some(Arg::Resource(s) | Arg::Str(s)) => s.clone(),
            _ => return Err(err("command.failed", &[])),
        };
        let first = raw.trim_start().chars().next().unwrap_or(' ');
        if first == '{' || first == '[' || first == '-' || first.is_ascii_digit() || first == '"' {
            let (tag, _) = horizon_core::nbt::parse_snbt(&raw)
                .map_err(|e| err("argument.nbt.invalid", &[&e]))?;
            let mut json = horizon_client::scoreboard::tag_to_json(&tag);
            horizon_world::default_namespace::complete_loot(&mut json);
            return Ok((None, json));
        }
        let id = if raw.contains(':') {
            raw
        } else {
            format!("minecraft:{raw}")
        };
        let value = self
            .provider_file(registry, &id)
            .ok_or_else(|| err("argument.resource_or_id.no_such_element", &[&id, &registry]))?;
        Ok((Some(id), value))
    }
    /// A registered provider's definition.
    fn provider_file(&self, registry: &str, id: &str) -> Option<Value> {
        let id = horizon_client::command::args::normalized(id);
        // The world's packs add number providers to the game's own.
        if let Some(loot) = self.server_loot.get()
            && let Some(provider) = loot.definition(registry, &id)
        {
            return Some(provider.clone());
        }
        match registry {
            "minecraft:predicate" => self.fns.store.predicates.get(id.as_ref()),
            _ => self.context_registry(registry)?.get(id.as_ref()),
        }
        .cloned()
    }
    /// The compute context the command's source literal selects.
    pub(in crate::game) fn compute_context(&mut self, ctx: &Context) -> R<ComputeContext> {
        let mut c = ComputeContext::default();
        if ctx.literals.iter().any(|l| l == "block") && ctx.get("computePos").is_some() {
            c.block = Some(self.block_pos_arg(ctx, "computePos")?);
        }
        if ctx.get("computeTarget").is_some() {
            let t = self.entities(ctx, "computeTarget", false)?;
            if t.len() > 1 {
                return Err(err("argument.entity.toomany", &[]));
            }
            c.target = t.first().copied();
        }
        Ok(c)
    }
    /// `ComputeCommand.computeAsInt` / `computeAsFloat`.
    pub(super) fn cmd_compute(&mut self, ctx: &Context) -> R<i32> {
        let integer = ctx.literals.iter().any(|l| l == "integer");
        let registry = if integer {
            "minecraft:context_int_provider"
        } else {
            "minecraft:context_float_provider"
        };
        let (id, provider) = self.provider_arg(ctx, registry)?;
        let c = self.compute_context(ctx)?;
        let invalid = |value: String| -> CommandError {
            match &id {
                Some(id) => CommandError::new(Text::translate(
                    "command.compute.result.named.invalid",
                    &[Text::literal(id.clone()), Text::literal(value)],
                )),
                None => CommandError::new(Text::translate(
                    "command.compute.result.unnamed.invalid",
                    &[Text::literal(value)],
                )),
            }
        };
        let exact = |result: i32| match &id {
            Some(id) => Text::translate(
                "command.compute.result.named.exact",
                &[Text::literal(id.clone()), Text::literal(result.to_string())],
            ),
            None => Text::translate(
                "command.compute.result.unnamed.exact",
                &[Text::literal(result.to_string())],
            ),
        };
        if integer {
            let result = self.provider_int(&provider, &c, 0).map_err(invalid)?;
            self.feedback(exact(result));
            return Ok(result);
        }
        let scale = match ctx.get("scale") {
            Some(Arg::Float(s)) => *s,
            _ => 1.0,
        };
        let original = self.provider_float(&provider, &c, 0).map_err(invalid)?;
        if !original.is_finite() {
            return Err(invalid(float_to_string(original)));
        }
        // Mth.floor(original * scale)
        let result = (original * scale).floor() as i32;
        if result as f32 == original {
            self.feedback(exact(result));
        } else {
            let original_text = Text::literal(float_to_string(original));
            let message = match &id {
                Some(id) => Text::translate(
                    "command.compute.result.named.rounded",
                    &[
                        Text::literal(id.clone()),
                        original_text,
                        Text::literal(result.to_string()),
                    ],
                ),
                None => Text::translate(
                    "command.compute.result.unnamed.rounded",
                    &[original_text, Text::literal(result.to_string())],
                ),
            };
            self.feedback(message);
        }
        Ok(result)
    }

    // ---- evaluation ---------------------------------------------------------------

    /// `ContextIntProvider.getIntUnsafe`.
    pub(in crate::game) fn provider_int(
        &mut self,
        v: &Value,
        c: &ComputeContext,
        depth: u32,
    ) -> Result<i32, Arithmetic> {
        numbers::int_unsafe(&mut Compute { game: self, c }, v, depth)
    }
    /// `ContextFloatProvider.getFloatUnsafe`.
    pub(in crate::game) fn provider_float(
        &mut self,
        v: &Value,
        c: &ComputeContext,
        depth: u32,
    ) -> Result<f32, Arithmetic> {
        numbers::float_unsafe(&mut Compute { game: self, c }, v, depth)
    }
    /// The command's source, whose entity is `this`.
    fn this_source(&self) -> Source {
        self.command_source.unwrap_or_else(|| self.player_source())
    }
    /// A loot condition in the compute context: references, the logical
    /// combinators and `match_block` on the context's block state.
    fn compute_condition(&mut self, cond: &Value, c: &ComputeContext) -> bool {
        match cond {
            Value::String(id) => match self.provider_file("minecraft:predicate", id) {
                Some(def) => self.compute_condition(&def, c),
                None => false,
            },
            Value::Array(list) => list.iter().all(|x| self.compute_condition(x, c)),
            Value::Object(o) => {
                let ty = o
                    .get("type")
                    .or_else(|| o.get("condition"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim_start_matches("minecraft:");
                match ty {
                    "inverted" => !o.get("term").is_some_and(|x| self.compute_condition(x, c)),
                    "all_of" => o
                        .get("terms")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .all(|x| self.compute_condition(x, c)),
                    "any_of" => o
                        .get("terms")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .any(|x| self.compute_condition(x, c)),
                    "match_block" | "block_state_property" => {
                        let Some(p) = c.block else {
                            return false;
                        };
                        let state = self.world.block(p[0], p[1], p[2]);
                        let Some(s) = self.pack.assets.registry.state(state) else {
                            return false;
                        };
                        let name = s.name.to_string();
                        let blocks_ok = match o.get("blocks").or_else(|| o.get("block")) {
                            Some(Value::String(b)) => match b.strip_prefix('#') {
                                Some(tag) => self
                                    .res
                                    .items()
                                    .block_tags
                                    .get(tag.trim_start_matches("minecraft:"))
                                    .is_some_and(|set| {
                                        set.contains(&*name)
                                            || set.contains(name.trim_start_matches("minecraft:"))
                                    }),
                                None => *b == name,
                            },
                            Some(Value::Array(list)) => {
                                list.iter().any(|b| b.as_str() == Some(&name))
                            }
                            _ => true,
                        };
                        let props_ok = o
                            .get("state")
                            .or_else(|| o.get("properties"))
                            .and_then(Value::as_object)
                            .into_iter()
                            .flatten()
                            .all(|(k, v)| s.properties.get(k).map(String::as_str) == v.as_str());
                        blocks_ok && props_ok
                    }
                    "random_chance" => {
                        let chance = o.get("chance").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                        self.world.random.next_float() < chance
                    }
                    _ => {
                        let source = self.this_source();
                        let view = source.entity.map(|t| self.entity_view_asked(t, cond));
                        self.conditions_hold(cond, view.as_ref(), source.pos)
                    }
                }
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "daily"]
    fn published_predicates_and_nested_provider_shorthand_evaluate() {
        use crate::game::*;
        use horizon_assets::resource_source::{ResourceRoot, ResourceSource};
        use serde_json::json;
        use std::{path::PathBuf, sync::Arc, time::Instant};

        let root = PathBuf::from(
            std::env::var_os("HORIZON_TEST_RESOURCES")
                .expect("set HORIZON_TEST_RESOURCES to prepared resources"),
        );
        let settings = Settings::default();
        let mut loaded = load_resources(
            ResourceRoot::directory(root.clone()),
            Vec::new(),
            None,
            &root,
            &settings,
            Instant::now(),
            false,
            execution_role::ExecutionRole::IntegratedServer,
            &Progress::new(),
            &mut |_, _| unreachable!(),
        )
        .unwrap();
        let fixture = std::env::current_dir()
            .unwrap()
            .join("compute-owner-providers");
        for (registry, value) in [
            ("context_int_provider", json!(17)),
            ("context_float_provider", json!(2.5)),
        ] {
            let dir = fixture.join("data/minecraft").join(registry).join("nested");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("value.json"), value.to_string()).unwrap();
        }
        Arc::get_mut(&mut loaded.resources)
            .unwrap()
            .rest
            .get_mut()
            .unwrap()
            .providers = horizon_client::providers::Providers::load(&fixture);
        std::fs::remove_dir_all(&fixture).unwrap();
        let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
        options.resources = root.clone();
        options.execution_role = execution_role::ExecutionRole::IntegratedServer;
        let mut game = Game::new(
            &loaded.resources,
            loaded.pack,
            loaded.gui.unwrap(),
            options,
            settings,
            Audio::silent(&ResourceSource::directory(root)),
            None,
        )
        .unwrap();
        game.fns.store.predicates.insert(
            "minecraft:nested/true".into(),
            json!({"condition": "minecraft:all_of", "terms": []}),
        );
        let context = ComputeContext::default();
        for id in ["nested/value", "minecraft:nested/value"] {
            assert_eq!(
                game.provider_int(
                    &json!({"type": "minecraft:add", "inputs": [id, 3]}),
                    &context,
                    0
                ),
                Ok(20),
            );
            assert_eq!(
                game.provider_float(
                    &json!({"type": "minecraft:add", "inputs": [id, 0.5]}),
                    &context,
                    0
                ),
                Ok(3.0),
            );
        }
        for predicate in ["nested/true", "minecraft:nested/true"] {
            assert_eq!(
                game.provider_int(
                    &json!({
                        "type": "minecraft:conditional", "condition": predicate,
                        "on_true": "nested/value", "on_false": -1
                    }),
                    &context,
                    0,
                ),
                Ok(17),
            );
            assert_eq!(
                game.provider_float(
                    &json!({
                        "type": "minecraft:number_dispatcher",
                        "cases": [{"condition": predicate, "value": "nested/value"}],
                        "default": -1
                    }),
                    &context,
                    0,
                ),
                Ok(2.5),
            );
        }
    }
}
