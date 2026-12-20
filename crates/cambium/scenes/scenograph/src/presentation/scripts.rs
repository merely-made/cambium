use script_engine_api::{Budget, ScriptValue, ValueEngine, ValueError};

use super::*;

pub const SCRIPT_STEP_BUDGET: u64 = 100_000;

pub(super) type Engine<'a> = Option<&'a mut dyn ValueEngine>;

impl RuleSet {
    pub fn resolve_with_scripts(
        &self,
        context: &Context,
        engine: &mut dyn ValueEngine,
    ) -> Result<Resolution, Vec<Issue>> {
        self.resolve_inner(context, Some(engine), None)
    }
}

pub(super) fn bind(
    engine: &mut Engine<'_>,
    context: &Context,
    previously_matched: bool,
) -> Result<(), String> {
    match engine.as_deref_mut() {
        Some(engine) => {
            bind_globals(engine, context, previously_matched).map_err(|error| error.to_string())
        },
        None => Ok(()),
    }
}

pub(super) fn run(source: &str, engine: &mut Engine<'_>) -> Result<(bool, String), String> {
    match engine {
        None => Err("script: no script engine".into()),
        Some(engine) => match engine.eval(source, Budget::Steps(SCRIPT_STEP_BUDGET)) {
            Ok(ScriptValue::Bool(matched)) => Ok((matched, format!("script: {matched}"))),
            Ok(ScriptValue::Unit) => Ok((false, "script: no value".into())),
            Ok(other) => Err(format!("script: returned {}, wanted a bool", other.kind())),
            Err(error) => Err(format!("script: {error}")),
        },
    }
}

fn bind_globals(
    engine: &mut dyn ValueEngine,
    context: &Context,
    previously_matched: bool,
) -> Result<(), ValueError> {
    let scalar = |value: &Scalar| match value {
        Scalar::Bool(value) => ScriptValue::Bool(*value),
        Scalar::Number(value) => ScriptValue::Float(*value),
        Scalar::Text(value) => ScriptValue::Str(value.clone()),
    };
    let text = |value: &str| ScriptValue::Str(value.to_string());
    let kind = serde_json::to_value(context.kind)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default();
    engine.set_global("id", text(&context.id))?;
    engine.set_global("kind", text(&kind))?;
    engine.set_global(
        "facts",
        ScriptValue::Map(
            context
                .facts
                .iter()
                .map(|(name, value)| (name.clone(), scalar(value)))
                .collect(),
        ),
    )?;
    engine.set_global(
        "states",
        ScriptValue::Map(
            context
                .states
                .iter()
                .filter_map(|state| serde_json::to_value(state).ok())
                .filter_map(|value| {
                    value
                        .as_str()
                        .map(|name| (name.to_owned(), ScriptValue::Bool(true)))
                })
                .collect(),
        ),
    )?;
    engine.set_global(
        "screen_size",
        context
            .screen_size
            .map_or(ScriptValue::Unit, ScriptValue::Float),
    )?;
    engine.set_global("previously_matched", ScriptValue::Bool(previously_matched))
}
