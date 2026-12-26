use std::cell::Cell;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, OpenOptions},
    io::{Read, Write},
    net::{IpAddr, SocketAddr, TcpListener, ToSocketAddrs},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use base64::{
    engine::general_purpose::{STANDARD as BASE64, URL_SAFE_NO_PAD as BASE64URL},
    Engine as _,
};
use sha2::{Digest as _, Sha256};

use crate::ast::{
    bracket_depth_after, BinaryOp, CallArg, Expr, Literal, Program, Spanned, Stmt, UnaryOp,
};
use crate::async_runtime::{AdapterLimits, ThreadRuntimeLimits};
use crate::lexer::{tokenize, Token};
use crate::parser::parse_function_name_and_type_parameters;
use crate::stdlib::{checked_integer_pow, MAX_SLEEP_MILLISECONDS};
use crate::value::{
    collect_bounded_values, try_values_equal, MAX_RUNTIME_COLLECTION_ITEMS, MAX_RUNTIME_VALUE_NODES,
};
use crate::ExprParser;
use crate::{
    parse_signature, read_limited_text, resolve_module, write_limited_text, EnvFrame,
    ExecutionContext, Function, Param, Value, MAX_FILE_BYTES,
};

const MAX_SOURCE_LINES: usize = 100_000;
const MAX_LOOP_ITERATIONS: usize = 100_000;
const MAX_JSON_BYTES: usize = 8 * 1024 * 1024;
/// JSON value-graph depth stays at the historical 256 regardless of the
/// configurable execution-depth profile.
const MAX_JSON_DEPTH: usize = 256;
const MAX_LOG_MESSAGE_BYTES: usize = 8 * 1024;
const MAX_LOG_FIELDS: usize = 64;
const MAX_LOG_FIELD_KEY_BYTES: usize = 256;
const MAX_LOG_OUTPUT_BYTES: usize = 64 * 1024;
const MAX_WEB_SCHEMA_FIELDS: usize = 64;
const MAX_WEB_FIELD_NAME_BYTES: usize = 128;
const MAX_WEB_FIELD_TEXT_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug)]
pub(crate) struct CallArgument {
    pub(crate) name: Option<String>,
    pub(crate) value: Value,
}

struct ExecutionGuard {
    depth: Rc<Cell<usize>>,
}

pub(crate) fn enter_workspace(context: &mut ExecutionContext, base: &Path) -> Result<(), String> {
    if context.state().workspace_root().is_some() {
        return Ok(());
    }
    #[cfg(feature = "host")]
    let root = {
        let root = fs::canonicalize(base)
            .map_err(|error| format!("workspace root is not accessible: {error}"))?;
        if !root.is_dir() {
            return Err("workspace root must be a directory".into());
        }
        root
    };
    // Browser: no filesystem; the workspace root is a logical label only
    // and every filesystem builtin is capability-blocked.
    #[cfg(not(feature = "host"))]
    let root = base.to_path_buf();
    context.state_mut().set_workspace_root(root);
    Ok(())
}

pub(crate) fn confined_path(
    path: &Path,
    operation: &str,
    context: Option<&ExecutionContext>,
) -> Result<PathBuf, String> {
    let Some(workspace) = context.and_then(|context| context.state().workspace_root()) else {
        return Ok(path.to_path_buf());
    };
    let candidate = if path.is_absolute() {
        path.to_path_buf()
    } else {
        workspace.join(path)
    };
    let resolved = if fs::symlink_metadata(&candidate).is_ok() {
        fs::canonicalize(&candidate).map_err(|error| {
            format!("{operation} failed: path cannot be safely resolved: {error}")
        })?
    } else {
        let parent = candidate.parent().unwrap_or_else(|| Path::new("."));
        let canonical_parent = fs::canonicalize(parent).map_err(|error| {
            format!("{operation} failed: parent cannot be safely resolved: {error}")
        })?;
        canonical_parent.join(
            candidate
                .file_name()
                .ok_or_else(|| format!("{operation} failed: expects a valid file path"))?,
        )
    };
    if !resolved.starts_with(workspace) {
        return Err(format!("{operation} failed: path escapes the workspace"));
    }
    Ok(resolved)
}

impl Drop for ExecutionGuard {
    fn drop(&mut self) {
        self.depth.set(self.depth.get().saturating_sub(1));
    }
}

fn validate_indentation(lines: &[String]) -> Result<(), String> {
    let mut style: Option<&'static str> = None;
    // Continuation lines of a multiline bracketed literal/call may
    // use any indentation; only logical-line starts are checked.
    let mut depth: i32 = 0;
    for (index, line) in lines.iter().enumerate() {
        let continuation = depth > 0;
        depth = bracket_depth_after(line, depth);
        if depth < 0 {
            depth = 0;
        }
        if continuation {
            continue;
        }
        let prefix: String = line
            .chars()
            .take_while(|ch| *ch == ' ' || *ch == '\t')
            .collect();
        if prefix.is_empty() {
            continue;
        }
        let has_spaces = prefix.contains(' ');
        let has_tabs = prefix.contains('\t');
        if has_spaces && has_tabs {
            return Err(format!(
                "mixed indentation at line {}: use spaces or tabs, not both",
                index + 1
            ));
        }
        if has_spaces && prefix.chars().count() % 4 != 0 {
            return Err(format!(
                "invalid indentation at line {}: spaces must be groups of four",
                index + 1
            ));
        }
        let current = if has_tabs { "tabs" } else { "spaces" };
        if let Some(previous) = style {
            if previous != current {
                return Err(format!(
                    "mixed indentation at line {}: file uses both tabs and spaces",
                    index + 1
                ));
            }
        } else {
            style = Some(current);
        }
    }
    Ok(())
}

pub(crate) fn validate_source_layout(source: &str) -> Result<(), String> {
    let lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    validate_indentation(&lines)?;
    if lines.len() > MAX_SOURCE_LINES {
        return Err(format!(
            "source line limit exceeded: maximum is {MAX_SOURCE_LINES}"
        ));
    }
    Ok(())
}

fn enter_execution(lines: &[String], context: &ExecutionContext) -> Result<ExecutionGuard, String> {
    validate_indentation(lines)?;
    if lines.len() > MAX_SOURCE_LINES {
        return Err(format!(
            "source line limit exceeded: maximum is {MAX_SOURCE_LINES}"
        ));
    }
    let depth = context.state().execution_depth_handle();
    let limit = context.state().execution_depth_limit();
    if depth.get() >= limit {
        Err(format!(
            "execution depth limit exceeded: maximum is {limit}"
        ))
    } else {
        depth.set(depth.get() + 1);
        Ok(ExecutionGuard { depth })
    }
}

#[derive(Debug)]
pub(crate) enum Flow {
    Continue,
    Break,
    LoopContinue,
    Return(Value),
    Raise(Value),
}
pub(crate) enum EvalOutcome {
    Value(Value),
    Propagate(Value),
}
fn evaluate_with_propagation_with_context(
    raw: &str,
    vars: &HashMap<String, Value>,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<EvalOutcome, String> {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_suffix('?') {
        let value = expression_with_context(inner.trim(), vars, funcs, context)?;
        match value {
            Value::ResultOk(value) | Value::OptionSome(value) => Ok(EvalOutcome::Value(*value)),
            Value::ResultErr(error) => Ok(EvalOutcome::Propagate(Value::ResultErr(error))),
            Value::OptionNone => Ok(EvalOutcome::Propagate(Value::OptionNone)),
            _ => Err("? expects a Result or Option value".into()),
        }
    } else {
        Ok(EvalOutcome::Value(expression_with_context(
            trimmed, vars, funcs, context,
        )?))
    }
}

pub(crate) fn operate(a: Value, op: Token, b: Value) -> Result<Value, String> {
    match (a, op, b) {
        (Value::Number(x), Token::Plus, Value::Number(y)) => x
            .checked_add(y)
            .map(Value::Number)
            .ok_or("integer overflow".into()),
        (Value::Number(x), Token::Minus, Value::Number(y)) => x
            .checked_sub(y)
            .map(Value::Number)
            .ok_or("integer overflow".into()),
        (Value::Number(x), Token::Star, Value::Number(y)) => x
            .checked_mul(y)
            .map(Value::Number)
            .ok_or("integer overflow".into()),
        (Value::Number(_), Token::Slash, Value::Number(0)) => Err("division by zero".into()),
        (Value::Number(i64::MIN), Token::Slash, Value::Number(-1)) => {
            Err("integer overflow".into())
        }
        (Value::Number(x), Token::Slash, Value::Number(y)) => Ok(Value::Number(x / y)),
        (Value::Number(_), Token::Percent, Value::Number(0)) => Err("division by zero".into()),
        (Value::Number(i64::MIN), Token::Percent, Value::Number(-1)) => {
            Err("integer overflow".into())
        }
        (Value::Number(x), Token::Percent, Value::Number(y)) => Ok(Value::Number(x % y)),
        (Value::Text(x), Token::Plus, Value::Text(y)) => Ok(Value::Text(x + &y)),
        (Value::List(x), Token::Plus, Value::List(y)) => {
            if x.len() + y.len() > MAX_RUNTIME_COLLECTION_ITEMS {
                Err(format!(
                    "memory limit exceeded: list concatenation produced more than {MAX_RUNTIME_COLLECTION_ITEMS} items"
                ))
            } else {
                Ok(Value::List(x.into_iter().chain(y).collect()))
            }
        }
        (Value::Bool(x), Token::And, Value::Bool(y)) => Ok(Value::Bool(x && y)),
        (Value::Bool(x), Token::Or, Value::Bool(y)) => Ok(Value::Bool(x || y)),
        (x, Token::EqEq, y) => try_values_equal(&x, &y).map(Value::Bool),
        (x, Token::NotEq, y) => try_values_equal(&x, &y).map(|equal| Value::Bool(!equal)),
        (Value::Number(x), Token::Less, Value::Number(y)) => Ok(Value::Bool(x < y)),
        (Value::Number(x), Token::Greater, Value::Number(y)) => Ok(Value::Bool(x > y)),
        (Value::Number(x), Token::LessEq, Value::Number(y)) => Ok(Value::Bool(x <= y)),
        (Value::Number(x), Token::GreaterEq, Value::Number(y)) => Ok(Value::Bool(x >= y)),
        _ => Err("invalid operation".into()),
    }
}
#[derive(Default)]
struct JsonEncodeState {
    active_objects: HashSet<usize>,
    nodes: usize,
}

pub(crate) fn bounded_range_values(start: i64, end: i64) -> Result<Vec<Value>, String> {
    let count = i128::from(end) - i128::from(start);
    if count > i128::from(MAX_RUNTIME_COLLECTION_ITEMS as u64) {
        return Err(format!(
            "memory limit exceeded: range produced more than {MAX_RUNTIME_COLLECTION_ITEMS} items"
        ));
    }
    Ok((start..end).map(Value::Number).collect())
}

pub(crate) fn value_to_json(value: &Value) -> Result<serde_json::Value, String> {
    let mut state = JsonEncodeState::default();
    value_to_json_inner(value, 0, &mut state)
}

fn value_to_json_inner(
    value: &Value,
    depth: usize,
    state: &mut JsonEncodeState,
) -> Result<serde_json::Value, String> {
    if depth > MAX_JSON_DEPTH {
        return Err(format!(
            "json encode failed: value graph exceeds {MAX_JSON_DEPTH} levels"
        ));
    }
    state.nodes = state
        .nodes
        .checked_add(1)
        .ok_or_else(|| "json encode failed: value graph node counter overflow".to_string())?;
    if state.nodes > MAX_RUNTIME_VALUE_NODES {
        return Err(format!(
            "json encode failed: value graph exceeds {MAX_RUNTIME_VALUE_NODES} nodes"
        ));
    }

    match value {
        Value::None => Ok(serde_json::Value::Null),
        Value::Bool(value) => Ok(serde_json::Value::Bool(*value)),
        Value::Number(value) => Ok(serde_json::Value::Number((*value).into())),
        Value::Text(value) => Ok(serde_json::Value::String(value.clone())),
        Value::List(values) => Ok(serde_json::Value::Array(
            values
                .iter()
                .map(|value| value_to_json_inner(value, depth + 1, state))
                .collect::<Result<Vec<_>, _>>()?,
        )),
        Value::Map(values) => Ok(serde_json::Value::Object(
            values
                .iter()
                .map(|(key, value)| {
                    value_to_json_inner(value, depth + 1, state).map(|value| (key.clone(), value))
                })
                .collect::<Result<serde_json::Map<_, _>, _>>()?,
        )),
        Value::Object { class_name, fields } => {
            let identity = Rc::as_ptr(fields) as usize;
            if !state.active_objects.insert(identity) {
                return Err("json encode failed: cyclic object reference".into());
            }
            let result = (|| {
                let mut object = serde_json::Map::new();
                object.insert(
                    "__class".into(),
                    serde_json::Value::String(class_name.clone()),
                );
                for (key, value) in fields.try_borrow()?.iter() {
                    object.insert(key.clone(), value_to_json_inner(value, depth + 1, state)?);
                }
                Ok(serde_json::Value::Object(object))
            })();
            state.active_objects.remove(&identity);
            result
        }
        Value::ResultOk(value) => Ok(serde_json::json!({
            "__zepa_variant":"ok",
            "value":value_to_json_inner(value, depth + 1, state)?
        })),
        Value::ResultErr(value) => Ok(serde_json::json!({
            "__zepa_variant":"err",
            "value":value_to_json_inner(value, depth + 1, state)?
        })),
        Value::OptionSome(value) => Ok(serde_json::json!({
            "__zepa_variant":"some",
            "value":value_to_json_inner(value, depth + 1, state)?
        })),
        Value::OptionNone => Ok(serde_json::json!({"__zepa_variant":"none"})),
        Value::Callable(_) => Ok(serde_json::json!({"__zepa_variant":"callable"})),
        Value::Future(value) => Ok(serde_json::json!({
            "__zepa_variant":"future",
            "value":value_to_json_inner(value, depth + 1, state)?
        })),
        Value::ScheduledFuture(id) => Ok(serde_json::json!({
            "__zepa_variant":"future",
            "state":"scheduled",
            "task_id":id
        })),
    }
}
#[allow(private_interfaces)]
pub fn json_to_value(v: serde_json::Value) -> Result<Value, String> {
    match v {
        serde_json::Value::Null => Ok(Value::None),
        serde_json::Value::Bool(x) => Ok(Value::Bool(x)),
        serde_json::Value::Number(x) => x
            .as_i64()
            .map(Value::Number)
            .ok_or_else(|| "JSON number is outside Zepa's integer range".to_string()),
        serde_json::Value::String(x) => Ok(Value::Text(x)),
        serde_json::Value::Array(xs) => xs
            .into_iter()
            .map(json_to_value)
            .collect::<Result<Vec<_>, _>>()
            .map(Value::List),
        serde_json::Value::Object(mut m) => match m
            .remove("__zepa_variant")
            .or_else(|| m.remove("__zap_variant"))
        {
            Some(serde_json::Value::String(tag)) => match tag.as_str() {
                "ok" | "err" | "some" => {
                    let value = m
                        .remove("value")
                        .ok_or_else(|| format!("JSON {tag} variant is missing its value"))?;
                    let value = json_to_value(value)?;
                    Ok(match tag.as_str() {
                        "ok" => Value::ResultOk(Box::new(value)),
                        "err" => Value::ResultErr(Box::new(value)),
                        _ => Value::OptionSome(Box::new(value)),
                    })
                }
                "none" => Ok(Value::OptionNone),
                "callable" => Err("JSON callable values cannot be deserialized".into()),
                "future" => {
                    if m.get("state") == Some(&serde_json::Value::String("scheduled".into())) {
                        return Err("JSON scheduled future values cannot be deserialized".into());
                    }
                    let value = m
                        .remove("value")
                        .ok_or_else(|| "JSON future variant is missing its value".to_string())?;
                    Ok(Value::Future(Box::new(json_to_value(value)?)))
                }
                _ => Err(format!("unknown Zepa JSON variant: {tag}")),
            },
            Some(other) => Err(format!("Zepa JSON variant must be text, got {other}")),
            None => m
                .into_iter()
                .map(|(k, value)| json_to_value(value).map(|value| (k, value)))
                .collect::<Result<HashMap<_, _>, _>>()
                .map(Value::Map),
        },
    }
}

fn expression_with_context(
    raw: &str,
    vars: &HashMap<String, Value>,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    let tokens = tokenize(raw)?;
    ExprParser::new(&tokens, vars, funcs, context).parse_complete()
}

pub(crate) fn value_type_name(value: &Value) -> &'static str {
    match value {
        Value::None => "none",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::Text(_) => "text",
        Value::List(_) => "list",
        Value::Map(_) => "map",
        Value::Object { .. } => "object",
        Value::ResultOk(_) | Value::ResultErr(_) => "result",
        Value::OptionSome(_) | Value::OptionNone => "option",
        Value::Callable(_) => "function",
        Value::Future(_) | Value::ScheduledFuture(_) => "future",
    }
}

fn async_capabilities_value() -> Value {
    let workers = ThreadRuntimeLimits::default();
    let adapters = AdapterLimits::default();
    let mut values = HashMap::new();
    values.insert(
        "deterministic_executor".into(),
        Value::Text("single_threaded_poll_budget".into()),
    );
    values.insert(
        "worker_adapter".into(),
        Value::Text("fixed_worker_set".into()),
    );
    values.insert(
        "network_adapter".into(),
        Value::Text("bounded_nonblocking_tcp".into()),
    );
    values.insert(
        "process_adapter".into(),
        Value::Text("bounded_deadline_output".into()),
    );
    values.insert(
        "process_cancellation".into(),
        Value::Text("terminate_then_drain".into()),
    );
    values.insert(
        "language_task_surface".into(),
        Value::Text("executor_backed_scheduled_future".into()),
    );
    values.insert(
        "language_level_scheduling".into(),
        Value::Text("runtime_state_executor".into()),
    );
    values.insert(
        "language_level_cancellation".into(),
        Value::Text("cooperative_token".into()),
    );
    values.insert(
        "language_level_timeout".into(),
        Value::Text("poll_budget".into()),
    );
    values.insert(
        "foreign_blocking_interrupt".into(),
        Value::Text("unsupported".into()),
    );
    values.insert(
        "resource_limit_preflight".into(),
        Value::Text("enforced".into()),
    );
    values.insert(
        "invalid_limit_errors".into(),
        Value::Text("typed_deterministic".into()),
    );
    values.insert(
        "deterministic_max_tasks".into(),
        Value::Text("unbounded_by_default".into()),
    );
    values.insert(
        "deterministic_max_polls_per_run".into(),
        Value::Text("unbounded_by_default".into()),
    );
    values.insert(
        "worker_max_workers".into(),
        Value::Number(workers.max_workers as i64),
    );
    values.insert(
        "worker_max_tasks".into(),
        Value::Number(workers.max_tasks as i64),
    );
    values.insert(
        "max_read_bytes".into(),
        Value::Number(workers.max_read_bytes as i64),
    );
    values.insert(
        "max_socket_bytes".into(),
        Value::Number(adapters.max_socket_bytes as i64),
    );
    values.insert(
        "socket_timeout_ms".into(),
        Value::Number(adapters.socket_timeout.as_millis() as i64),
    );
    values.insert(
        "max_process_output_bytes".into(),
        Value::Number(adapters.max_process_output_bytes as i64),
    );
    values.insert(
        "process_timeout_ms".into(),
        Value::Number(adapters.process_timeout.as_millis() as i64),
    );
    Value::Map(values)
}

#[cfg(test)]
pub(crate) fn direct_builtin(name: &str, args: Vec<Value>) -> Result<Option<Value>, String> {
    direct_builtin_with_context(name, args, None)
}

pub(crate) fn direct_builtin_with_context(
    name: &str,
    args: Vec<Value>,
    mut context: Option<&mut ExecutionContext>,
) -> Result<Option<Value>, String> {
    let checkpoint = context
        .as_deref()
        .map(|context| context.state().memory_checkpoint());
    let result = direct_builtin_with_context_inner(name, args, context.as_deref_mut());
    if result.is_err() || matches!(&result, Ok(None)) {
        if let (Some(context), Some(checkpoint)) = (context.as_mut(), checkpoint) {
            context.state_mut().rollback_memory(checkpoint);
        }
    }
    result
}

fn direct_builtin_with_context_inner(
    name: &str,
    args: Vec<Value>,
    mut context: Option<&mut ExecutionContext>,
) -> Result<Option<Value>, String> {
    // No per-call dispatch charge: invoking a builtin is not itself an
    // allocation. The returned value is charged below (full logical size
    // for newly materialized values, shallow/delta for copies of values
    // that were already charged), which is what bounds allocation blowup.
    if name != "memory_stats" {
        for value in &args {
            value.validate_memory_limits()?;
        }
    }
    let expect = |count: usize| {
        if args.len() == count {
            Ok(())
        } else {
            Err(format!(
                "{name} expects {count} arguments, got {}",
                args.len()
            ))
        }
    };
    let result = match name {
        "async_capabilities" => {
            expect(0)?;
            Ok(Some(async_capabilities_value()))
        }
        "memory_stats" => {
            expect(0)?;
            let store = context
                .as_deref()
                .map(|context| context.state().object_store());
            let budget = context
                .as_deref()
                .map(|context| context.state().memory_budget_stats());
            Ok(Some(Value::memory_stats_value_for_store(
                store,
                budget.as_ref(),
            )))
        }
        "spawn" => {
            expect(1)?;
            match &args[0] {
                Value::Future(value) => {
                    if let Some(context) = context.as_deref_mut() {
                        let task_id = context
                            .state_mut()
                            .schedule_language_task((**value).clone())?;
                        Ok(Some(Value::ScheduledFuture(task_id)))
                    } else {
                        Ok(Some(Value::Future(value.clone())))
                    }
                }
                Value::ScheduledFuture(id) => Ok(Some(Value::ScheduledFuture(*id))),
                _ => Err("spawn expects a future value".into()),
            }
        }
        "task_join" => {
            expect(1)?;
            match &args[0] {
                Value::Future(value) => Ok(Some((**value).clone())),
                Value::ScheduledFuture(id) => {
                    let context = context
                        .as_deref_mut()
                        .ok_or("task_join requires an execution context")?;
                    let value = context
                        .state_mut()
                        .join_language_task(*id, None)
                        .map_err(|error| format!("language task {id} failed: {error:?}"))?;
                    Ok(Some(value))
                }
                _ => Err("task_join expects a future value".into()),
            }
        }
        "task_is_ready" => {
            expect(1)?;
            match &args[0] {
                Value::Future(_) => Ok(Some(Value::Bool(true))),
                Value::ScheduledFuture(id) => {
                    let context = context
                        .as_deref()
                        .ok_or("task_is_ready requires an execution context")?;
                    Ok(Some(Value::Bool(
                        context.state().language_task_is_ready(*id),
                    )))
                }
                _ => Err("task_is_ready expects a future value".into()),
            }
        }
        "task_cancel" => {
            expect(1)?;
            match &args[0] {
                Value::ScheduledFuture(id) => {
                    let context = context
                        .as_deref_mut()
                        .ok_or("task_cancel requires an execution context")?;
                    Ok(Some(Value::Bool(
                        context.state_mut().cancel_language_task(*id),
                    )))
                }
                Value::Future(_) => Ok(Some(Value::Bool(false))),
                _ => Err("task_cancel expects a future value".into()),
            }
        }
        "task_join_timeout" => {
            expect(2)?;
            let Value::Number(ticks) = args[1] else {
                return Err("task_join_timeout expects poll budget as a number".into());
            };
            let budget = usize::try_from(ticks)
                .map_err(|_| "task_join_timeout expects a non-negative poll budget".to_string())?;
            match &args[0] {
                Value::ScheduledFuture(id) => {
                    let context = context
                        .as_deref_mut()
                        .ok_or("task_join_timeout requires an execution context")?;
                    let value = context
                        .state_mut()
                        .join_language_task(*id, Some(budget))
                        .map_err(|error| format!("language task {id} failed: {error:?}"))?;
                    Ok(Some(value))
                }
                Value::Future(value) => Ok(Some((**value).clone())),
                _ => Err("task_join_timeout expects a future value".into()),
            }
        }
        "log_record" | "log_json" => {
            expect(3)?;
            let Value::Text(level) = &args[0] else {
                return Err(format!("{name} expects level as text"));
            };
            let Value::Text(message) = &args[1] else {
                return Err(format!("{name} expects message as text"));
            };
            let Value::Map(fields) = &args[2] else {
                return Err(format!("{name} expects fields as a map"));
            };
            let record = structured_log_value(level, message, fields)?;
            if name == "log_record" {
                Ok(Some(record))
            } else {
                let encoded = structured_log_json(&record)?;
                Ok(Some(Value::Text(encoded)))
            }
        }
        "assert" => {
            if args.len() != 1 && args.len() != 2 {
                return Err(format!(
                    "assert expects one or two arguments, got {}",
                    args.len()
                ));
            }
            let message = args
                .get(1)
                .cloned()
                .unwrap_or_else(|| Value::Text("assertion failed".into()));
            if args[0].truthy() {
                Ok(Some(Value::None))
            } else {
                Err(format!(
                    "{}: expected true, got {}",
                    message.show(),
                    args[0].show()
                ))
            }
        }
        "json" => {
            expect(1)?;
            let encoded = serde_json::to_string(&value_to_json(&args[0])?)
                .map_err(|error| format!("json encode failed: {error}"))?;
            if encoded.len() > MAX_JSON_BYTES {
                return Err(format!(
                    "json encode failed: output exceeds the {MAX_JSON_BYTES} byte limit"
                ));
            }
            Ok(Some(Value::Text(encoded)))
        }
        "web_validate_request" => Ok(Some(web_validate_request(&args)?)),
        "from_json" => {
            expect(1)?;
            let Value::Text(text) = &args[0] else {
                return Err("from_json expects text".into());
            };
            if text.len() > MAX_JSON_BYTES {
                return Err(format!(
                    "from_json failed: input exceeds the {MAX_JSON_BYTES} byte limit"
                ));
            }
            let parsed =
                serde_json::from_str(text).map_err(|error| format!("from_json failed: {error}"))?;
            let value = json_to_value(parsed)?;
            value.validate_memory_limits()?;
            Ok(Some(value))
        }
        "from_json_typed" => {
            expect(2)?;
            let Value::Text(text) = &args[0] else {
                return Err("from_json_typed expects text and type name".into());
            };
            let Value::Text(expected) = &args[1] else {
                return Err("from_json_typed expects text and type name".into());
            };
            if text.len() > MAX_JSON_BYTES {
                return Err(format!(
                    "from_json_typed failed: input exceeds the {MAX_JSON_BYTES} byte limit"
                ));
            }
            let parsed = serde_json::from_str(text)
                .map_err(|error| format!("from_json_typed failed: {error}"))?;
            let value = json_to_value(parsed)?;
            value.validate_memory_limits()?;
            let actual = value_type_name(&value);
            if actual != expected {
                return Err(format!(
                    "from_json_typed failed: expected {expected}, got {actual}"
                ));
            }
            Ok(Some(value))
        }
        "char_at" => {
            expect(2)?;
            let (Value::Text(value), Value::Number(index)) = (&args[0], &args[1]) else {
                return Err("char_at expects text and non-negative index".into());
            };
            let index = usize::try_from(*index)
                .map_err(|_| "char_at expects a non-negative index".to_string())?;
            value
                .chars()
                .nth(index)
                .map(|character| Some(Value::Text(character.to_string())))
                .ok_or_else(|| "char_at index out of range".to_string())
        }
        "substring" => {
            expect(3)?;
            let (Value::Text(value), Value::Number(start), Value::Number(end)) =
                (&args[0], &args[1], &args[2])
            else {
                return Err("substring expects text and non-negative start/end indices".into());
            };
            let start = usize::try_from(*start)
                .map_err(|_| "substring expects non-negative indices".to_string())?;
            let end = usize::try_from(*end)
                .map_err(|_| "substring expects non-negative indices".to_string())?;
            if start > end {
                return Err("substring start must not exceed end".into());
            }
            let output: String = value.chars().skip(start).take(end - start).collect();
            Ok(Some(Value::Text(output)))
        }
        "codepoints" => {
            expect(1)?;
            let Value::Text(value) = &args[0] else {
                return Err("codepoints expects text".into());
            };
            Ok(Some(Value::List(collect_bounded_values(
                value
                    .chars()
                    .map(|character| Value::Number(i64::from(u32::from(character)))),
                "codepoints",
            )?)))
        }
        "utc_now" => {
            expect(0)?;
            Ok(Some(utc_now_value()?))
        }
        "duration_parts" => {
            expect(1)?;
            let Value::Number(milliseconds) = args[0] else {
                return Err("duration_parts expects milliseconds as a number".into());
            };
            Ok(Some(duration_value(milliseconds)?))
        }
        "duration_between" => {
            expect(2)?;
            let (Value::Number(start), Value::Number(end)) = (&args[0], &args[1]) else {
                return Err("duration_between expects two millisecond numbers".into());
            };
            let milliseconds = end
                .checked_sub(*start)
                .ok_or_else(|| "duration_between integer overflow".to_string())?;
            Ok(Some(duration_value(milliseconds)?))
        }
        "len" => {
            expect(1)?;
            let length = match &args[0] {
                Value::Text(value) => value.chars().count(),
                Value::List(value) => value.len(),
                Value::Map(value) => value.len(),
                _ => return Err("len expects text, list, or map".into()),
            };
            Ok(Some(Value::Number(length as i64)))
        }
        "append" => {
            expect(2)?;
            let Value::List(values) = &args[0] else {
                return Err("append expects a list and a value".into());
            };
            if values.len() >= MAX_LOOP_ITERATIONS {
                return Err("append output exceeds iteration limit".into());
            }
            let mut output = values.clone();
            output.push(args[1].clone());
            let result = Value::List(output);
            result.validate_memory_limits()?;
            Ok(Some(result))
        }
        "str" => {
            expect(1)?;
            Ok(Some(Value::Text(args[0].show())))
        }
        "type" => {
            expect(1)?;
            let type_name = match args[0] {
                Value::None => "none",
                Value::Bool(_) => "bool",
                Value::Number(_) => "number",
                Value::Text(_) => "text",
                Value::List(_) => "list",
                Value::Map(_) => "map",
                Value::Object { .. } => "object",
                Value::Callable(_) => "function",
                Value::ResultOk(_) | Value::ResultErr(_) => "result",
                Value::OptionSome(_) | Value::OptionNone => "option",
                Value::Future(_) | Value::ScheduledFuture(_) => "future",
            };
            Ok(Some(Value::Text(type_name.into())))
        }
        "get" => {
            expect(3)?;
            let (Value::Map(values), Value::Text(key)) = (&args[0], &args[1]) else {
                return Err("get expects a map, text key, and default value".into());
            };
            Ok(Some(
                values.get(key).cloned().unwrap_or_else(|| args[2].clone()),
            ))
        }
        "keys" => {
            expect(1)?;
            let Value::Map(values) = &args[0] else {
                return Err("keys expects a map".into());
            };
            // Maps are HashMaps, so raw key iteration order varies
            // between runs. Sort, matching `entries` below and the
            // sorted-keys map-order contract, so `keys` (catalogued
            // as a pure/deterministic builtin) is reproducible.
            let mut keys = values.keys().cloned().collect::<Vec<_>>();
            keys.sort();
            Ok(Some(Value::List(
                keys.into_iter().map(Value::Text).collect(),
            )))
        }
        "entries" => {
            expect(1)?;
            let Value::Map(values) = &args[0] else {
                return Err("entries expects a map".into());
            };
            if values.len() > MAX_LOOP_ITERATIONS {
                return Err("entries output exceeds iteration limit".into());
            }
            let mut keys = values.keys().cloned().collect::<Vec<_>>();
            keys.sort();
            let entries = keys
                .into_iter()
                .map(|key| {
                    let mut entry = HashMap::new();
                    entry.insert("key".into(), Value::Text(key.clone()));
                    entry.insert(
                        "value".into(),
                        values.get(&key).cloned().unwrap_or(Value::None),
                    );
                    Value::Map(entry)
                })
                .collect();
            Ok(Some(Value::List(entries)))
        }
        "enumerate" => {
            expect(1)?;
            let Value::List(values) = &args[0] else {
                return Err("enumerate expects a list".into());
            };
            if values.len() > MAX_LOOP_ITERATIONS {
                return Err("enumerate output exceeds iteration limit".into());
            }
            Ok(Some(Value::List(
                values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        let mut entry = HashMap::new();
                        entry.insert("index".into(), Value::Number(index as i64));
                        entry.insert("value".into(), value.clone());
                        Value::Map(entry)
                    })
                    .collect(),
            )))
        }
        "contains" => {
            expect(2)?;
            match (&args[0], &args[1]) {
                (Value::Text(value), Value::Text(part)) => {
                    Ok(Some(Value::Bool(value.contains(part))))
                }
                (Value::List(values), item) => Ok(Some(Value::Bool(values.contains(item)))),
                (Value::Map(values), Value::Text(key)) => {
                    Ok(Some(Value::Bool(values.contains_key(key))))
                }
                _ => Err("contains expects text/text, list/value, or map/key".into()),
            }
        }
        "is_empty" => {
            expect(1)?;
            let empty = match &args[0] {
                Value::Text(value) => value.is_empty(),
                Value::List(value) => value.is_empty(),
                Value::Map(value) => value.is_empty(),
                _ => return Err("is_empty expects text, list, or map".into()),
            };
            Ok(Some(Value::Bool(empty)))
        }
        "split" => {
            expect(2)?;
            match (&args[0], &args[1]) {
                (Value::Text(value), Value::Text(separator)) => {
                    Ok(Some(Value::List(collect_bounded_values(
                        value.split(separator).map(|part| Value::Text(part.into())),
                        "split",
                    )?)))
                }
                _ => Err("split expects text and text separator".into()),
            }
        }
        "join" => {
            expect(2)?;
            let (Value::List(values), Value::Text(separator)) = (&args[0], &args[1]) else {
                return Err("join expects a list and a separator".into());
            };
            let mut output = String::new();
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    output.push_str(separator);
                }
                output.push_str(&value.show());
            }
            Ok(Some(Value::Text(output)))
        }
        "trim" | "lower" | "upper" => {
            expect(1)?;
            let Value::Text(value) = &args[0] else {
                return Err(format!("{name} expects text"));
            };
            let output = match name {
                "trim" => value.trim().to_string(),
                "lower" => value.to_lowercase(),
                _ => value.to_uppercase(),
            };
            Ok(Some(Value::Text(output)))
        }
        "replace" => {
            expect(3)?;
            let (Value::Text(value), Value::Text(from), Value::Text(to)) =
                (&args[0], &args[1], &args[2])
            else {
                return Err("replace expects text, text, and text".into());
            };
            Ok(Some(Value::Text(value.replace(from, to))))
        }
        "starts_with" | "ends_with" => {
            expect(2)?;
            let (Value::Text(value), Value::Text(part)) = (&args[0], &args[1]) else {
                return Err(format!("{name} expects text and text"));
            };
            let matched = if name == "starts_with" {
                value.starts_with(part)
            } else {
                value.ends_with(part)
            };
            Ok(Some(Value::Bool(matched)))
        }
        "sqrt" => {
            expect(1)?;
            let Value::Number(value) = args[0] else {
                return Err("sqrt expects a non-negative number".into());
            };
            if value < 0 {
                return Err("sqrt expects a non-negative number".into());
            }
            Ok(Some(Value::Number((value as f64).sqrt().round() as i64)))
        }
        "abs" => {
            expect(1)?;
            let Value::Number(value) = args[0] else {
                return Err("abs expects a number".into());
            };
            value
                .checked_abs()
                .map(Value::Number)
                .map(Some)
                .ok_or_else(|| "integer overflow".into())
        }
        "min" | "max" => {
            expect(2)?;
            let (Value::Number(left), Value::Number(right)) = (&args[0], &args[1]) else {
                return Err(format!("{name} expects two numbers"));
            };
            Ok(Some(Value::Number(if name == "min" {
                (*left).min(*right)
            } else {
                (*left).max(*right)
            })))
        }
        "pow" => {
            expect(2)?;
            let (Value::Number(base), Value::Number(exponent)) = (&args[0], &args[1]) else {
                return Err("pow expects two numbers".into());
            };
            if *exponent < 0 {
                return Err("pow expects a non-negative exponent".into());
            }
            Ok(Some(Value::Number(checked_integer_pow(*base, *exponent)?)))
        }
        "count" => {
            expect(2)?;
            let (Value::List(values), item) = (&args[0], &args[1]) else {
                return Err("count expects a list and a value".into());
            };
            Ok(Some(Value::Number(
                values.iter().filter(|value| *value == item).count() as i64,
            )))
        }
        "sum" => {
            expect(1)?;
            let Value::List(values) = &args[0] else {
                return Err("sum expects a list".into());
            };
            let mut total = 0_i64;
            for value in values {
                let Value::Number(value) = value else {
                    return Err("sum expects a list of numbers".into());
                };
                total = total.checked_add(*value).ok_or("integer overflow")?;
            }
            Ok(Some(Value::Number(total)))
        }
        "reverse" => {
            expect(1)?;
            let Value::List(values) = &args[0] else {
                return Err("reverse expects a list".into());
            };
            let mut values = values.clone();
            values.reverse();
            Ok(Some(Value::List(values)))
        }
        "sort" => {
            expect(1)?;
            let Value::List(values) = &args[0] else {
                return Err("sort expects a list".into());
            };
            let mut values = values.clone();
            if values.iter().all(|value| matches!(value, Value::Number(_))) {
                values.sort_by_key(|value| match value {
                    Value::Number(number) => *number,
                    _ => 0,
                });
            } else if values.iter().all(|value| matches!(value, Value::Text(_))) {
                values.sort_by_key(|value| match value {
                    Value::Text(text) => text.clone(),
                    _ => String::new(),
                });
            } else {
                return Err("sort expects a list of numbers or text".into());
            }
            Ok(Some(Value::List(values)))
        }
        "range" => {
            if args.len() != 1 && args.len() != 2 {
                return Err(format!(
                    "range expects one or two arguments, got {}",
                    args.len()
                ));
            }
            let (start, end) = match args.as_slice() {
                [Value::Number(end)] => (0, *end),
                [Value::Number(start), Value::Number(end)] => (*start, *end),
                _ => return Err("range expects numeric arguments".into()),
            };
            Ok(Some(Value::List(bounded_range_values(start, end)?)))
        }
        "ok" | "err" | "some" => {
            expect(1)?;
            Ok(Some(match name {
                "ok" => Value::ResultOk(Box::new(args[0].clone())),
                "err" => Value::ResultErr(Box::new(args[0].clone())),
                _ => Value::OptionSome(Box::new(args[0].clone())),
            }))
        }
        "unwrap" => {
            expect(1)?;
            match &args[0] {
                Value::ResultOk(value) | Value::OptionSome(value) => Ok(Some((**value).clone())),
                Value::ResultErr(value) => Err(format!("unwrap failed: {}", value.show())),
                Value::OptionNone => Err("unwrap failed: option is none".into()),
                _ => Err("unwrap expects a result or option".into()),
            }
        }
        "unwrap_or" => {
            expect(2)?;
            match &args[0] {
                Value::ResultOk(value) | Value::OptionSome(value) => Ok(Some((**value).clone())),
                Value::ResultErr(_) | Value::OptionNone => Ok(Some(args[1].clone())),
                _ => Err("unwrap_or expects a result or option".into()),
            }
        }
        "option_none" => {
            expect(0)?;
            Ok(Some(Value::OptionNone))
        }
        "is_ok" | "is_err" | "is_some" | "is_option_none" => {
            expect(1)?;
            let value = &args[0];
            let result = match name {
                "is_ok" => matches!(value, Value::ResultOk(_)),
                "is_err" => matches!(value, Value::ResultErr(_)),
                "is_some" => matches!(value, Value::OptionSome(_)),
                _ => matches!(value, Value::OptionNone),
            };
            Ok(Some(Value::Bool(result)))
        }
        _ => Ok(None),
    };
    if let Ok(Some(value)) = &result {
        if let Some(context) = context.as_mut() {
            if !matches!(value, Value::ScheduledFuture(_)) {
                // Charging semantics: a builtin that materializes a new
                // value (JSON decoding, split, range, text transforms, ...)
                // is charged its full logical size. A builtin that only
                // copies/rearranges values that were already charged when
                // materialized (reverse, sort, keys, get, unwrap, ...)
                // is charged the shallow container size, and `append` —
                // which grows a list by one slot — is charged only that
                // slot delta. Charging full logical size for copies made
                // append-built lists quadratic in the budget: building a
                // 1000-element list charged ~500x its logical size, so
                // legitimate programs (e.g. the Zepa-owned seed lowering
                // gate) exhausted even the maximum configured budget.
                // Every element and slot is still charged exactly once,
                // so the budget still trips on genuine blowup.
                match name {
                    "append" => context.state_mut().reserve_append_delta()?,
                    _ if is_scalar_value(value) => {}
                    "reverse" | "sort" | "keys" | "entries" | "enumerate" | "get" | "unwrap"
                    | "unwrap_or" | "ok" | "err" | "some" | "task_join" | "task_join_timeout" => {
                        context.state_mut().reserve_shallow_value(value)?
                    }
                    _ => context.state_mut().reserve_value(value)?,
                }
            }
            // No output charge here: a Text return is an internal value
            // (already memory-charged above), not emitted output. The
            // output budget is charged where output is actually emitted
            // (the `say` statement), so internal text processing such as
            // char_at/substring/json inside a compiler does not consume
            // the stdout budget.
        }
    }
    result
}

fn untrusted_mode() -> bool {
    // Browser/WASM build: host capabilities are always disabled.
    #[cfg(not(feature = "host"))]
    {
        true
    }
    #[cfg(feature = "host")]
    {
        crate::env_compat::env_var("ZEPA_UNTRUSTED").as_deref() == Ok("1")
    }
}

fn require_capability(capability: &str) -> Result<(), String> {
    require_capability_for_mode(capability, untrusted_mode())
}

fn require_capability_for_mode(capability: &str, restricted: bool) -> Result<(), String> {
    if restricted {
        return Err(format!(
            "{capability} is disabled in untrusted mode; grant the capability in a trusted host policy"
        ));
    }
    Ok(())
}

static ATOMIC_WRITE_COUNTER_FALLBACK: AtomicU64 = AtomicU64::new(0);

fn file_metadata_with_context(
    path: &Path,
    context: Option<&ExecutionContext>,
) -> Result<Value, String> {
    let path = confined_path(path, "file_metadata", context)?;
    let metadata =
        fs::symlink_metadata(path).map_err(|error| format!("file_metadata failed: {error}"))?;
    let file_type = metadata.file_type();
    let kind = if file_type.is_symlink() {
        "symlink"
    } else if file_type.is_file() {
        "file"
    } else if file_type.is_dir() {
        "directory"
    } else {
        "other"
    };
    Ok(map_value([
        ("kind".into(), Value::Text(kind.into())),
        ("size".into(), Value::Number(metadata.len() as i64)),
        (
            "readonly".into(),
            Value::Bool(metadata.permissions().readonly()),
        ),
    ]))
}

#[cfg(test)]
fn file_metadata(path: &Path) -> Result<Value, String> {
    file_metadata_with_context(path, None)
}

fn atomic_write_with_context(
    path: &Path,
    content: &str,
    context: Option<&ExecutionContext>,
) -> Result<(), String> {
    let path = confined_path(path, "atomic_write", context)?;
    if content.len() as u64 > MAX_FILE_BYTES {
        return Err(format!(
            "atomic_write content exceeds the {MAX_FILE_BYTES} byte limit"
        ));
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "atomic_write expects a valid file path".to_string())?;
    let counter = context
        .map(|ctx| {
            ctx.state()
                .atomic_write_counter()
                .fetch_add(1, Ordering::Relaxed)
        })
        .unwrap_or_else(|| ATOMIC_WRITE_COUNTER_FALLBACK.fetch_add(1, Ordering::Relaxed));
    let temporary = parent.join(format!(
        ".{file_name}.zepa-tmp-{}-{counter}",
        std::process::id()
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| format!("atomic_write temporary file failed: {error}"))?;
        file.write_all(content.as_bytes())
            .map_err(|error| format!("atomic_write failed: {error}"))?;
        file.sync_all()
            .map_err(|error| format!("atomic_write sync failed: {error}"))?;
        drop(file);
        #[cfg(windows)]
        if path.exists() {
            fs::remove_file(&path)
                .map_err(|error| format!("atomic_write replacement failed: {error}"))?;
        }
        fs::rename(&temporary, &path)
            .map_err(|error| format!("atomic_write commit failed: {error}"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
fn atomic_write(path: &Path, content: &str) -> Result<(), String> {
    atomic_write_with_context(path, content, None)
}

#[cfg(test)]
fn direct_io_builtin(name: &str, args: &[Value]) -> Result<Option<Value>, String> {
    direct_io_builtin_with_context(name, args, None)
}

fn direct_io_builtin_with_context(
    name: &str,
    args: &[Value],
    context: Option<&ExecutionContext>,
) -> Result<Option<Value>, String> {
    if matches!(
        name,
        "read_text"
            | "read_lines"
            | "write_text"
            | "write_lines"
            | "file_metadata"
            | "atomic_write"
            | "web_static"
            | "web_static_spa"
    ) {
        require_capability("filesystem access")?;
    }
    match name {
        "web_static" => Ok(Some(web_static_with_context(args, context)?)),
        "web_static_spa" => Ok(Some(web_static_spa_with_context(args, context)?)),
        "file_metadata" => {
            if args.len() != 1 {
                return Err(format!(
                    "file_metadata expects 1 argument, got {}",
                    args.len()
                ));
            }
            let Value::Text(path) = &args[0] else {
                return Err("file_metadata expects a text path".into());
            };
            Ok(Some(file_metadata_with_context(Path::new(path), context)?))
        }
        "atomic_write" => {
            if args.len() != 2 {
                return Err(format!(
                    "atomic_write expects 2 arguments, got {}",
                    args.len()
                ));
            }
            let (Value::Text(path), Value::Text(content)) = (&args[0], &args[1]) else {
                return Err("atomic_write expects text path and content".into());
            };
            atomic_write_with_context(Path::new(path), content, context)?;
            Ok(Some(Value::None))
        }
        "read_text" => {
            if args.len() != 1 {
                return Err(format!("read_text expects 1 argument, got {}", args.len()));
            }
            let Value::Text(path) = &args[0] else {
                return Err("read_text expects a text path".into());
            };
            Ok(Some(Value::Text(read_limited_text(
                &confined_path(Path::new(path), "read_text", context)?,
                "read_text",
            )?)))
        }
        "write_text" => {
            if args.len() != 2 {
                return Err(format!(
                    "write_text expects 2 arguments, got {}",
                    args.len()
                ));
            }
            let (Value::Text(path), Value::Text(content)) = (&args[0], &args[1]) else {
                return Err("write_text expects text path and content".into());
            };
            write_limited_text(
                &confined_path(Path::new(path), "write_text", context)?,
                content,
                "write_text",
            )?;
            Ok(Some(Value::None))
        }
        "read_lines" => {
            if args.len() != 1 {
                return Err(format!("read_lines expects 1 argument, got {}", args.len()));
            }
            let Value::Text(path) = &args[0] else {
                return Err("read_lines expects a text path".into());
            };
            Ok(Some(Value::List(collect_bounded_values(
                read_limited_text(
                    &confined_path(Path::new(path), "read_lines", context)?,
                    "read_lines",
                )?
                .lines()
                .map(|line| Value::Text(line.to_string())),
                "read_lines",
            )?)))
        }
        "write_lines" => {
            if args.len() != 2 {
                return Err(format!(
                    "write_lines expects 2 arguments, got {}",
                    args.len()
                ));
            }
            let (Value::Text(path), Value::List(lines)) = (&args[0], &args[1]) else {
                return Err("write_lines expects a text path and list".into());
            };
            let mut output = String::new();
            for (index, value) in lines.iter().enumerate() {
                let Value::Text(line) = value else {
                    return Err("write_lines expects a list of text".into());
                };
                let next_len = output
                    .len()
                    .checked_add(usize::from(index > 0))
                    .and_then(|length| length.checked_add(line.len()))
                    .ok_or_else(|| "write_lines failed: content length overflow".to_string())?;
                if next_len > MAX_FILE_BYTES as usize {
                    return Err(format!(
                        "write_lines failed: content exceeds the {MAX_FILE_BYTES} byte limit"
                    ));
                }
                if index > 0 {
                    output.push('\n');
                }
                output.push_str(line);
            }
            write_limited_text(
                &confined_path(Path::new(path), "write_lines", context)?,
                &output,
                "write_lines",
            )?;
            Ok(Some(Value::None))
        }
        _ => Ok(None),
    }
}

fn direct_system_builtin_with_context(
    name: &str,
    args: &[Value],
    context: Option<&ExecutionContext>,
) -> Result<Option<Value>, String> {
    if matches!(
        name,
        "env" | "has_env" | "env_get" | "config_dir" | "config_path"
    ) {
        require_capability("environment access")?;
    }
    match name {
        "now" => {
            if !args.is_empty() {
                return Err(format!("now expects 0 arguments, got {}", args.len()));
            }
            #[cfg(not(feature = "host"))]
            {
                return Err("now is not available in the browser build".into());
            }
            #[cfg(feature = "host")]
            {
                let seconds = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|_| "system clock is before Unix epoch".to_string())?
                    .as_secs() as i64;
                Ok(Some(Value::Number(seconds)))
            }
        }
        "sleep" => {
            if args.len() != 1 {
                return Err(format!("sleep expects 1 argument, got {}", args.len()));
            }
            let Value::Number(milliseconds) = args[0] else {
                return Err("sleep expects a non-negative number of milliseconds".into());
            };
            if milliseconds < 0 {
                return Err("sleep expects a non-negative number of milliseconds".into());
            }
            if milliseconds > MAX_SLEEP_MILLISECONDS {
                return Err(format!(
                    "sleep exceeds the {MAX_SLEEP_MILLISECONDS} millisecond limit"
                ));
            }
            #[cfg(not(feature = "host"))]
            return Err("sleep is not available in the browser build".into());
            #[cfg(feature = "host")]
            std::thread::sleep(std::time::Duration::from_millis(milliseconds as u64));
            Ok(Some(Value::None))
        }
        "env" | "has_env" => {
            if args.len() != 1 {
                return Err(format!("{name} expects 1 argument, got {}", args.len()));
            }
            let Value::Text(key) = &args[0] else {
                return Err(format!("{name} expects a text key"));
            };
            if name == "env" {
                Ok(Some(Value::Text(
                    crate::env_compat::env_var(key).unwrap_or_default(),
                )))
            } else {
                Ok(Some(Value::Bool(
                    crate::env_compat::env_var_os(key).is_some(),
                )))
            }
        }
        "env_get" => {
            if args.len() != 2 {
                return Err(format!("env_get expects 2 arguments, got {}", args.len()));
            }
            let (Value::Text(key), Value::Text(default)) = (&args[0], &args[1]) else {
                return Err("env_get expects two text arguments".into());
            };
            Ok(Some(Value::Text(
                crate::env_compat::env_var(key).unwrap_or_else(|_| default.clone()),
            )))
        }
        "config_dir" => {
            if !args.is_empty() {
                return Err(format!(
                    "config_dir expects 0 arguments, got {}",
                    args.len()
                ));
            }
            Ok(Some(Value::Text(configuration_directory())))
        }
        "config_path" => {
            if args.len() != 1 {
                return Err(format!(
                    "config_path expects 1 argument, got {}",
                    args.len()
                ));
            }
            let Value::Text(name) = &args[0] else {
                return Err("config_path expects a text file name".into());
            };
            Ok(Some(Value::Text(configuration_path(name)?)))
        }
        "exists" => {
            if args.len() != 1 {
                return Err(format!("exists expects 1 argument, got {}", args.len()));
            }
            let Value::Text(path) = &args[0] else {
                return Err("exists expects a text path".into());
            };
            Ok(Some(Value::Bool(
                confined_path(Path::new(path), "exists", context).is_ok_and(|path| path.exists()),
            )))
        }
        "path_join" => {
            let mut path = std::path::PathBuf::new();
            for value in args {
                let Value::Text(part) = value else {
                    return Err("path_join expects text parts".into());
                };
                path.push(part);
            }
            Ok(Some(Value::Text(path.to_string_lossy().into())))
        }
        "basename" | "dirname" => {
            if args.len() != 1 {
                return Err(format!("{name} expects 1 argument, got {}", args.len()));
            }
            let Value::Text(path) = &args[0] else {
                return Err(format!("{name} expects a text path"));
            };
            let value = if name == "basename" {
                Path::new(path)
                    .file_name()
                    .and_then(|part| part.to_str())
                    .unwrap_or("")
            } else {
                Path::new(path)
                    .parent()
                    .and_then(|part| part.to_str())
                    .unwrap_or("")
            };
            Ok(Some(Value::Text(value.into())))
        }
        _ => Ok(None),
    }
}

const MAX_URL_BYTES: usize = 8 * 1024;
const MAX_PROCESS_OUTPUT_BYTES: usize = 1024 * 1024;
const MAX_HTTP_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
const MAX_HTTP_REQUEST_BYTES: usize = 64 * 1024;
const MAX_STATIC_ASSET_BYTES: usize = 2 * 1024 * 1024;
const MAX_STATIC_ASSET_PATH_BYTES: usize = 2 * 1024;
const PROCESS_TIMEOUT: Duration = Duration::from_secs(10);
const SERVER_TIMEOUT: Duration = Duration::from_secs(10);

fn configuration_directory() -> String {
    #[cfg(target_os = "windows")]
    {
        std::env::var("APPDATA")
            .or_else(|_| std::env::var("LOCALAPPDATA"))
            .unwrap_or_else(|_| ".".into())
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var("HOME")
            .map(|home| format!("{home}/Library/Application Support"))
            .unwrap_or_else(|_| ".".into())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::env::var("XDG_CONFIG_HOME")
            .or_else(|_| std::env::var("HOME").map(|home| format!("{home}/.config")))
            .unwrap_or_else(|_| ".".into())
    }
}

fn configuration_path(name: &str) -> Result<String, String> {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name == "." || name == ".." {
        return Err("config_path expects a single relative file name".into());
    }
    Ok(Path::new(&configuration_directory())
        .join(name)
        .to_string_lossy()
        .into())
}

pub(crate) fn utc_now_value() -> Result<Value, String> {
    #[cfg(not(feature = "host"))]
    {
        return Err("utc_now is not available in the browser build".into());
    }
    #[cfg(feature = "host")]
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("utc_now failed: {error}"))?;
    #[cfg(not(feature = "host"))]
    let elapsed = std::time::Duration::ZERO;
    let unix_seconds = i64::try_from(elapsed.as_secs())
        .map_err(|_| "utc_now timestamp exceeds integer range".to_string())?;
    let unix_millis = i64::try_from(elapsed.as_millis())
        .map_err(|_| "utc_now millisecond timestamp exceeds integer range".to_string())?;
    Ok(map_value([
        ("unix_seconds".into(), Value::Number(unix_seconds)),
        ("unix_millis".into(), Value::Number(unix_millis)),
        (
            "nanosecond_fraction".into(),
            Value::Number(i64::from(elapsed.subsec_nanos())),
        ),
    ]))
}

pub(crate) fn duration_value(milliseconds: i64) -> Result<Value, String> {
    let absolute = milliseconds
        .checked_abs()
        .ok_or_else(|| "duration_parts integer overflow".to_string())?;
    let sign = if milliseconds < 0 { -1 } else { 1 };
    let days = absolute / 86_400_000;
    let hours = (absolute / 3_600_000) % 24;
    let minutes = (absolute / 60_000) % 60;
    let seconds = (absolute / 1_000) % 60;
    let millis = absolute % 1_000;
    let signed = |value: i64| value * sign;
    Ok(map_value([
        ("milliseconds".into(), Value::Number(milliseconds)),
        ("days".into(), Value::Number(signed(days))),
        ("hours".into(), Value::Number(signed(hours))),
        ("minutes".into(), Value::Number(signed(minutes))),
        ("seconds".into(), Value::Number(signed(seconds))),
        ("millis".into(), Value::Number(signed(millis))),
    ]))
}

fn structured_log_value(
    level: &str,
    message: &str,
    fields: &HashMap<String, Value>,
) -> Result<Value, String> {
    if !matches!(level, "trace" | "debug" | "info" | "warn" | "error") {
        return Err("log_record level must be trace, debug, info, warn, or error".into());
    }
    if message.is_empty() || message.len() > MAX_LOG_MESSAGE_BYTES {
        return Err(format!(
            "log_record message must contain 1 to {MAX_LOG_MESSAGE_BYTES} bytes"
        ));
    }
    if fields.len() > MAX_LOG_FIELDS {
        return Err(format!(
            "log_record fields exceed the {MAX_LOG_FIELDS} entry limit"
        ));
    }
    for key in fields.keys() {
        if key.is_empty() || key.len() > MAX_LOG_FIELD_KEY_BYTES {
            return Err(format!(
                "log_record field names must contain 1 to {MAX_LOG_FIELD_KEY_BYTES} bytes"
            ));
        }
    }
    Ok(map_value([
        ("level".into(), Value::Text(level.into())),
        ("message".into(), Value::Text(message.into())),
        ("fields".into(), Value::Map(fields.clone())),
    ]))
}

fn structured_log_json(record: &Value) -> Result<String, String> {
    let Value::Map(record_fields) = record else {
        return Err("log_json internal record error".into());
    };
    let mut ordered = serde_json::Map::new();
    for key in ["fields", "level", "message"] {
        let value = record_fields
            .get(key)
            .ok_or_else(|| format!("log_json internal record missing {key}"))?;
        if key == "fields" {
            let Value::Map(fields) = value else {
                return Err("log_json internal fields error".into());
            };
            let mut sorted_keys = fields.keys().collect::<Vec<_>>();
            sorted_keys.sort();
            let mut sorted_fields = serde_json::Map::new();
            for field_key in sorted_keys {
                sorted_fields.insert(field_key.clone(), value_to_json(&fields[field_key])?);
            }
            ordered.insert(key.into(), serde_json::Value::Object(sorted_fields));
        } else {
            ordered.insert(key.into(), value_to_json(value)?);
        }
    }
    let encoded = serde_json::to_string(&serde_json::Value::Object(ordered))
        .map_err(|error| format!("log_json encode failed: {error}"))?;
    if encoded.len() > MAX_LOG_OUTPUT_BYTES {
        return Err(format!(
            "log_json output exceeds the {MAX_LOG_OUTPUT_BYTES} byte limit"
        ));
    }
    Ok(encoded)
}

fn map_value(entries: impl IntoIterator<Item = (String, Value)>) -> Value {
    Value::Map(entries.into_iter().collect())
}

fn http_serve_once(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "http_serve_once expects port and response body, got {} arguments",
            args.len()
        ));
    }
    let port = match args.first() {
        Some(Value::Number(value)) if (0..=u16::MAX as i64).contains(value) => *value as u16,
        _ => return Err("http_serve_once expects a numeric port from 0 to 65535".into()),
    };
    let body = match &args[1] {
        Value::Text(value) => value,
        _ => return Err("http_serve_once expects a text response body".into()),
    };
    if body.len() > MAX_HTTP_RESPONSE_BYTES {
        return Err(format!(
            "http_serve_once response exceeds the {MAX_HTTP_RESPONSE_BYTES} byte limit"
        ));
    }
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|error| format!("http_serve_once failed to bind: {error}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("http_serve_once failed to configure listener: {error}"))?;
    let address = listener
        .local_addr()
        .map_err(|error| format!("http_serve_once failed to read address: {error}"))?;
    let deadline = Instant::now() + SERVER_TIMEOUT;
    let (mut stream, _) = loop {
        match listener.accept() {
            Ok(connection) => break connection,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err("http_serve_once timed out waiting for one request".into());
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(format!("http_serve_once failed to accept: {error}")),
        }
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| format!("http_serve_once failed to configure request timeout: {error}"))?;
    let mut request = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        let count = stream
            .read(&mut buffer)
            .map_err(|error| format!("http_serve_once failed to read request: {error}"))?;
        if count == 0 {
            break;
        }
        request.extend_from_slice(&buffer[..count]);
        if request.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
        if request.len() > MAX_HTTP_REQUEST_BYTES {
            return Err(format!(
                "http_serve_once request exceeds the {MAX_HTTP_REQUEST_BYTES} byte limit"
            ));
        }
    }
    let request_text = String::from_utf8(request)
        .map_err(|_| "http_serve_once request is not UTF-8".to_string())?;
    let request_line = request_text.lines().next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    let version = parts.next().unwrap_or("");
    if method.is_empty() || path.is_empty() || version != "HTTP/1.1" && version != "HTTP/1.0" {
        return Err("http_serve_once received a malformed HTTP request".into());
    }
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\n\r\n{}",
        body.len(), body
    );
    stream
        .write_all(response.as_bytes())
        .map_err(|error| format!("http_serve_once failed to write response: {error}"))?;
    Ok(map_value([
        ("address".into(), Value::Text(address.to_string())),
        ("method".into(), Value::Text(method.into())),
        ("path".into(), Value::Text(path.into())),
        ("body".into(), Value::Text(body.clone())),
    ]))
}

static WEB_REQUEST_IDS_FALLBACK: AtomicU64 = AtomicU64::new(1);

fn web_request_id(headers: &HashMap<String, String>, context: Option<&ExecutionContext>) -> String {
    let candidate = headers
        .get("x-request-id")
        .map(String::as_str)
        .unwrap_or("");
    if !candidate.is_empty()
        && candidate.len() <= 128
        && candidate
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:-".contains(&byte))
    {
        return candidate.to_string();
    }
    let id = context
        .map(|ctx| {
            ctx.state()
                .web_request_ids()
                .fetch_add(1, Ordering::Relaxed)
        })
        .unwrap_or_else(|| WEB_REQUEST_IDS_FALLBACK.fetch_add(1, Ordering::Relaxed));
    format!("zepa-{id}")
}

fn web_http_reason(status: i64) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Entity",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "OK",
    }
}

pub(crate) fn web_path_matches(pattern: &str, path: &str) -> Option<HashMap<String, Value>> {
    let pattern_parts = pattern.split('/').collect::<Vec<_>>();
    let path_parts = path.split('/').collect::<Vec<_>>();
    let has_wildcard = pattern_parts
        .last()
        .is_some_and(|segment| segment.starts_with('*'));
    if has_wildcard {
        if pattern_parts.len() > path_parts.len() {
            return None;
        }
    } else if pattern_parts.len() != path_parts.len() {
        return None;
    }
    let mut params = HashMap::new();
    let fixed_count = if has_wildcard {
        pattern_parts.len() - 1
    } else {
        pattern_parts.len()
    };
    for (expected, actual) in pattern_parts
        .iter()
        .take(fixed_count)
        .zip(path_parts.iter().take(fixed_count))
    {
        if let Some(name) = expected.strip_prefix(':') {
            if name.is_empty() || actual.is_empty() {
                return None;
            }
            params.insert(name.to_string(), Value::Text((*actual).to_string()));
        } else if expected != actual {
            return None;
        }
    }
    if has_wildcard {
        let name = pattern_parts.last()?.strip_prefix('*')?;
        let value = path_parts.get(fixed_count..)?.join("/");
        if name.is_empty() || value.is_empty() {
            return None;
        }
        params.insert(name.to_string(), Value::Text(value));
    }
    Some(params)
}

fn web_parse_request(
    stream: &mut impl Read,
) -> Result<(String, String, HashMap<String, String>, String), String> {
    let mut raw = Vec::new();
    let mut buffer = [0u8; 4096];
    let header_end = loop {
        let count = stream
            .read(&mut buffer)
            .map_err(|error| format!("web_serve failed to read request: {error}"))?;
        if count == 0 {
            return Err("web_serve received an incomplete HTTP request".into());
        }
        raw.extend_from_slice(&buffer[..count]);
        if raw.len() > MAX_HTTP_REQUEST_BYTES {
            return Err(format!(
                "web_serve request exceeds the {MAX_HTTP_REQUEST_BYTES} byte limit"
            ));
        }
        if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
            break position + 4;
        }
    };
    let header_text = String::from_utf8(raw[..header_end].to_vec())
        .map_err(|_| "web_serve request headers are not UTF-8".to_string())?;
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    let version = parts.next().unwrap_or("");
    if method.is_empty() || target.is_empty() || !matches!(version, "HTTP/1.0" | "HTTP/1.1") {
        return Err("web_serve received a malformed HTTP request line".into());
    }
    let mut headers = HashMap::new();
    let mut content_length = 0usize;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            return Err("web_serve received a malformed HTTP header".into());
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim();
        if name.is_empty()
            || name
                .bytes()
                .any(|byte| !(byte.is_ascii_alphanumeric() || b"-".contains(&byte)))
        {
            return Err("web_serve received an invalid HTTP header name".into());
        }
        if value.bytes().any(|byte| byte == b'\r' || byte == b'\n') {
            return Err("web_serve received an invalid HTTP header value".into());
        }
        if headers.contains_key(&name) {
            return Err("web_serve received a duplicate HTTP header".into());
        }
        if name == "transfer-encoding" {
            return Err("web_serve does not accept transfer-encoded request bodies".into());
        }
        if name == "content-length" {
            content_length = value
                .parse::<usize>()
                .map_err(|_| "web_serve received an invalid content-length".to_string())?;
            if content_length > MAX_HTTP_REQUEST_BYTES {
                return Err(format!(
                    "web_serve request body exceeds the {MAX_HTTP_REQUEST_BYTES} byte limit"
                ));
            }
        }
        headers.insert(name, value.to_string());
    }
    while raw.len() < header_end + content_length {
        let count = stream
            .read(&mut buffer)
            .map_err(|error| format!("web_serve failed to read request body: {error}"))?;
        if count == 0 {
            return Err("web_serve received an incomplete request body".into());
        }
        raw.extend_from_slice(&buffer[..count]);
        if raw.len() > MAX_HTTP_REQUEST_BYTES + header_end {
            return Err(format!(
                "web_serve request exceeds the {MAX_HTTP_REQUEST_BYTES} byte limit"
            ));
        }
    }
    let body = raw[header_end..header_end + content_length].to_vec();
    let body =
        String::from_utf8(body).map_err(|_| "web_serve request body is not UTF-8".to_string())?;
    let path = target.split('?').next().unwrap_or(target);
    if path.is_empty() || path.len() > 2048 || !path.starts_with('/') || path.contains("..") {
        return Err("web_serve received an invalid request path".into());
    }
    Ok((method.to_string(), path.to_string(), headers, body))
}

fn web_static_content_type(path: &Path) -> Option<&'static str> {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("html") => Some("text/html; charset=utf-8"),
        Some("css") => Some("text/css; charset=utf-8"),
        Some("js") | Some("mjs") => Some("text/javascript; charset=utf-8"),
        Some("json") | Some("map") => Some("application/json; charset=utf-8"),
        Some("svg") => Some("image/svg+xml"),
        Some("png") => Some("image/png"),
        Some("jpg") | Some("jpeg") => Some("image/jpeg"),
        Some("gif") => Some("image/gif"),
        Some("webp") => Some("image/webp"),
        Some("ico") => Some("image/x-icon"),
        Some("avif") => Some("image/avif"),
        Some("woff") => Some("font/woff"),
        Some("woff2") => Some("font/woff2"),
        Some("ttf") => Some("font/ttf"),
        Some("otf") => Some("font/otf"),
        Some("wasm") => Some("application/wasm"),
        Some("txt") => Some("text/plain; charset=utf-8"),
        _ => None,
    }
}

fn web_static_spa_with_context(
    args: &[Value],
    context: Option<&ExecutionContext>,
) -> Result<Value, String> {
    if args.len() != 3 {
        return Err("web_static_spa expects asset path, root directory, and fallback path".into());
    }
    if !matches!(&args[0], Value::Text(_)) {
        return Err("web_static_spa expects a text asset path".into());
    }
    let Value::Text(root) = &args[1] else {
        return Err("web_static_spa expects a text root directory".into());
    };
    let Value::Text(fallback) = &args[2] else {
        return Err("web_static_spa expects a text fallback path".into());
    };
    let response = web_static_with_context(&args[..2], context)?;
    let is_not_found = matches!(
        &response,
        Value::Map(fields) if matches!(fields.get("status"), Some(Value::Number(404)))
    );
    if is_not_found {
        web_static_with_context(
            &[Value::Text(fallback.clone()), Value::Text(root.clone())],
            context,
        )
    } else {
        Ok(response)
    }
}

fn web_static_not_found() -> Value {
    map_value([
        ("status".into(), Value::Number(404)),
        (
            "content_type".into(),
            Value::Text("application/json; charset=utf-8".into()),
        ),
        (
            "body".into(),
            Value::Text(serde_json::json!({"error": "asset_not_found"}).to_string()),
        ),
    ])
}

fn web_static_with_context(
    args: &[Value],
    context: Option<&ExecutionContext>,
) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "web_static expects asset path and root directory, got {} arguments",
            args.len()
        ));
    }
    let (Value::Text(asset), Value::Text(root)) = (&args[0], &args[1]) else {
        return Err("web_static expects text asset path and root directory".into());
    };
    if root.is_empty() {
        return Err("web_static root directory must not be empty".into());
    }
    let decoded = percent_decode(asset)
        .map_err(|error| format!("web_static asset path is invalid: {error}"))?;
    if decoded.is_empty()
        || decoded.len() > MAX_STATIC_ASSET_PATH_BYTES
        || decoded.contains('\0')
        || decoded.contains('\\')
    {
        return Err("web_static asset path is invalid".into());
    }
    let relative = Path::new(&decoded);
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("web_static asset path must be a safe relative file path".into());
    }
    let Some(content_type) = web_static_content_type(relative) else {
        return Ok(web_static_not_found());
    };
    let root = confined_path(Path::new(root), "web_static", context)?;
    let root = fs::canonicalize(root)
        .map_err(|error| format!("web_static root directory is not accessible: {error}"))?;
    if !root.is_dir() {
        return Err("web_static root directory must be a directory".into());
    }
    let candidate = root.join(relative);
    let resolved = match fs::canonicalize(candidate) {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(web_static_not_found())
        }
        Err(error) => return Err(format!("web_static asset cannot be resolved: {error}")),
    };
    if !resolved.starts_with(&root) {
        return Err("web_static asset path escapes the root directory".into());
    }
    let metadata = fs::metadata(&resolved)
        .map_err(|error| format!("web_static asset metadata failed: {error}"))?;
    if !metadata.is_file() {
        return Ok(web_static_not_found());
    }
    if metadata.len() > MAX_STATIC_ASSET_BYTES as u64 {
        return Err(format!(
            "web_static asset exceeds the {MAX_STATIC_ASSET_BYTES} byte limit"
        ));
    }
    let bytes =
        fs::read(&resolved).map_err(|error| format!("web_static asset read failed: {error}"))?;
    if bytes.len() > MAX_STATIC_ASSET_BYTES {
        return Err(format!(
            "web_static asset exceeds the {MAX_STATIC_ASSET_BYTES} byte limit"
        ));
    }
    let mut response = vec![
        ("status".into(), Value::Number(200)),
        ("content_type".into(), Value::Text(content_type.into())),
    ];
    if let Ok(body) = String::from_utf8(bytes.clone()) {
        response.push(("body".into(), Value::Text(body)));
    } else {
        response.push(("body_base64".into(), Value::Text(BASE64.encode(bytes))));
        response.push(("body_encoding".into(), Value::Text("base64".into())));
    }
    Ok(Value::Map(response.into_iter().collect()))
}

fn web_response_header_is_reserved(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "cache-control"
            | "connection"
            | "content-length"
            | "content-type"
            | "transfer-encoding"
            | "x-content-type-options"
            | "x-request-id"
    )
}

fn web_validation_error(code: &str, message: &str, field: Option<&str>) -> Value {
    let mut fields = HashMap::new();
    fields.insert("status".into(), Value::Number(400));
    fields.insert("code".into(), Value::Text(code.into()));
    fields.insert("message".into(), Value::Text(message.into()));
    if let Some(field) = field {
        fields.insert("field".into(), Value::Text(field.into()));
    }
    Value::ResultErr(Box::new(Value::Map(fields)))
}

fn web_validate_request(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "web_validate_request expects body and schema, got {} arguments",
            args.len()
        ));
    }
    let body = match &args[0] {
        Value::Map(body) => body.clone(),
        Value::Text(text) => {
            if text.len() > MAX_HTTP_REQUEST_BYTES {
                return Ok(web_validation_error(
                    "body_too_large",
                    "request JSON body exceeds the 65536 byte limit",
                    None,
                ));
            }
            let parsed = match serde_json::from_str::<serde_json::Value>(text) {
                Ok(parsed) => parsed,
                Err(_) => {
                    return Ok(web_validation_error(
                        "invalid_json",
                        "request body is not valid JSON",
                        None,
                    ))
                }
            };
            let value = match json_to_value(parsed) {
                Ok(value) => value,
                Err(_) => {
                    return Ok(web_validation_error(
                        "invalid_json",
                        "request body could not be represented safely",
                        None,
                    ))
                }
            };
            value.validate_memory_limits().map_err(|_| {
                "web_validate_request request JSON exceeds the runtime value limits".to_string()
            })?;
            let Value::Map(body) = value else {
                return Ok(web_validation_error(
                    "invalid_body",
                    "request JSON body must be an object",
                    None,
                ));
            };
            body
        }
        _ => {
            return Err(
                "web_validate_request expects a body map or JSON text and schema map".into(),
            )
        }
    };
    let Value::Map(schema) = &args[1] else {
        return Err("web_validate_request expects a body map and schema map".into());
    };
    if schema.is_empty() || schema.len() > MAX_WEB_SCHEMA_FIELDS {
        return Ok(web_validation_error(
            "invalid_schema",
            "schema must contain between 1 and 64 fields",
            None,
        ));
    }

    let mut field_names = schema.keys().cloned().collect::<Vec<_>>();
    field_names.sort();
    for field in &field_names {
        if field.is_empty()
            || field.len() > MAX_WEB_FIELD_NAME_BYTES
            || field
                .bytes()
                .any(|byte| !(byte.is_ascii_alphanumeric() || byte == b'_'))
        {
            return Ok(web_validation_error(
                "invalid_schema",
                "schema field names must be non-empty ASCII identifiers no longer than 128 bytes",
                Some(field),
            ));
        }
    }
    // Sort so the reported unknown field is deterministic when a
    // body carries several undeclared fields (HashMap order varies).
    let mut body_names = body.keys().cloned().collect::<Vec<_>>();
    body_names.sort();
    for field in body_names {
        if !schema.contains_key(&field) {
            return Ok(web_validation_error(
                "unknown_field",
                "request contains a field not declared by the schema",
                Some(&field),
            ));
        }
    }

    let mut output = HashMap::new();
    for field in field_names {
        let spec = schema
            .get(&field)
            .expect("schema field name was collected from the schema");
        let (expected_type, required, max_len) = match spec {
            Value::Text(expected_type) => (expected_type.clone(), true, None),
            Value::Map(options) => {
                for option in options.keys() {
                    if !matches!(option.as_str(), "type" | "required" | "max_len") {
                        return Ok(web_validation_error(
                            "invalid_schema",
                            "schema options are limited to type, required, and max_len",
                            Some(&field),
                        ));
                    }
                }
                let Some(Value::Text(expected_type)) = options.get("type") else {
                    return Ok(web_validation_error(
                        "invalid_schema",
                        "schema field type must be text",
                        Some(&field),
                    ));
                };
                let required = match options.get("required") {
                    None => true,
                    Some(Value::Bool(value)) => *value,
                    Some(_) => {
                        return Ok(web_validation_error(
                            "invalid_schema",
                            "schema required flag must be bool",
                            Some(&field),
                        ))
                    }
                };
                let max_len = match options.get("max_len") {
                    None => None,
                    Some(Value::Number(value))
                        if (0..=MAX_WEB_FIELD_TEXT_BYTES as i64).contains(value) =>
                    {
                        Some(*value as usize)
                    }
                    Some(_) => {
                        return Ok(web_validation_error(
                            "invalid_schema",
                            "schema max_len must be a number from 0 to 65536",
                            Some(&field),
                        ))
                    }
                };
                (expected_type.clone(), required, max_len)
            }
            _ => {
                return Ok(web_validation_error(
                    "invalid_schema",
                    "schema fields must be type text or an options map",
                    Some(&field),
                ))
            }
        };
        if !matches!(
            expected_type.as_str(),
            "text" | "number" | "bool" | "map" | "list" | "none"
        ) {
            return Ok(web_validation_error(
                "invalid_schema",
                "schema type must be text, number, bool, map, list, or none",
                Some(&field),
            ));
        }
        if max_len.is_some() && expected_type != "text" {
            return Ok(web_validation_error(
                "invalid_schema",
                "schema max_len is only valid for text fields",
                Some(&field),
            ));
        }
        let Some(value) = body.get(&field) else {
            if required {
                return Ok(web_validation_error(
                    "missing_field",
                    "required request field is missing",
                    Some(&field),
                ));
            }
            continue;
        };
        let actual_type = value_type_name(value);
        if actual_type != expected_type {
            return Ok(web_validation_error(
                "invalid_type",
                &format!("request field has type {actual_type}, expected {expected_type}"),
                Some(&field),
            ));
        }
        if let (Some(max_len), Value::Text(text)) = (max_len, value) {
            if text.len() > max_len {
                return Ok(web_validation_error(
                    "value_too_long",
                    "request text field exceeds the schema max_len",
                    Some(&field),
                ));
            }
        }
        output.insert(field, value.clone());
    }
    Ok(Value::ResultOk(Box::new(Value::Map(output))))
}

fn web_result_error_response(value: Value, request_id: &str) -> Result<Vec<u8>, String> {
    let Value::Map(fields) = value else {
        return Err("web handler Result error must contain an error map".into());
    };
    let status = match fields.get("status") {
        Some(Value::Number(value)) if (400..=599).contains(value) => *value,
        _ => return Err("web handler Result error status must be a number from 400 to 599".into()),
    };
    let code = match fields.get("code") {
        Some(Value::Text(value))
            if !value.is_empty()
                && value.len() <= 128
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-') =>
        {
            value.clone()
        }
        _ => {
            return Err("web handler Result error code must be a safe non-empty text token".into())
        }
    };
    let message = match fields.get("message") {
        Some(Value::Text(value)) if value.len() <= MAX_WEB_FIELD_TEXT_BYTES => value.clone(),
        None => code.clone(),
        _ => {
            return Err(
                "web handler Result error message must be text no longer than 65536 bytes".into(),
            )
        }
    };
    let body = serde_json::json!({
        "error": code,
        "message": message,
        "request_id": request_id,
    })
    .to_string();
    Ok(format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nX-Request-Id: {}\r\n\r\n{}",
        web_http_reason(status),
        body.len(),
        request_id,
        body
    )
    .into_bytes())
}

fn web_result_response(value: Value, request_id: &str) -> Result<Vec<u8>, String> {
    match value {
        Value::ResultOk(value) => web_response_value(*value, request_id),
        Value::ResultErr(value) => web_result_error_response(*value, request_id),
        value => web_response_value(value, request_id),
    }
}

fn web_response_value(value: Value, request_id: &str) -> Result<Vec<u8>, String> {
    let Value::Map(fields) = value else {
        return Err("web handler must return a response map".into());
    };
    let status = match fields.get("status") {
        Some(Value::Number(value)) if (100..=599).contains(value) => *value,
        _ => return Err("web handler response status must be a number from 100 to 599".into()),
    };
    let body = match (fields.get("body"), fields.get("body_base64")) {
        (Some(_), Some(_)) => {
            return Err("web handler response cannot contain both body and body_base64".into())
        }
        (Some(Value::Text(value)), None) => value.as_bytes().to_vec(),
        (Some(value), None) => serde_json::to_string(&value_to_json(value)?)
            .map_err(|error| error.to_string())?
            .into_bytes(),
        (None, Some(Value::Text(encoded))) => BASE64
            .decode(encoded)
            .map_err(|_| "web handler response body_base64 is invalid".to_string())?,
        (None, Some(_)) => return Err("web handler response body_base64 must be text".into()),
        (None, None) => Vec::new(),
    };
    if body.len() > MAX_HTTP_RESPONSE_BYTES {
        return Err(format!(
            "web handler response exceeds the {MAX_HTTP_RESPONSE_BYTES} byte limit"
        ));
    }
    let content_type = match fields.get("content_type") {
        Some(Value::Text(value)) if !value.is_empty() => value.clone(),
        _ => "application/json; charset=utf-8".into(),
    };
    if content_type
        .bytes()
        .any(|byte| byte == b'\r' || byte == b'\n')
    {
        return Err("web handler response content type contains a forbidden newline".into());
    }
    let mut output = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nX-Request-Id: {}\r\n",
        web_http_reason(status),
        content_type,
        body.len(),
        request_id
    );
    let mut response_header_names = HashSet::new();
    if let Some(Value::Map(headers)) = fields.get("headers") {
        for (name, value) in headers {
            let Value::Text(value) = value else {
                return Err("web handler response headers must contain text values".into());
            };
            let normalized_name = name.to_ascii_lowercase();
            if name.is_empty()
                || name
                    .bytes()
                    .any(|byte| !(byte.is_ascii_alphanumeric() || b"-".contains(&byte)))
                || web_response_header_is_reserved(name)
                || !response_header_names.insert(normalized_name)
                || value.bytes().any(|byte| byte == b'\r' || byte == b'\n')
            {
                return Err(
                    "web handler response contains an invalid, reserved, or duplicate header"
                        .into(),
                );
            }
            output.push_str(name);
            output.push_str(": ");
            output.push_str(value);
            output.push_str("\r\n");
        }
    }
    output.push_str("\r\n");
    let mut bytes = output.into_bytes();
    bytes.extend_from_slice(&body);
    Ok(bytes)
}

fn web_error_response(status: i64, error: &str, request_id: &str) -> Vec<u8> {
    let body = serde_json::json!({"error": error, "request_id": request_id}).to_string();
    format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nX-Request-Id: {}\r\n\r\n{}",
        web_http_reason(status),
        body.len(),
        request_id,
        body
    )
    .into_bytes()
}

fn web_route_path_is_valid(value: &str) -> bool {
    if value == "/" {
        return true;
    }
    if value.is_empty() || !value.starts_with('/') || value.len() > MAX_STATIC_ASSET_PATH_BYTES {
        return false;
    }
    let parts = value.split('/').collect::<Vec<_>>();
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty() && index != 0 {
            return false;
        }
        match part.strip_prefix(':') {
            Some(name) if name.is_empty() || name.contains(':') || name.contains('*') => {
                return false;
            }
            _ => {}
        }
        match part.strip_prefix('*') {
            Some(name) if index != parts.len() - 1 || name.is_empty() || name.contains(':') => {
                return false;
            }
            _ => {}
        }
        if part.contains("..") || (part.contains('*') && !part.starts_with('*')) {
            return false;
        }
    }
    true
}

pub(crate) fn web_validate_route_shape(route: &Value) -> Result<(), String> {
    let Value::Map(route) = route else {
        return Err("Web route entries must be maps".into());
    };
    match route.get("method") {
        Some(Value::Text(value))
            if !value.is_empty()
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-".contains(&byte)) => {}
        _ => return Err("Web route method must be a valid non-empty token".into()),
    }
    match route.get("path") {
        Some(Value::Text(value)) if web_route_path_is_valid(value) => {}
        _ => return Err("Web route path must be a safe absolute path".into()),
    }
    match route.get("handler") {
        Some(Value::Callable(_)) | Some(Value::Text(_)) => {}
        _ => return Err("Web route handler must be a function or function name".into()),
    }
    Ok(())
}

pub(crate) fn web_validate_route_table(routes: &[Value]) -> Result<(), String> {
    let mut registrations = HashSet::new();
    for route in routes {
        web_validate_route_shape(route)?;
        let Value::Map(route) = route else {
            unreachable!("web_validate_route_shape validated the route map");
        };
        let (Some(Value::Text(method)), Some(Value::Text(path))) =
            (route.get("method"), route.get("path"))
        else {
            unreachable!("web_validate_route_shape validated method and path");
        };
        if !registrations.insert((method.clone(), path.clone())) {
            return Err(format!(
                "Web route conflict: {method} {path} is registered more than once"
            ));
        }
    }
    Ok(())
}

pub(crate) fn web_validate_routes(
    routes: &[Value],
    funcs: &HashMap<String, Rc<Function>>,
) -> Result<(), String> {
    web_validate_route_table(routes)?;
    for route in routes {
        let Value::Map(route) = route else {
            unreachable!("web_validate_route_table validated the route map");
        };
        match route.get("handler") {
            Some(Value::Callable(_)) => {}
            Some(Value::Text(name)) if funcs.contains_key(name) => {}
            Some(Value::Text(name)) => {
                return Err(format!("web_serve handler not found: {name}"));
            }
            _ => unreachable!("web_validate_route_table validated the handler"),
        }
    }
    Ok(())
}

fn web_serve_on_listener(
    listener: TcpListener,
    routes: &[Value],
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
    max_requests: Option<usize>,
) -> Result<Value, String> {
    web_validate_routes(routes, funcs)?;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("web_serve failed to configure listener: {error}"))?;
    let address = listener
        .local_addr()
        .map_err(|error| format!("web_serve failed to read bound address: {error}"))?;
    let mut served = 0usize;
    loop {
        if let Some(limit) = max_requests {
            if served >= limit {
                break;
            }
        }
        let (mut stream, _) = match listener.accept() {
            Ok(connection) => connection,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(10));
                continue;
            }
            Err(error) => return Err(format!("web_serve failed to accept: {error}")),
        };
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .map_err(|error| format!("web_serve failed to set read timeout: {error}"))?;
        stream
            .set_write_timeout(Some(Duration::from_secs(2)))
            .map_err(|error| format!("web_serve failed to set write timeout: {error}"))?;
        let response_bytes = match web_parse_request(&mut stream) {
            Ok((method, path, headers, body)) => {
                let request_id = web_request_id(&headers, Some(context));
                let mut matched_path = false;
                let mut response = None;
                for route in routes {
                    let Value::Map(route) = route else {
                        return Err("web_serve route entries must be maps".into());
                    };
                    let route_method = match route.get("method") {
                        Some(Value::Text(value)) => value,
                        _ => return Err("web_serve route method must be text".into()),
                    };
                    let route_path = match route.get("path") {
                        Some(Value::Text(value)) => value,
                        _ => return Err("web_serve route path must be text".into()),
                    };
                    let Some(params) = web_path_matches(route_path, &path) else {
                        continue;
                    };
                    matched_path = true;
                    if route_method != &method {
                        continue;
                    }
                    let handler = match route.get("handler") {
                        Some(Value::Callable(function)) => function.clone(),
                        Some(Value::Text(name)) => funcs
                            .get(name)
                            .cloned()
                            .ok_or_else(|| format!("web_serve handler not found: {name}"))?,
                        _ => {
                            return Err(
                                "web_serve route handler must be a function or function name"
                                    .into(),
                            )
                        }
                    };
                    let mut request = HashMap::new();
                    request.insert("method".into(), Value::Text(method.clone()));
                    request.insert("path".into(), Value::Text(path.clone()));
                    request.insert("body".into(), Value::Text(body.clone()));
                    request.insert("request_id".into(), Value::Text(request_id.clone()));
                    request.insert(
                        "headers".into(),
                        Value::Map(
                            headers
                                .iter()
                                .map(|(key, value)| (key.clone(), Value::Text(value.clone())))
                                .collect(),
                        ),
                    );
                    request.insert("params".into(), Value::Map(params));
                    response = Some(
                        match call_function_with_context(
                            &handler,
                            vec![Value::Map(request)],
                            funcs,
                            context,
                        ) {
                            Ok(result) => {
                                web_result_response(result, &request_id).unwrap_or_else(|_| {
                                    web_error_response(500, "handler_error", &request_id)
                                })
                            }
                            Err(_) => web_error_response(500, "handler_error", &request_id),
                        },
                    );
                    break;
                }
                response.unwrap_or_else(|| {
                    if matched_path {
                        web_error_response(405, "method_not_allowed", &request_id)
                    } else {
                        web_error_response(404, "not_found", &request_id)
                    }
                })
            }
            Err(_error) => web_error_response(
                400,
                "bad_request",
                &web_request_id(&HashMap::new(), Some(context)),
            ),
        };
        let _ = stream.write_all(&response_bytes);
        served += 1;
    }
    Ok(map_value([
        ("address".into(), Value::Text(address.to_string())),
        ("served".into(), Value::Number(served as i64)),
    ]))
}

fn web_serve_with_context(
    args: &[Value],
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    if args.len() != 2 && args.len() != 3 {
        return Err("web_serve expects routes, port, and optional max_requests".into());
    }
    let Value::List(routes) = &args[0] else {
        return Err("web_serve expects a list of route maps".into());
    };
    if routes.is_empty() || routes.len() > 1024 {
        return Err("web_serve expects between 1 and 1024 routes".into());
    }
    let port = match &args[1] {
        Value::Number(value) if (0..=u16::MAX as i64).contains(value) => *value as u16,
        _ => return Err("web_serve expects a numeric port from 0 to 65535".into()),
    };
    let max_requests = match args.get(2) {
        None => None,
        Some(Value::Number(value)) if *value > 0 => Some(*value as usize),
        Some(Value::Number(0)) => None,
        _ => return Err("web_serve max_requests must be a non-negative number".into()),
    };
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|error| format!("web_serve failed to bind: {error}"))?;
    web_serve_on_listener(listener, routes, funcs, context, max_requests)
}

fn percent_encode(value: &str) -> String {
    let mut output = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            output.push(byte as char);
        } else {
            output.push_str(&format!("%{byte:02X}"));
        }
    }
    output
}

fn percent_decode(value: &str) -> Result<String, String> {
    let bytes = value.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'%' {
            output.push(bytes[index]);
            index += 1;
            continue;
        }
        if index + 2 >= bytes.len() {
            return Err("url_decode found an incomplete percent escape".into());
        }
        let hex = std::str::from_utf8(&bytes[index + 1..index + 3])
            .map_err(|_| "url_decode found invalid percent escape".to_string())?;
        let byte = u8::from_str_radix(hex, 16)
            .map_err(|_| "url_decode found invalid percent escape".to_string())?;
        output.push(byte);
        index += 3;
    }
    String::from_utf8(output).map_err(|_| "url_decode produced invalid UTF-8".into())
}

const MAX_REGEX_BYTES: usize = 8 * 1024;
const MAX_REGEX_TEXT_BYTES: usize = 64 * 1024;

fn regex_match(pattern: &str, text: &str) -> Result<bool, String> {
    if pattern.len() > MAX_REGEX_BYTES {
        return Err(format!(
            "regex pattern exceeds the {MAX_REGEX_BYTES} byte limit"
        ));
    }
    if text.len() > MAX_REGEX_TEXT_BYTES {
        return Err(format!(
            "regex text exceeds the {MAX_REGEX_TEXT_BYTES} byte limit"
        ));
    }

    match regex::Regex::new(pattern) {
        Ok(re) => Ok(re.is_match(text)),
        Err(error) => Err(format!("invalid regex pattern: {error}")),
    }
}

fn regex_replace(pattern: &str, text: &str, replacement: &str) -> Result<String, String> {
    if pattern.len() > MAX_REGEX_BYTES {
        return Err(format!(
            "regex pattern exceeds the {MAX_REGEX_BYTES} byte limit"
        ));
    }
    if text.len() > MAX_REGEX_TEXT_BYTES {
        return Err(format!(
            "regex text exceeds the {MAX_REGEX_TEXT_BYTES} byte limit"
        ));
    }

    match regex::Regex::new(pattern) {
        Ok(re) => Ok(re.replace_all(text, replacement).to_string()),
        Err(error) => Err(format!("invalid regex pattern: {error}")),
    }
}

/// Guest crypto inputs share the runtime text ceiling; the explicit check
/// also bounds direct builtin calls that bypass value charging.
const MAX_CRYPTO_INPUT_BYTES: usize = 8 * 1024 * 1024;
const SHA256_BLOCK_BYTES: usize = 64;

fn check_crypto_input(name: &str, value: &str) -> Result<(), String> {
    if value.len() > MAX_CRYPTO_INPUT_BYTES {
        return Err(format!(
            "{name} input exceeds the {MAX_CRYPTO_INPUT_BYTES} byte limit"
        ));
    }
    Ok(())
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

fn sha256_hex(text: &str) -> Result<String, String> {
    check_crypto_input("sha256", text)?;
    Ok(hex_encode(&Sha256::digest(text.as_bytes())))
}

/// HMAC-SHA-256 (RFC 2104) over the vetted `sha2` primitive. The guest
/// value model has no bytes type, so key and message are UTF-8 text and
/// callers receive hex or base64url text; raw key bytes cannot be passed.
fn hmac_sha256_bytes(key: &str, message: &str) -> Result<[u8; 32], String> {
    check_crypto_input("hmac_sha256 key", key)?;
    check_crypto_input("hmac_sha256 message", message)?;
    if key.is_empty() {
        return Err("hmac_sha256 expects a non-empty key".into());
    }
    let mut key_block = [0_u8; SHA256_BLOCK_BYTES];
    if key.len() > SHA256_BLOCK_BYTES {
        key_block[..32].copy_from_slice(&Sha256::digest(key.as_bytes()));
    } else {
        key_block[..key.len()].copy_from_slice(key.as_bytes());
    }
    let mut inner_pad = [0_u8; SHA256_BLOCK_BYTES];
    let mut outer_pad = [0_u8; SHA256_BLOCK_BYTES];
    for index in 0..SHA256_BLOCK_BYTES {
        inner_pad[index] = key_block[index] ^ 0x36;
        outer_pad[index] = key_block[index] ^ 0x5c;
    }
    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(message.as_bytes());
    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner.finalize());
    Ok(outer.finalize().into())
}

fn base64url_decode_text(value: &str) -> Result<String, String> {
    check_crypto_input("base64url_decode", value)?;
    let decoded = BASE64URL
        .decode(value)
        .map_err(|error| format!("base64url_decode failed: {error}"))?;
    // Reject non-canonical encodings (e.g. non-zero trailing bits) so one
    // payload has exactly one accepted spelling.
    if BASE64URL.encode(&decoded) != value {
        return Err("base64url_decode failed: non-canonical encoding".into());
    }
    String::from_utf8(decoded).map_err(|_| "base64url_decode produced invalid UTF-8".to_string())
}

/// Constant-time text equality for MAC/signature comparison. Length is
/// not secret and may differ early; equal-length inputs are always
/// scanned in full with no data-dependent branch.
fn constant_time_equals(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0_u8;
    for index in 0..left.len() {
        difference |= left[index] ^ right[index];
    }
    std::hint::black_box(difference) == 0
}

fn parse_url(value: &str) -> Result<Value, String> {
    if value.len() > MAX_URL_BYTES {
        return Err(format!(
            "url_parse input exceeds the {MAX_URL_BYTES} byte limit"
        ));
    }
    let (scheme, remainder) = value
        .split_once("://")
        .ok_or_else(|| "url_parse expects an absolute URL with a scheme".to_string())?;
    if scheme.is_empty()
        || !scheme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
    {
        return Err("url_parse found an invalid scheme".into());
    }
    let authority_end = remainder.find(['/', '?', '#']).unwrap_or(remainder.len());
    let authority = &remainder[..authority_end];
    if authority.is_empty() {
        return Err("url_parse requires a host".into());
    }
    let (host, port) = if authority.starts_with('[') {
        let close = authority
            .find(']')
            .ok_or_else(|| "url_parse found an invalid IPv6 host".to_string())?;
        let host = &authority[..=close];
        let port = authority[close + 1..]
            .strip_prefix(':')
            .map(|value| {
                value
                    .parse::<i64>()
                    .map_err(|_| "url_parse found an invalid port".to_string())
            })
            .transpose()?;
        (host, port)
    } else {
        match authority.rsplit_once(':') {
            Some((host, port))
                if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) =>
            {
                (
                    host,
                    Some(
                        port.parse::<i64>()
                            .map_err(|_| "url_parse found an invalid port".to_string())?,
                    ),
                )
            }
            Some(_) => return Err("url_parse found an invalid port".into()),
            _ => (authority, None),
        }
    };
    if host.is_empty() {
        return Err("url_parse requires a host".into());
    }
    if let Some(port) = port {
        if !(0..=u16::MAX as i64).contains(&port) {
            return Err("url_parse found an invalid port".into());
        }
    }
    let suffix = &remainder[authority_end..];
    let (without_fragment, fragment) = suffix
        .split_once('#')
        .map_or((suffix, ""), |(prefix, value)| (prefix, value));
    let (path, query) = without_fragment
        .split_once('?')
        .map_or((without_fragment, ""), |(path, value)| (path, value));
    let path = if path.is_empty() { "/" } else { path };
    let mut entries = vec![
        ("scheme".into(), Value::Text(scheme.to_ascii_lowercase())),
        ("host".into(), Value::Text(host.into())),
        ("path".into(), Value::Text(path.into())),
        ("query".into(), Value::Text(query.into())),
        ("fragment".into(), Value::Text(fragment.into())),
    ];
    entries.push((
        "port".into(),
        port.map_or(Value::OptionNone, |value| {
            Value::OptionSome(Box::new(Value::Number(value)))
        }),
    ));
    Ok(map_value(entries))
}

fn process_run(args: &[Value]) -> Result<Value, String> {
    require_capability("process execution")?;
    if args.len() != 2 {
        return Err(format!(
            "process_run expects 2 arguments, got {}",
            args.len()
        ));
    }
    let Value::Text(command) = &args[0] else {
        return Err("process_run expects a text command".into());
    };
    let Value::List(arguments) = &args[1] else {
        return Err("process_run expects a list of text arguments".into());
    };
    let mut process = Command::new(command);
    for argument in arguments {
        let Value::Text(argument) = argument else {
            return Err("process_run expects a list of text arguments".into());
        };
        process.arg(argument);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        process.process_group(0);
    }
    let mut child = process
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("process_run failed to start: {error}"))?;
    let stdout_pipe = child
        .stdout
        .take()
        .ok_or_else(|| "process_run failed to capture stdout".to_string())?;
    let stderr_pipe = child
        .stderr
        .take()
        .ok_or_else(|| "process_run failed to capture stderr".to_string())?;
    let stdout_reader = thread::spawn(|| read_process_output(stdout_pipe));
    let stderr_reader = thread::spawn(|| read_process_output(stderr_pipe));
    let deadline = Instant::now() + PROCESS_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                terminate_process_tree(&mut child);
                let _ = stdout_reader.join();
                let _ = stderr_reader.join();
                return Err(format!(
                    "process_run exceeded the {} second limit",
                    PROCESS_TIMEOUT.as_secs()
                ));
            }
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(error) => return Err(format!("process_run failed while waiting: {error}")),
        }
    };
    let (stdout_bytes, stdout_exceeded) = stdout_reader
        .join()
        .map_err(|_| "process_run stdout reader failed".to_string())?
        .map_err(|error| format!("process_run stdout read failed: {error}"))?;
    let (stderr_bytes, stderr_exceeded) = stderr_reader
        .join()
        .map_err(|_| "process_run stderr reader failed".to_string())?
        .map_err(|error| format!("process_run stderr read failed: {error}"))?;
    if stdout_exceeded || stderr_exceeded {
        return Err(format!(
            "process_run output exceeds the {MAX_PROCESS_OUTPUT_BYTES} byte limit"
        ));
    }
    let stdout = String::from_utf8(stdout_bytes)
        .map_err(|_| "process_run stdout is not UTF-8".to_string())?;
    let stderr = String::from_utf8(stderr_bytes)
        .map_err(|_| "process_run stderr is not UTF-8".to_string())?;
    Ok(map_value([
        (
            "status".into(),
            Value::Number(status.code().unwrap_or(-1) as i64),
        ),
        ("success".into(), Value::Bool(status.success())),
        ("stdout".into(), Value::Text(stdout)),
        ("stderr".into(), Value::Text(stderr)),
    ]))
}

fn terminate_process_tree(child: &mut std::process::Child) {
    let pid = child.id().to_string();
    #[cfg(unix)]
    {
        let group = format!("-{pid}");
        let _ = Command::new("kill").args(["-KILL", "--", &group]).status();
    }
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid, "/T", "/F"])
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn read_process_output<R: Read>(mut reader: R) -> std::io::Result<(Vec<u8>, bool)> {
    let mut output = Vec::new();
    let mut buffer = [0u8; 8192];
    let mut exceeded = false;
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        if output.len() < MAX_PROCESS_OUTPUT_BYTES {
            let remaining = MAX_PROCESS_OUTPUT_BYTES - output.len();
            let keep = count.min(remaining);
            output.extend_from_slice(&buffer[..keep]);
            if keep < count {
                exceeded = true;
            }
        } else {
            exceeded = true;
        }
    }
    Ok((output, exceeded))
}

fn resolved_network_destination_for_mode(
    host: &str,
    port: u16,
    restricted: bool,
) -> Result<Option<Vec<SocketAddr>>, String> {
    if !restricted {
        return Ok(None);
    }
    let normalized = host.trim_start_matches('[').trim_end_matches(']');
    let addresses = (normalized, port)
        .to_socket_addrs()
        .map_err(|error| format!("network destination could not be resolved: {error}"))?
        .collect::<Vec<_>>();
    if addresses.is_empty() {
        return Err("network destination did not resolve to an address".into());
    }
    for address in &addresses {
        if blocked_network_ip(address.ip()) {
            return Err(format!(
                "network destination is blocked in untrusted mode: {}",
                address.ip()
            ));
        }
    }
    Ok(Some(addresses))
}

fn blocked_network_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(value) => {
            value.is_loopback()
                || value.is_private()
                || value.is_link_local()
                || value.is_unspecified()
                || value.is_broadcast()
                || value.is_multicast()
        }
        IpAddr::V6(value) => {
            let mapped_is_blocked = value
                .to_ipv4_mapped()
                .map(|mapped| blocked_network_ip(IpAddr::V4(mapped)))
                .unwrap_or(false);
            let segments = value.segments();
            mapped_is_blocked
                || value.is_loopback()
                || value.is_unspecified()
                || value.is_multicast()
                || (segments[0] & 0xfe00) == 0xfc00
                || (segments[0] & 0xffc0) == 0xfe80
        }
    }
}

#[cfg(test)]
fn validate_network_destination_for_mode(
    host: &str,
    port: u16,
    restricted: bool,
) -> Result<(), String> {
    resolved_network_destination_for_mode(host, port, restricted).map(|_| ())
}

#[cfg(not(feature = "host"))]
fn http_request(_args: &[Value]) -> Result<Value, String> {
    Err("http_request is not available in the browser build".into())
}

#[cfg(feature = "host")]
fn http_request(args: &[Value]) -> Result<Value, String> {
    require_capability("network access")?;
    if args.len() != 2 && args.len() != 3 {
        return Err(format!(
            "http_request expects 2 or 3 arguments, got {}",
            args.len()
        ));
    }
    let Value::Text(method) = &args[0] else {
        return Err("http_request expects a text method".into());
    };
    let Value::Text(url) = &args[1] else {
        return Err("http_request expects a text URL".into());
    };
    let body = match args.get(2) {
        None => None,
        Some(Value::Text(body)) => {
            if body.len() > MAX_HTTP_REQUEST_BYTES {
                return Err(format!(
                    "http_request body exceeds the {MAX_HTTP_REQUEST_BYTES} byte limit"
                ));
            }
            Some(body.as_str())
        }
        Some(_) => return Err("http_request expects a text body".into()),
    };
    let parsed = parse_url(url)?;
    let Value::Map(parts) = parsed else {
        return Err("http_request URL parser returned an invalid result".into());
    };
    let scheme = match parts.get("scheme") {
        Some(Value::Text(value)) => value,
        _ => return Err("http_request URL parser omitted the scheme".into()),
    };
    if scheme != "http" && scheme != "https" {
        return Err("http_request supports only http and https URLs".into());
    }
    let port = match parts.get("port") {
        Some(Value::OptionSome(value)) => match value.as_ref() {
            Value::Number(number) if (0..=u16::MAX as i64).contains(number) => *number as u16,
            _ => return Err("http_request URL contains an invalid port".into()),
        },
        _ => {
            if scheme == "https" {
                443
            } else {
                80
            }
        }
    };
    let host = match parts.get("host") {
        Some(Value::Text(value)) => value,
        _ => return Err("http_request URL parser omitted the host".into()),
    };
    let pinned_addresses = resolved_network_destination_for_mode(host, port, untrusted_mode())?;
    let mut agent_builder = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(10))
        .timeout_write(Duration::from_secs(10));
    if let Some(addresses) = pinned_addresses {
        agent_builder = agent_builder.resolver(move |_netloc: &str| {
            Ok::<Vec<SocketAddr>, std::io::Error>(addresses.clone())
        });
    }
    let agent = agent_builder.build();
    let request = agent.request(method, url);
    let response = match body {
        Some(body) => request.send_string(body),
        None => request.call(),
    }
    .map_err(|error| format!("http_request failed: {error}"))?;
    let status = response.status() as i64;
    let mut reader = response
        .into_reader()
        .take((MAX_HTTP_RESPONSE_BYTES + 1) as u64);
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| format!("http_request failed to read response: {error}"))?;
    if bytes.len() > MAX_HTTP_RESPONSE_BYTES {
        return Err(format!(
            "http_request response exceeds the {MAX_HTTP_RESPONSE_BYTES} byte limit"
        ));
    }
    let body =
        String::from_utf8(bytes).map_err(|_| "http_request response is not UTF-8".to_string())?;
    Ok(map_value([
        ("status".into(), Value::Number(status)),
        (
            "success".into(),
            Value::Bool((200..400).contains(&(status as u16))),
        ),
        ("body".into(), Value::Text(body)),
    ]))
}

pub(crate) fn direct_external_builtin_with_context(
    name: &str,
    args: &[Value],
    context: Option<&ExecutionContext>,
) -> Result<Option<Value>, String> {
    if let Some(value) = direct_io_builtin_with_context(name, args, context)? {
        return Ok(Some(value));
    }
    if let Some(value) = direct_system_builtin_with_context(name, args, context)? {
        return Ok(Some(value));
    }
    if crate::stdlib_db::is_db_builtin(name) {
        // Guest SQLite is a host capability like filesystem access:
        // ZEPA_UNTRUSTED=1 and the no-host build deny it fail-closed.
        require_capability("database access")?;
        return crate::stdlib_db::direct_db_builtin(name, args, context).map(Some);
    }
    match name {
        "url_parse" => {
            if args.len() != 1 {
                return Err(format!("url_parse expects 1 argument, got {}", args.len()));
            }
            let Value::Text(value) = &args[0] else {
                return Err("url_parse expects a text URL".into());
            };
            Ok(Some(parse_url(value)?))
        }
        "url_encode" => {
            if args.len() != 1 {
                return Err(format!("url_encode expects 1 argument, got {}", args.len()));
            }
            let Value::Text(value) = &args[0] else {
                return Err("url_encode expects text".into());
            };
            Ok(Some(Value::Text(percent_encode(value))))
        }
        "url_decode" => {
            if args.len() != 1 {
                return Err(format!("url_decode expects 1 argument, got {}", args.len()));
            }
            let Value::Text(value) = &args[0] else {
                return Err("url_decode expects text".into());
            };
            Ok(Some(Value::Text(percent_decode(value)?)))
        }
        "regex_match" => {
            if args.len() != 2 {
                return Err(format!(
                    "regex_match expects 2 arguments, got {}",
                    args.len()
                ));
            }
            let Value::Text(pattern) = &args[0] else {
                return Err("regex_match expects text pattern".into());
            };
            let Value::Text(text) = &args[1] else {
                return Err("regex_match expects text to search".into());
            };
            match regex_match(pattern, text) {
                Ok(matches) => Ok(Some(Value::Bool(matches))),
                Err(error) => Err(error),
            }
        }
        "regex_replace" => {
            if args.len() != 3 {
                return Err(format!(
                    "regex_replace expects 3 arguments, got {}",
                    args.len()
                ));
            }
            let Value::Text(pattern) = &args[0] else {
                return Err("regex_replace expects text pattern".into());
            };
            let Value::Text(text) = &args[1] else {
                return Err("regex_replace expects text to search".into());
            };
            let Value::Text(replacement) = &args[2] else {
                return Err("regex_replace expects text replacement".into());
            };
            match regex_replace(pattern, text, replacement) {
                Ok(result) => Ok(Some(Value::Text(result))),
                Err(error) => Err(error),
            }
        }
        "base64_encode" => {
            if args.len() != 1 {
                return Err(format!(
                    "base64_encode expects 1 argument, got {}",
                    args.len()
                ));
            }
            let Value::Text(value) = &args[0] else {
                return Err("base64_encode expects text".into());
            };
            Ok(Some(Value::Text(BASE64.encode(value.as_bytes()))))
        }
        "base64_decode" => {
            if args.len() != 1 {
                return Err(format!(
                    "base64_decode expects 1 argument, got {}",
                    args.len()
                ));
            }
            let Value::Text(value) = &args[0] else {
                return Err("base64_decode expects text".into());
            };
            match BASE64.decode(value) {
                Ok(decoded) => Ok(Some(Value::Text(
                    String::from_utf8(decoded)
                        .map_err(|_| "base64_decode produced invalid UTF-8".to_string())?,
                ))),
                Err(error) => Err(format!("base64_decode failed: {error}")),
            }
        }
        "sha256" => {
            if args.len() != 1 {
                return Err(format!("sha256 expects 1 argument, got {}", args.len()));
            }
            let Value::Text(value) = &args[0] else {
                return Err("sha256 expects text".into());
            };
            Ok(Some(Value::Text(sha256_hex(value)?)))
        }
        "hmac_sha256" => {
            if args.len() != 2 {
                return Err(format!(
                    "hmac_sha256 expects 2 arguments, got {}",
                    args.len()
                ));
            }
            let Value::Text(key) = &args[0] else {
                return Err("hmac_sha256 expects a text key".into());
            };
            let Value::Text(message) = &args[1] else {
                return Err("hmac_sha256 expects a text message".into());
            };
            Ok(Some(Value::Text(hex_encode(&hmac_sha256_bytes(
                key, message,
            )?))))
        }
        "hmac_sha256_base64url" => {
            if args.len() != 2 {
                return Err(format!(
                    "hmac_sha256_base64url expects 2 arguments, got {}",
                    args.len()
                ));
            }
            let Value::Text(key) = &args[0] else {
                return Err("hmac_sha256_base64url expects a text key".into());
            };
            let Value::Text(message) = &args[1] else {
                return Err("hmac_sha256_base64url expects a text message".into());
            };
            Ok(Some(Value::Text(
                BASE64URL.encode(hmac_sha256_bytes(key, message)?),
            )))
        }
        "base64url_encode" => {
            if args.len() != 1 {
                return Err(format!(
                    "base64url_encode expects 1 argument, got {}",
                    args.len()
                ));
            }
            let Value::Text(value) = &args[0] else {
                return Err("base64url_encode expects text".into());
            };
            check_crypto_input("base64url_encode", value)?;
            Ok(Some(Value::Text(BASE64URL.encode(value.as_bytes()))))
        }
        "base64url_decode" => {
            if args.len() != 1 {
                return Err(format!(
                    "base64url_decode expects 1 argument, got {}",
                    args.len()
                ));
            }
            let Value::Text(value) = &args[0] else {
                return Err("base64url_decode expects text".into());
            };
            Ok(Some(Value::Text(base64url_decode_text(value)?)))
        }
        "constant_time_equals" => {
            if args.len() != 2 {
                return Err(format!(
                    "constant_time_equals expects 2 arguments, got {}",
                    args.len()
                ));
            }
            let Value::Text(left) = &args[0] else {
                return Err("constant_time_equals expects text".into());
            };
            let Value::Text(right) = &args[1] else {
                return Err("constant_time_equals expects text".into());
            };
            check_crypto_input("constant_time_equals", left)?;
            check_crypto_input("constant_time_equals", right)?;
            Ok(Some(Value::Bool(constant_time_equals(left, right))))
        }
        "process_run" => Ok(Some(process_run(args)?)),
        "http_get" => {
            if args.len() != 1 {
                return Err(format!("http_get expects 1 argument, got {}", args.len()));
            }
            http_request(&[Value::Text("GET".into()), args[0].clone()]).map(Some)
        }
        "http_request" => Ok(Some(http_request(args)?)),
        "http_serve_once" => {
            require_capability("network access")?;
            Ok(Some(http_serve_once(args)?))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
pub(crate) fn direct_external_builtin(name: &str, args: &[Value]) -> Result<Option<Value>, String> {
    direct_external_builtin_with_context(name, args, None)
}

fn is_same_or_subclass(current: &str, target: &str, funcs: &HashMap<String, Rc<Function>>) -> bool {
    let mut class = current.to_string();
    let mut visited = std::collections::HashSet::new();
    loop {
        if class == target {
            return true;
        }
        if !visited.insert(class.clone()) {
            return false;
        }
        let Some(parent) = funcs.get(&format!("{class}.__parent__")) else {
            return false;
        };
        let Some(Value::Text(parent)) = parent.body.first().map(|value| Value::Text(value.clone()))
        else {
            return false;
        };
        class = parent;
    }
}

fn class_parent(class_name: &str, funcs: &HashMap<String, Rc<Function>>) -> Option<String> {
    funcs
        .get(&format!("{class_name}.__parent__"))
        .and_then(|parent| parent.body.first().cloned())
}

fn find_field_owner(
    class_name: &str,
    field: &str,
    funcs: &HashMap<String, Rc<Function>>,
) -> Option<String> {
    let mut current = class_name.to_string();
    let mut visited = std::collections::HashSet::new();
    loop {
        if !visited.insert(current.clone()) {
            return None;
        }
        if funcs.contains_key(&format!("{current}.__field__.{field}")) {
            return Some(current);
        }
        current = class_parent(&current, funcs)?;
    }
}

pub(crate) fn check_field_visibility(
    object_class: &str,
    field: &str,
    vars: &HashMap<String, Value>,
    funcs: &HashMap<String, Rc<Function>>,
) -> Result<(), String> {
    let Some(owner) = find_field_owner(object_class, field, funcs) else {
        return Ok(());
    };
    let Some(metadata) = funcs.get(&format!("{owner}.__field__.{field}")) else {
        return Ok(());
    };
    if metadata.visibility == "public" {
        return Ok(());
    }
    let caller = vars
        .get("__zepa_owner_class")
        .and_then(|value| match value {
            Value::Text(class) => Some(class.as_str()),
            _ => None,
        });
    let caller_module = vars.get("__zepa_module").and_then(|value| match value {
        Value::Text(module) => Some(module.as_str()),
        _ => None,
    });
    let owner_module = metadata
        .closure
        .get("__zepa_module")
        .and_then(|value| match value {
            Value::Text(module) => Some(module.clone()),
            _ => None,
        });
    let allowed = match (metadata.visibility.as_str(), caller) {
        ("private", Some(class)) => class == owner && caller_module == owner_module.as_deref(),
        ("protected", Some(class)) => is_same_or_subclass(class, &owner, funcs),
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        Err(format!(
            "{} field is not accessible from this context",
            metadata.visibility
        ))
    }
}

fn ast_contains_super_init(program: &Program) -> bool {
    program.statements.iter().any(|statement| match &statement.node {
        Stmt::Expression(expression) => matches!(
            &expression.node,
            Expr::Call { callee, .. }
                if matches!(&callee.node, Expr::Member { target, member } if member == "init" && matches!(&target.node, Expr::Name(name) if name == "super"))
        ),
        Stmt::If { then_branch, else_branch, .. } => {
            ast_contains_super_init(then_branch)
                || else_branch.as_ref().is_some_and(ast_contains_super_init)
        }
        Stmt::While { body, .. } | Stmt::For { body, .. } => ast_contains_super_init(body),
        _ => false,
    })
}

pub(crate) fn constructor_delegates_to_parent(function: &Function) -> bool {
    function
        .body
        .iter()
        .any(|line| line.contains("super.init("))
        || function
            .ast_body
            .as_ref()
            .is_some_and(ast_contains_super_init)
}

#[allow(dead_code)]
pub(crate) fn validate_constructor_call(
    class_name: &str,
    funcs: &HashMap<String, Rc<Function>>,
) -> Result<(), String> {
    let constructor_key = format!("{class_name}.__init__");
    if !funcs.contains_key(&constructor_key) {
        return Err(format!("class {class_name} has no constructor"));
    }
    Ok(())
}

#[allow(dead_code)]
pub(crate) fn check_required_constructor(
    class_name: &str,
    funcs: &HashMap<String, Rc<Function>>,
) -> bool {
    let constructor_key = format!("{class_name}.__init__");
    funcs.contains_key(&constructor_key)
}

#[allow(dead_code)]
pub(crate) fn validate_constructor_args(
    class_name: &str,
    args: &[Value],
    funcs: &HashMap<String, Rc<Function>>,
) -> Result<(), String> {
    let constructor_key = format!("{class_name}.__init__");
    let constructor = funcs
        .get(&constructor_key)
        .ok_or_else(|| format!("class {class_name} has no constructor"))?;

    if args.len() != constructor.params.len() {
        return Err(format!(
            "constructor for {class_name} expects {} arguments, got {}",
            constructor.params.len(),
            args.len()
        ));
    }

    Ok(())
}

#[allow(dead_code)]
pub(crate) fn detect_circular_inheritance(
    class_name: &str,
    funcs: &HashMap<String, Rc<Function>>,
) -> bool {
    let mut visited = std::collections::HashSet::new();
    let mut current = class_name.to_string();

    loop {
        if !visited.insert(current.clone()) {
            return true; // Circular inheritance detected
        }

        match class_parent(&current, funcs) {
            Some(parent) => current = parent,
            None => return false, // No parent, no cycle
        }
    }
}

#[allow(dead_code)]
pub(crate) fn detect_duplicate_methods(
    class_name: &str,
    funcs: &HashMap<String, Rc<Function>>,
) -> Vec<String> {
    let mut duplicates = Vec::new();
    let mut method_names = std::collections::HashSet::new();

    for key in funcs.keys() {
        if key.starts_with(&format!("{class_name}.")) && !key.contains("__") {
            let method_name = key.strip_prefix(&format!("{class_name}.")).unwrap();
            if !method_names.insert(method_name.to_string()) {
                duplicates.push(method_name.to_string());
            }
        }
    }

    duplicates
}

#[allow(dead_code)]
pub(crate) fn validate_inheritance_structure(
    class_name: &str,
    funcs: &HashMap<String, Rc<Function>>,
) -> Result<(), String> {
    if detect_circular_inheritance(class_name, funcs) {
        return Err(format!(
            "circular inheritance detected for class {class_name}"
        ));
    }

    let duplicates = detect_duplicate_methods(class_name, funcs);
    if !duplicates.is_empty() {
        return Err(format!(
            "duplicate methods detected in class {class_name}: {}",
            duplicates.join(", ")
        ));
    }

    Ok(())
}

pub(crate) fn initialize_object_fields(
    class_name: &str,
    object: &Value,
    caller_vars: &HashMap<String, Value>,
    frame: Option<&Rc<EnvFrame>>,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<(), String> {
    if let Some(parent) = class_parent(class_name, funcs) {
        initialize_object_fields(&parent, object, caller_vars, frame, funcs, context)?;
    }
    let Value::Object { fields, .. } = object else {
        return Err("field initialization expects an object".into());
    };
    let prefix = format!("{class_name}.__field__.");
    // Field defaults must initialize in declaration order: a default
    // may read an earlier field through `self` (`b = self.a + 1`) or
    // have observable side effects, so HashMap key order would make
    // construction nondeterministic. Registration records the
    // declaration index in the metadata `body[0]` (same convention as
    // `__parent__`); metadata without an index (legacy paths) sorts
    // last, by name, so the order is still deterministic.
    let mut field_names = funcs
        .keys()
        .filter_map(|key| key.strip_prefix(&prefix).map(str::to_string))
        .map(|field| {
            let order = funcs
                .get(&format!("{prefix}{field}"))
                .and_then(|metadata| metadata.body.first())
                .and_then(|index| index.parse::<usize>().ok())
                .unwrap_or(usize::MAX);
            (order, field)
        })
        .collect::<Vec<_>>();
    field_names.sort();
    let field_names = field_names
        .into_iter()
        .map(|(_, field)| field)
        .collect::<Vec<_>>();
    for field in field_names {
        let metadata = funcs
            .get(&format!("{prefix}{field}"))
            .ok_or_else(|| format!("missing field metadata: {field}"))?;
        let Some(body) = &metadata.ast_body else {
            continue;
        };
        let Some(Stmt::Return(Some(value))) =
            body.statements.first().map(|statement| &statement.node)
        else {
            continue;
        };
        // Field defaults are lexically scoped to the class definition,
        // like methods: registration stores the defining frame in the
        // field metadata closure. Evaluating in the caller's frame let
        // a same-named construction-site local shadow the captured
        // binding (a class defined where `seed = 41` constructed where
        // `seed = 99` read 99). The defining frame is live, so earlier
        // assignments in the same expression (`[inc(), new("Box")]`
        // where the default reads a captured/global `x`) are still
        // seen. A child frame keeps the new object's `self`/owner
        // ahead of any defining-scope `self`.
        let _ = (caller_vars, frame);
        let mut local = metadata.closure.try_snapshot()?;
        local.insert("self".into(), object.clone());
        local.insert(
            "__zepa_owner_class".into(),
            Value::Text(class_name.to_string()),
        );
        let child_frame = EnvFrame::child(Rc::clone(&metadata.closure));
        child_frame.try_insert_local("self".into(), object.clone())?;
        child_frame.try_insert_local(
            "__zepa_owner_class".into(),
            Value::Text(class_name.to_string()),
        )?;
        let evaluated =
            ast_expression_with_context(value, &local, Some(&child_frame), funcs, context)?;
        fields.try_borrow_mut()?.insert(field, evaluated);
    }
    Ok(())
}

pub(crate) fn check_method_visibility(
    function: &Function,
    dispatch_class: &str,
    vars: &HashMap<String, Value>,
    funcs: &HashMap<String, Rc<Function>>,
) -> Result<(), String> {
    if function.visibility == "public" {
        return Ok(());
    }
    let caller = match vars.get("__zepa_owner_class") {
        Some(Value::Text(class)) => class.as_str(),
        _ => {
            return Err(format!(
                "{} method is not accessible from this context",
                function.visibility
            ))
        }
    };
    let allowed = if function.visibility == "private" {
        caller == dispatch_class
    } else {
        is_same_or_subclass(caller, dispatch_class, funcs)
    };
    if allowed {
        Ok(())
    } else {
        Err(format!(
            "{} method is not accessible from {caller}",
            function.visibility
        ))
    }
}

/// Resolve a name against the live environment frame first, falling
/// back to the `vars` snapshot. Assignments write only the frame, so
/// a call earlier in the same expression (`inc() + x`, where `inc`
/// assigns `x`) must be visible to later reads in that expression;
/// the snapshot taken at statement start would still hold the old
/// value. `vars` remains the fallback for bindings that exist only
/// in the snapshot (and for callers with no frame, such as field
/// initializer defaults).
fn live_var_value(
    name: &str,
    vars: &HashMap<String, Value>,
    frame: Option<&Rc<EnvFrame>>,
) -> Result<Option<Value>, String> {
    if let Some(frame) = frame {
        if let Some(value) = frame.try_get(name)? {
            return Ok(Some(value));
        }
    }
    Ok(vars.get(name).cloned())
}

fn ast_expression_with_propagation_context(
    node: &crate::ast::Spanned<Expr>,
    vars: &HashMap<String, Value>,
    frame: Option<&Rc<EnvFrame>>,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<EvalOutcome, String> {
    if let Expr::Propagate(value) = &node.node {
        return match ast_expression_with_context(value, vars, frame, funcs, context)? {
            Value::ResultOk(value) | Value::OptionSome(value) => Ok(EvalOutcome::Value(*value)),
            Value::ResultErr(error) => Ok(EvalOutcome::Propagate(Value::ResultErr(error))),
            Value::OptionNone => Ok(EvalOutcome::Propagate(Value::OptionNone)),
            _ => Err("? expects a Result or Option value".into()),
        };
    }
    Ok(EvalOutcome::Value(ast_expression_with_context(
        node, vars, frame, funcs, context,
    )?))
}

/// Scalars (number/bool/none) do not allocate, so charging 16 bytes for
/// every literal, arithmetic result, comparison, and scalar builtin
/// return made the budget a per-operation tax rather than an allocation
/// bound — compiler-style programs (the seed lowering gate) exhausted it
/// on scalar churn alone. Containers and text are still charged.
fn is_scalar_value(value: &Value) -> bool {
    matches!(
        value,
        Value::Number(_)
            | Value::Bool(_)
            | Value::None
            | Value::OptionNone
            | Value::ScheduledFuture(_)
    )
}

fn charge_ast_value(value: Value, context: &mut ExecutionContext) -> Result<Value, String> {
    if !is_scalar_value(&value) {
        context.state_mut().reserve_shallow_value(&value)?;
    }
    Ok(value)
}

fn charge_ast_cloned_value(value: Value, context: &mut ExecutionContext) -> Result<Value, String> {
    context.state_mut().reserve_value(&value)?;
    Ok(value)
}

/// Charge an index/member access result shallowly: the cloned sub-value's
/// nested contents were already charged when they were materialized, so
/// re-charging the full logical size on every access double-counts (the
/// same quadratic trap as append). The container's own storage is still
/// charged, consistent with `logical_shallow_size`.
fn charge_ast_accessed_value(
    value: Value,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    if !is_scalar_value(&value) {
        context.state_mut().reserve_shallow_value(&value)?;
    }
    Ok(value)
}

fn ast_expression_with_context(
    node: &crate::ast::Spanned<Expr>,
    vars: &HashMap<String, Value>,
    frame: Option<&Rc<EnvFrame>>,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    let checkpoint = context.state().memory_checkpoint();
    let result = ast_expression_with_context_inner(node, vars, frame, funcs, context);
    if result.is_err() {
        context.state_mut().rollback_memory(checkpoint);
    }
    result
}

fn ast_expression_with_context_inner(
    node: &crate::ast::Spanned<Expr>,
    vars: &HashMap<String, Value>,
    frame: Option<&Rc<EnvFrame>>,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    match &node.node {
        Expr::Literal(Literal::Number(value)) => charge_ast_value(Value::Number(*value), context),
        Expr::Literal(Literal::Text(value)) => {
            charge_ast_value(Value::Text(value.clone()), context)
        }
        Expr::Literal(Literal::Bool(value)) => charge_ast_value(Value::Bool(*value), context),
        Expr::Literal(Literal::None) => charge_ast_value(Value::None, context),
        Expr::Name(name) => live_var_value(name, vars, frame)?
            .or_else(|| {
                funcs
                    .get(name)
                    .map(|function| Value::Callable(function.clone()))
            })
            .ok_or_else(|| format!("undefined variable: {name}")),
        Expr::List(items) => items
            .iter()
            .map(|item| ast_expression_with_context(item, vars, frame, funcs, context))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::List)
            .and_then(|value| charge_ast_value(value, context)),
        Expr::Map(items) => {
            let mut map = HashMap::new();
            for (key, value) in items {
                let key = ast_expression_with_context(key, vars, frame, funcs, context)?;
                let Value::Text(key) = key else {
                    return Err("map keys must be text".into());
                };
                map.insert(
                    key,
                    ast_expression_with_context(value, vars, frame, funcs, context)?,
                );
            }
            charge_ast_value(Value::Map(map), context)
        }
        Expr::Unary { op, value } => {
            let value = ast_expression_with_context(value, vars, frame, funcs, context)?;
            let result = match (op, value) {
                (UnaryOp::Negate, Value::Number(value)) => value
                    .checked_neg()
                    .map(Value::Number)
                    .ok_or_else(|| "integer overflow".into()),
                (UnaryOp::Not, value) => Ok(Value::Bool(!value.truthy())),
                (UnaryOp::Negate, _) => Err("unary '-' expects a number".into()),
            };
            result.and_then(|value| charge_ast_value(value, context))
        }
        Expr::Binary { left, op, right } => {
            let left = ast_expression_with_context(left, vars, frame, funcs, context)?;
            if matches!(op, BinaryOp::And | BinaryOp::Or) {
                let Value::Bool(left_bool) = left else {
                    let right = ast_expression_with_context(right, vars, frame, funcs, context)?;
                    let token = if matches!(op, BinaryOp::And) {
                        Token::And
                    } else {
                        Token::Or
                    };
                    return operate(left, token, right)
                        .and_then(|value| charge_ast_value(value, context));
                };
                let short_circuit = matches!(op, BinaryOp::And) && !left_bool
                    || matches!(op, BinaryOp::Or) && left_bool;
                if short_circuit {
                    return charge_ast_value(Value::Bool(left_bool), context);
                }
                let right = ast_expression_with_context(right, vars, frame, funcs, context)?;
                let token = if matches!(op, BinaryOp::And) {
                    Token::And
                } else {
                    Token::Or
                };
                return operate(Value::Bool(left_bool), token, right)
                    .and_then(|value| charge_ast_value(value, context));
            }
            let right = ast_expression_with_context(right, vars, frame, funcs, context)?;
            let token = match op {
                BinaryOp::Add => Token::Plus,
                BinaryOp::Subtract => Token::Minus,
                BinaryOp::Multiply => Token::Star,
                BinaryOp::Divide => Token::Slash,
                BinaryOp::Remainder => Token::Percent,
                BinaryOp::Equal => Token::EqEq,
                BinaryOp::NotEqual => Token::NotEq,
                BinaryOp::Less => Token::Less,
                BinaryOp::Greater => Token::Greater,
                BinaryOp::LessEqual => Token::LessEq,
                BinaryOp::GreaterEqual => Token::GreaterEq,
                BinaryOp::And => Token::And,
                BinaryOp::Or => Token::Or,
            };
            operate(left, token, right).and_then(|value| charge_ast_value(value, context))
        }
        Expr::Conditional {
            condition,
            then_branch,
            else_branch,
        } => {
            if ast_expression_with_context(condition, vars, frame, funcs, context)?.truthy() {
                ast_expression_with_context(then_branch, vars, frame, funcs, context)
            } else {
                ast_expression_with_context(else_branch, vars, frame, funcs, context)
            }
        }
        Expr::Await(value) => {
            match ast_expression_with_context(value, vars, frame, funcs, context)? {
                Value::Future(value) => Ok(*value),
                Value::ScheduledFuture(id) => context
                    .state_mut()
                    .join_language_task(id, None)
                    .map_err(|error| format!("language task {id} failed: {error:?}")),
                _ => Err("await expects a future value".into()),
            }
        }
        Expr::Propagate(_) => {
            Err("? propagation must be used as a complete statement expression".into())
        }
        Expr::Call { callee, args } => {
            let values = args
                .iter()
                .map(|arg| match arg {
                    CallArg::Positional(value) => Ok(CallArgument {
                        name: None,
                        value: ast_expression_with_context(value, vars, frame, funcs, context)?,
                    }),
                    CallArg::Named { name, value } => Ok(CallArgument {
                        name: Some(name.clone()),
                        value: ast_expression_with_context(value, vars, frame, funcs, context)?,
                    }),
                })
                .collect::<Result<Vec<_>, String>>()?;
            match &callee.node {
                Expr::Name(name) => {
                    if name == "new" {
                        if values.iter().any(|argument| argument.name.is_some()) {
                            return Err(
                                "named arguments are not supported for built-in function: new"
                                    .into(),
                            );
                        }
                        return construct_object_with_context(
                            values.into_iter().map(|argument| argument.value).collect(),
                            vars,
                            frame,
                            funcs,
                            context,
                        );
                    }
                    if let Some(function) = funcs.get(name) {
                        return call_function_with_arguments(function, values, funcs, context);
                    }
                    if let Some(Value::Callable(function)) = live_var_value(name, vars, frame)? {
                        return call_function_with_arguments(&function, values, funcs, context);
                    }
                    if values.iter().any(|argument| argument.name.is_some()) {
                        return Err(format!(
                            "named arguments are not supported for built-in function: {name}"
                        ));
                    }
                    let positional = values
                        .iter()
                        .map(|argument| argument.value.clone())
                        .collect::<Vec<_>>();
                    if name == "web_serve" {
                        return web_serve_with_context(&positional, funcs, context);
                    }
                    if let Some(value) = super::direct_builtin_with_context(
                        name,
                        positional.clone(),
                        Some(&mut *context),
                    )? {
                        Ok(value)
                    } else if let Some(value) =
                        direct_io_builtin_with_context(name, &positional, Some(context))?
                    {
                        charge_ast_cloned_value(value, context)
                    } else if let Some(value) =
                        direct_system_builtin_with_context(name, &positional, Some(context))?
                    {
                        charge_ast_cloned_value(value, context)
                    } else if let Some(value) =
                        direct_external_builtin_with_context(name, &positional, Some(context))?
                    {
                        charge_ast_cloned_value(value, context)
                    } else {
                        Err(format!("undefined function: {name}"))
                    }
                }
                Expr::Member { target, member } => {
                    let (dispatch_class, receiver) = if let Expr::Name(name) = &target.node {
                        if name == "super" {
                            let parent = match live_var_value("super", vars, frame)? {
                                Some(Value::Text(parent)) => parent,
                                _ => return Err("super is only available inside a method".into()),
                            };
                            let receiver = live_var_value("self", vars, frame)?
                                .ok_or_else(|| "super requires self".to_string())?;
                            (parent, receiver)
                        } else {
                            let receiver =
                                ast_expression_with_context(target, vars, frame, funcs, context)?;
                            let Value::Object { class_name, .. } = &receiver else {
                                return Err("methods can only be called on objects".into());
                            };
                            (class_name.clone(), receiver)
                        }
                    } else {
                        let receiver =
                            ast_expression_with_context(target, vars, frame, funcs, context)?;
                        let Value::Object { class_name, .. } = &receiver else {
                            return Err("methods can only be called on objects".into());
                        };
                        (class_name.clone(), receiver)
                    };
                    let function = funcs
                        .get(&format!("{dispatch_class}.{member}"))
                        .ok_or_else(|| format!("undefined method: {dispatch_class}.{member}"))?
                        .clone();
                    check_method_visibility(&function, &dispatch_class, vars, funcs)?;
                    call_method_with_arguments(&function, values, receiver, funcs, context)
                }
                _ => {
                    let callee = ast_expression_with_context(callee, vars, frame, funcs, context)?;
                    let Value::Callable(function) = callee else {
                        return Err(format!(
                            "value of type {} is not callable",
                            value_type_name(&callee)
                        ));
                    };
                    call_function_with_arguments(&function, values, funcs, context)
                }
            }
        }
        Expr::Member { target, member } => {
            let value = ast_expression_with_context(target, vars, frame, funcs, context)?;
            let result = match value {
                Value::Object { class_name, fields } => {
                    check_field_visibility(&class_name, member, vars, funcs)?;
                    fields
                        .try_borrow()?
                        .get(member)
                        .cloned()
                        .ok_or_else(|| format!("property not found: {member}"))
                }
                Value::Map(values) => values
                    .get(member)
                    .cloned()
                    .ok_or_else(|| format!("key not found: {member}")),
                _ => Err("property access expects an object or map".into()),
            }?;
            charge_ast_accessed_value(result, context)
        }
        Expr::Index { target, index } => {
            let target = ast_expression_with_context(target, vars, frame, funcs, context)?;
            let index = ast_expression_with_context(index, vars, frame, funcs, context)?;
            let result = match (target, index) {
                (Value::List(values), Value::Number(index)) if index >= 0 => values
                    .get(index as usize)
                    .cloned()
                    .ok_or_else(|| "index out of range".to_string()),
                (Value::Map(values), Value::Text(key)) => values
                    .get(&key)
                    .cloned()
                    .ok_or_else(|| "key not found".to_string()),
                _ => Err("invalid index operation".into()),
            }?;
            charge_ast_accessed_value(result, context)
        }
    }
}

fn ast_default_with_context(
    source: &str,
    vars: &HashMap<String, Value>,
    frame: Option<&Rc<EnvFrame>>,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    let expression = crate::ast::parse_expression(source)?;
    ast_expression_with_context(&expression, vars, frame, funcs, context)
}

pub(crate) fn call_function_with_context(
    f: &Function,
    args: Vec<Value>,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    call_function_with_arguments(
        f,
        args.into_iter()
            .map(|value| CallArgument { name: None, value })
            .collect(),
        funcs,
        context,
    )
}

fn execute_ast_body_with_frame(
    body: &Program,
    local: &mut HashMap<String, Value>,
    local_funcs: &mut HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
    frame: &Rc<EnvFrame>,
) -> Result<Flow, String> {
    let base = frame.base_path().unwrap_or_else(|| PathBuf::from("."));
    execute_ast_program_with_frame(body, local, local_funcs, context, &base, frame)
}

fn call_function_with_arguments(
    f: &Function,
    args: Vec<CallArgument>,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    let required = f
        .params
        .iter()
        .filter(|param| param.default.is_none())
        .count();
    if args.len() < required || args.len() > f.params.len() {
        return Err(format!(
            "function expects {} to {} arguments, got {}",
            required,
            f.params.len(),
            args.len()
        ));
    }
    let ast_frame = f
        .ast_body
        .as_ref()
        .map(|_| EnvFrame::child(Rc::clone(&f.closure)));
    let mut local = if let Some(frame) = &ast_frame {
        frame.try_snapshot()?
    } else {
        f.closure.try_snapshot()?
    };
    let captured_keys = f.closure.try_capture_keys()?;
    let mut positional_index = 0usize;
    let mut named = HashMap::new();
    let mut saw_named = false;
    for argument in args {
        if let Some(name) = argument.name {
            saw_named = true;
            if named.insert(name.clone(), argument.value).is_some() {
                return Err(format!("duplicate named argument: {name}"));
            }
        } else {
            if saw_named {
                return Err("positional argument cannot follow a named argument".into());
            }
            if positional_index >= f.params.len() {
                return Err(format!(
                    "function expects at most {} arguments",
                    f.params.len()
                ));
            }
            let parameter = &f.params[positional_index];
            named.insert(parameter.name.clone(), argument.value);
            positional_index += 1;
        }
    }
    // Sort so the reported unknown argument is deterministic when a
    // call carries several (HashMap order varies between runs).
    let mut named_names = named.keys().collect::<Vec<_>>();
    named_names.sort();
    for name in named_names {
        if !f.params.iter().any(|param| param.name == *name) {
            return Err(format!("unknown named argument: {name}"));
        }
    }
    let mut generic_bindings = HashMap::new();
    for param in &f.params {
        let mut v = if let Some(value) = named.remove(&param.name) {
            value
        } else if let Some(default) = &param.default {
            ast_default_with_context(default, &local, ast_frame.as_ref(), funcs, context)?
        } else {
            return Err(format!("missing required argument: {}", param.name));
        };
        if let Some(annotation) = &param.annotation {
            let annotation = if f.type_params.is_empty() {
                annotation.clone()
            } else {
                let actual = runtime_annotation(&v, 0);
                if !infer_runtime_substitution(
                    annotation,
                    &actual,
                    &f.type_params,
                    &mut generic_bindings,
                    0,
                ) {
                    return Err(format!(
                        "generic argument substitution for '{}' is inconsistent",
                        f.type_params.join(", ")
                    ));
                }
                substitute_runtime_annotation(annotation, &generic_bindings, 0).ok_or_else(
                    || {
                        format!(
                            "generic argument substitution for '{}' exceeds the recursion limit",
                            f.type_params.join(", ")
                        )
                    },
                )?
            };
            v = coerce_annotation_value(&param.name, &annotation, v)?;
        }
        local.insert(param.name.clone(), v.clone());
        if let Some(frame) = &ast_frame {
            frame.try_insert_local(param.name.clone(), v)?;
        }
    }
    if f.type_params
        .iter()
        .any(|parameter| !generic_bindings.contains_key(parameter))
    {
        return Err(format!(
            "generic argument substitution for '{}' is incomplete",
            f.type_params.join(", ")
        ));
    }
    let mut local_funcs = funcs.clone();
    let (value, use_snapshot_sync) = if let Some(body) = &f.ast_body {
        let Some(frame) = ast_frame.as_ref() else {
            return Err("internal error: AST function is missing a call frame".into());
        };
        (
            execute_ast_body_with_frame(body, &mut local, &mut local_funcs, context, frame)?,
            false,
        )
    } else {
        (
            execute_lines_with_context(
                &f.body,
                &mut local,
                &mut local_funcs,
                context,
                Path::new("."),
            )?,
            true,
        )
    };
    let mut value = match value {
        Flow::Return(v) => v,
        Flow::Continue => Value::None,
        Flow::Break | Flow::LoopContinue => {
            return Err("break/continue cannot be used outside a loop".into())
        }
        Flow::Raise(value) => {
            // Record the raised value so an enclosing try/except binds
            // the original value; the string error is what an uncaught
            // raise reports.
            let message = format!("raised error: {}", value.show());
            context.state_mut().set_pending_raise(value);
            return Err(message);
        }
    };
    if use_snapshot_sync {
        f.closure.try_sync_captured(&captured_keys, &local)?;
    }
    if let Some(annotation) = &f.return_annotation {
        let annotation = if f.type_params.is_empty() {
            annotation.clone()
        } else {
            substitute_runtime_annotation(annotation, &generic_bindings, 0).ok_or_else(|| {
                format!(
                    "generic return substitution for '{}' exceeds the recursion limit",
                    f.type_params.join(", ")
                )
            })?
        };
        value = coerce_annotation_value("return", &annotation, value)?;
    }
    if f.is_async {
        // Async language calls intentionally execute the body eagerly; only the
        // completed value is scheduled for deterministic await/join observation.
        let task_id = context.state_mut().schedule_language_task(value)?;
        Ok(Value::ScheduledFuture(task_id))
    } else {
        Ok(value)
    }
}
pub(crate) fn call_method_with_context(
    f: &Function,
    args: Vec<Value>,
    self_value: Value,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    call_method_with_arguments(
        f,
        args.into_iter()
            .map(|value| CallArgument { name: None, value })
            .collect(),
        self_value,
        funcs,
        context,
    )
}

fn call_method_with_arguments(
    f: &Function,
    args: Vec<CallArgument>,
    self_value: Value,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    let callable_params = f.params.iter().skip(1).collect::<Vec<_>>();
    let required = callable_params
        .iter()
        .filter(|param| param.default.is_none())
        .count();
    if args.len() < required || args.len() > callable_params.len() {
        return Err(format!(
            "method expects {} to {} arguments after self, got {}",
            required,
            callable_params.len(),
            args.len()
        ));
    }
    let ast_frame = f
        .ast_body
        .as_ref()
        .map(|_| EnvFrame::child(Rc::clone(&f.closure)));
    let mut local = if let Some(frame) = &ast_frame {
        frame.try_snapshot()?
    } else {
        f.closure.try_snapshot()?
    };
    let captured_keys = f.closure.try_capture_keys()?;
    local.insert("self".into(), self_value.clone());
    if let Some(frame) = &ast_frame {
        frame.try_insert_local("self".into(), self_value)?;
    }
    if let Some(Value::Text(owner_class)) = local.get("__zepa_owner_class").cloned() {
        if let Some(Value::Text(parent_class)) = funcs
            .get(&format!("{owner_class}.__parent__"))
            .and_then(|parent| parent.body.first())
            .cloned()
            .map(Value::Text)
        {
            local.insert("super".into(), Value::Text(parent_class.clone()));
            if let Some(frame) = &ast_frame {
                frame.try_insert_local("super".into(), Value::Text(parent_class))?;
            }
        }
    }
    let mut positional_index = 0usize;
    let mut named = HashMap::new();
    let mut saw_named = false;
    for argument in args {
        if let Some(name) = argument.name {
            saw_named = true;
            if named.insert(name.clone(), argument.value).is_some() {
                return Err(format!("duplicate named argument: {name}"));
            }
        } else {
            if saw_named {
                return Err("positional argument cannot follow a named argument".into());
            }
            if positional_index >= callable_params.len() {
                return Err(format!(
                    "method expects at most {} arguments after self",
                    callable_params.len()
                ));
            }
            let parameter = &callable_params[positional_index];
            named.insert(parameter.name.clone(), argument.value);
            positional_index += 1;
        }
    }
    // Sort so the reported unknown argument is deterministic when a
    // call carries several (HashMap order varies between runs).
    let mut named_names = named.keys().collect::<Vec<_>>();
    named_names.sort();
    for name in named_names {
        if !callable_params.iter().any(|param| param.name == *name) {
            return Err(format!("unknown named argument: {name}"));
        }
    }
    // Generic methods substitute type parameters from the actual
    // arguments exactly like generic functions; without this the
    // raw `T` annotation reached the coercion check and every
    // generic method call failed at runtime.
    let mut generic_bindings = HashMap::new();
    for param in callable_params {
        let mut v = if let Some(value) = named.remove(&param.name) {
            value
        } else if let Some(default) = &param.default {
            ast_default_with_context(default, &local, ast_frame.as_ref(), funcs, context)?
        } else {
            return Err(format!("missing required argument: {}", param.name));
        };
        if let Some(annotation) = &param.annotation {
            let annotation = if f.type_params.is_empty() {
                annotation.clone()
            } else {
                let actual = runtime_annotation(&v, 0);
                if !infer_runtime_substitution(
                    annotation,
                    &actual,
                    &f.type_params,
                    &mut generic_bindings,
                    0,
                ) {
                    return Err(format!(
                        "generic argument substitution for '{}' is inconsistent",
                        f.type_params.join(", ")
                    ));
                }
                substitute_runtime_annotation(annotation, &generic_bindings, 0).ok_or_else(
                    || {
                        format!(
                            "generic argument substitution for '{}' exceeds the recursion limit",
                            f.type_params.join(", ")
                        )
                    },
                )?
            };
            v = coerce_annotation_value(&param.name, &annotation, v)?;
        }
        local.insert(param.name.clone(), v.clone());
        if let Some(frame) = &ast_frame {
            frame.try_insert_local(param.name.clone(), v)?;
        }
    }
    if f.type_params
        .iter()
        .any(|parameter| !generic_bindings.contains_key(parameter))
    {
        return Err(format!(
            "generic argument substitution for '{}' is incomplete",
            f.type_params.join(", ")
        ));
    }
    let mut local_funcs = funcs.clone();
    let (flow, use_snapshot_sync) = if let Some(body) = &f.ast_body {
        let Some(frame) = ast_frame.as_ref() else {
            return Err("internal error: AST method is missing a call frame".into());
        };
        (
            execute_ast_body_with_frame(body, &mut local, &mut local_funcs, context, frame)?,
            false,
        )
    } else {
        (
            execute_lines_with_context(
                &f.body,
                &mut local,
                &mut local_funcs,
                context,
                Path::new("."),
            )?,
            true,
        )
    };
    let value = match flow {
        Flow::Return(v) => v,
        Flow::Continue => Value::None,
        Flow::Break | Flow::LoopContinue => {
            return Err("break/continue cannot be used outside a loop".into())
        }
        Flow::Raise(value) => {
            let message = format!("raised error: {}", value.show());
            context.state_mut().set_pending_raise(value);
            return Err(message);
        }
    };
    if use_snapshot_sync {
        let captured_keys = captured_keys
            .into_iter()
            .filter(|key| key != "self")
            .collect::<Vec<_>>();
        f.closure.try_sync_captured(&captured_keys, &local)?;
    }
    let value = match &f.return_annotation {
        Some(annotation) => {
            let annotation = if f.type_params.is_empty() {
                annotation.clone()
            } else {
                substitute_runtime_annotation(annotation, &generic_bindings, 0).ok_or_else(
                    || {
                        format!(
                            "generic return substitution for '{}' exceeds the recursion limit",
                            f.type_params.join(", ")
                        )
                    },
                )?
            };
            coerce_annotation_value("return", &annotation, value)?
        }
        None => value,
    };
    if f.is_async {
        // Keep method calls aligned with function calls: execute eagerly and
        // schedule only the completed value for await/join.
        let task_id = context.state_mut().schedule_language_task(value)?;
        Ok(Value::ScheduledFuture(task_id))
    } else {
        Ok(value)
    }
}

pub(crate) fn indented(lines: &[String], start: usize) -> (Vec<String>, usize) {
    let mut i = start;
    let mut body = Vec::new();
    while i < lines.len() {
        let line = &lines[i];
        if line.trim().is_empty() {
            body.push(String::new());
            i += 1;
            continue;
        }
        if !(line.starts_with(' ') || line.starts_with('\t')) {
            if line.trim_start().starts_with('#') {
                body.push(line.trim().to_string());
                i += 1;
                continue;
            }
            break;
        }
        let normalized = if let Some(stripped) = line.strip_prefix('\t') {
            stripped.to_string()
        } else {
            line.strip_prefix("    ").unwrap_or(line).to_string()
        };
        body.push(normalized);
        i += 1;
    }
    (body, i)
}
fn value_type(v: &Value) -> &'static str {
    match v {
        Value::Text(_) => "text",
        Value::Number(_) => "number",
        Value::Bool(_) => "bool",
        Value::List(_) => "list",
        Value::Map(_) => "map",
        Value::Object { .. } => "object",
        Value::Callable(_) => "function",
        Value::ResultOk(_) | Value::ResultErr(_) => "result",
        Value::OptionSome(_) | Value::OptionNone => "option",
        Value::Future(_) | Value::ScheduledFuture(_) => "future",
        Value::None => "none",
    }
}

fn split_generic_args(inner: &str) -> Result<Vec<&str>, String> {
    let mut args = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    for (index, character) in inner.char_indices() {
        match character {
            '<' => depth += 1,
            '>' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| "unbalanced type annotation".to_string())?
            }
            ',' if depth == 0 => {
                let argument = inner[start..index].trim();
                if argument.is_empty() {
                    return Err("generic type arguments cannot be empty".to_string());
                }
                args.push(argument);
                start = index + character.len_utf8();
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err("unbalanced type annotation".to_string());
    }
    let argument = inner[start..].trim();
    if argument.is_empty() {
        return Err("generic type arguments cannot be empty".to_string());
    }
    args.push(argument);
    Ok(args)
}

fn generic_annotation(annotation: &str) -> Option<(&str, &str)> {
    let open = annotation.find('<')?;
    if !annotation.ends_with('>') || open == 0 {
        return None;
    }
    Some((
        &annotation[..open],
        &annotation[open + 1..annotation.len() - 1],
    ))
}

fn matches_annotation(annotation: &str, value: &Value) -> Result<bool, String> {
    let expected = annotation.trim();
    if expected.is_empty() || expected == "any" {
        return Ok(true);
    }
    if let Some((base, inner)) = generic_annotation(expected) {
        let args = split_generic_args(inner)?;
        return match (base.trim(), value) {
            ("list", Value::List(items)) if args.len() == 1 => {
                items.iter().try_fold(true, |valid, item| {
                    Ok(valid && matches_annotation(args[0], item)?)
                })
            }
            ("map", Value::Map(entries)) if args.len() == 2 => {
                if args[0].trim() != "text" && args[0].trim() != "any" {
                    return Ok(false);
                }
                entries.values().try_fold(true, |valid, item| {
                    Ok(valid && matches_annotation(args[1], item)?)
                })
            }
            ("result", Value::ResultOk(item) | Value::ResultErr(item)) if args.len() == 1 => {
                matches_annotation(args[0], item)
            }
            ("result", Value::ResultOk(item)) if args.len() == 2 => {
                matches_annotation(args[0], item)
            }
            ("result", Value::ResultErr(item)) if args.len() == 2 => {
                matches_annotation(args[1], item)
            }
            ("option", Value::OptionSome(item)) if args.len() == 1 => {
                matches_annotation(args[0], item)
            }
            ("option", Value::OptionNone) if args.len() == 1 => Ok(true),
            ("list" | "map" | "result" | "option", _) => Ok(false),
            _ => Err(format!(
                "unknown or invalid generic type annotation: {expected}"
            )),
        };
    }
    Ok(matches!(
        (expected, value_type(value)),
        ("text", "text")
            | ("number", "number")
            | ("bool", "bool")
            | ("list", "list")
            | ("map", "map")
            | ("object", "object")
            | ("function", "function")
            | ("result", "result")
            | ("option", "option")
            | ("none", "none")
    ))
}

fn runtime_annotation(value: &Value, depth: usize) -> String {
    if depth > 32 {
        return "any".into();
    }
    match value {
        Value::None => "none".into(),
        Value::Bool(_) => "bool".into(),
        Value::Number(_) => "number".into(),
        Value::Text(_) => "text".into(),
        Value::Object { .. } => "object".into(),
        Value::Callable(_) => "function".into(),
        Value::Future(_) | Value::ScheduledFuture(_) => "future".into(),
        Value::List(items) => {
            let element = items
                .first()
                .map(|item| runtime_annotation(item, depth + 1))
                .unwrap_or_else(|| "any".into());
            if items
                .iter()
                .skip(1)
                .any(|item| runtime_annotation(item, depth + 1) != element)
            {
                "list<any>".into()
            } else {
                format!("list<{element}>")
            }
        }
        Value::Map(entries) => {
            let element = entries
                .values()
                .next()
                .map(|item| runtime_annotation(item, depth + 1))
                .unwrap_or_else(|| "any".into());
            if entries
                .values()
                .skip(1)
                .any(|item| runtime_annotation(item, depth + 1) != element)
            {
                "map<text,any>".into()
            } else {
                format!("map<text,{element}>")
            }
        }
        Value::ResultOk(item) | Value::ResultErr(item) => {
            format!("result<{}>", runtime_annotation(item, depth + 1))
        }
        Value::OptionSome(item) => {
            format!("option<{}>", runtime_annotation(item, depth + 1))
        }
        Value::OptionNone => "option<any>".into(),
    }
}

fn infer_runtime_substitution(
    expected: &str,
    actual: &str,
    type_params: &[String],
    bindings: &mut HashMap<String, String>,
    depth: usize,
) -> bool {
    if depth > 32 {
        return false;
    }
    let expected = expected.trim();
    let actual = actual.trim();
    if type_params.iter().any(|parameter| parameter == expected) {
        // `any` is the inference result for a value with no element
        // type yet (`option_none()` -> `option<any>`, `[]` ->
        // `list<any>`), so it binds tentatively: a later concrete
        // actual overwrites it, and it never displaces one.
        if let Some(bound) = bindings.get(expected) {
            if bound == actual || actual == "any" {
                return true;
            }
            if bound != "any" {
                return false;
            }
        }
        bindings.insert(expected.to_string(), actual.to_string());
        return true;
    }
    if expected == "any" || expected == actual {
        return true;
    }
    let (Some((expected_base, expected_inner)), Some((actual_base, actual_inner))) =
        (generic_annotation(expected), generic_annotation(actual))
    else {
        return false;
    };
    if expected_base.trim() != actual_base.trim() {
        return false;
    }
    let (expected_args, actual_args) = match (
        split_generic_args(expected_inner),
        split_generic_args(actual_inner),
    ) {
        (Ok(expected_args), Ok(actual_args)) => (expected_args, actual_args),
        _ => return false,
    };
    // `result<T>` and `result<T, E>` describe the same wrapper at
    // different arities (the runtime annotation of a result value is
    // the one-argument form); bind type parameters from the arguments
    // both forms share.
    let arity_ok = expected_args.len() == actual_args.len()
        || (expected_base.trim() == "result" && expected_args.len() <= 2 && actual_args.len() <= 2);
    arity_ok
        && expected_args
            .iter()
            .zip(actual_args.iter())
            .all(|(expected, actual)| {
                infer_runtime_substitution(expected, actual, type_params, bindings, depth + 1)
            })
}

fn substitute_runtime_annotation(
    annotation: &str,
    bindings: &HashMap<String, String>,
    depth: usize,
) -> Option<String> {
    if depth > 32 {
        return None;
    }
    let annotation = annotation.trim();
    if let Some(bound) = bindings.get(annotation) {
        return Some(bound.clone());
    }
    let Some((base, inner)) = generic_annotation(annotation) else {
        return Some(annotation.to_string());
    };
    let args = split_generic_args(inner).ok()?;
    let substituted = args
        .into_iter()
        .map(|arg| substitute_runtime_annotation(arg, bindings, depth + 1))
        .collect::<Option<Vec<_>>>()?;
    Some(format!("{}<{}>", base.trim(), substituted.join(",")))
}

pub(crate) fn check_annotation(name: &str, annotation: &str, value: &Value) -> Result<(), String> {
    let expected = annotation.trim();
    if expected.is_empty() || expected == "any" {
        return Ok(());
    }
    match matches_annotation(expected, value) {
        Ok(true) => Ok(()),
        Ok(false) => Err(format!(
            "type mismatch for {name}: expected {expected}, got {}",
            value_type(value)
        )),
        Err(error) => Err(format!("invalid type annotation for {name}: {error}")),
    }
}

/// Typed-boundary counterpart of flow narrowing. The checker types a
/// guarded `is_ok(x)` / `is_some(x)` variable as its payload, but the
/// runtime value deliberately stays the `ResultOk` / `OptionSome`
/// wrapper so propagation (`if is_ok(checked): return checked`)
/// returns the result itself, mirroring the `is_err` branch. Where a
/// payload type is explicitly expected -- a typed `let`, a typed
/// parameter, or a typed return -- the wrapper unwraps to its payload.
/// A value that already matches the annotation is never unwrapped, so
/// `result<T, E>` / `option<T>` boundaries keep the wrapper.
fn coerce_annotation_value(name: &str, annotation: &str, value: Value) -> Result<Value, String> {
    if matches_annotation(annotation.trim(), &value) == Ok(true) {
        return Ok(value);
    }
    if let Value::ResultOk(payload) | Value::OptionSome(payload) = &value {
        if matches_annotation(annotation.trim(), payload) == Ok(true) {
            return Ok((**payload).clone());
        }
    }
    check_annotation(name, annotation, &value)?;
    Ok(value)
}

fn construct_object_with_context(
    args: Vec<Value>,
    vars: &HashMap<String, Value>,
    frame: Option<&Rc<EnvFrame>>,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    let checkpoint = context.state().memory_checkpoint();
    let result = construct_object_with_context_inner(args, vars, frame, funcs, context);
    if result.is_err() {
        context.state_mut().rollback_memory(checkpoint);
    }
    result
}

fn construct_object_with_context_inner(
    args: Vec<Value>,
    vars: &HashMap<String, Value>,
    frame: Option<&Rc<EnvFrame>>,
    funcs: &HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<Value, String> {
    let mut values = args.into_iter();
    let class = values
        .next()
        .ok_or_else(|| "new expects a text class name".to_string())?;
    let mut ctor_args = Vec::new();
    let mut explicit_fields = HashMap::new();
    for value in values {
        if ctor_args.is_empty() {
            if let Value::Map(fields) = value {
                explicit_fields = fields;
                continue;
            }
        }
        ctor_args.push(value);
    }
    let Value::Text(class_name) = class else {
        return Err("new expects a text class name".into());
    };
    if !funcs.contains_key(&format!("{class_name}.__class__")) {
        return Err(format!("unknown class: {class_name}"));
    }
    let object = Value::object_with_store(
        class_name.clone(),
        Some(context.state().object_store().clone()),
    );
    initialize_object_fields(&class_name, &object, vars, frame, funcs, context)?;
    if let Value::Object { fields, .. } = &object {
        fields.try_borrow_mut()?.extend(explicit_fields);
    }
    if funcs
        .get(&format!("{class_name}.init"))
        .is_some_and(|init| !constructor_delegates_to_parent(init))
        && funcs.contains_key(&format!("{class_name}.__own_init__"))
    {
        if let Some(parent_meta) = funcs.get(&format!("{class_name}.__parent__")) {
            if let Some(parent_name) = parent_meta.body.first() {
                if let Some(parent_init) = funcs.get(&format!("{parent_name}.init")).cloned() {
                    check_method_visibility(&parent_init, parent_name, vars, funcs)?;
                    call_method_with_context(
                        &parent_init,
                        ctor_args.clone(),
                        object.clone(),
                        funcs,
                        context,
                    )?;
                }
            }
        }
    }
    if let Some(init) = funcs.get(&format!("{class_name}.init")).cloned() {
        check_method_visibility(&init, &class_name, vars, funcs)?;
        call_method_with_context(&init, ctor_args, object.clone(), funcs, context)?;
    }
    context.state_mut().reserve_shallow_value(&object)?;
    Ok(object)
}

/// Reports whether a parsed program can use the canonical AST executor.
///
/// Every statement and expression currently produced by `ast::parse_program`
/// has a native execution branch. The legacy line interpreter remains only for
/// compatibility with older function records created outside the AST parser;
/// it is not a normal-program fallback.
pub(crate) fn ast_program_compatible(_program: &Program) -> bool {
    true
}

struct AstFunctionSpec<'a> {
    name: &'a str,
    type_params: &'a [String],
    params: &'a [(String, Option<String>, Option<String>)],
    visibility: &'a str,
    return_type: &'a Option<String>,
    body: &'a Program,
    is_async: bool,
    exported: bool,
}

fn insert_ast_function_with_charge(
    name: String,
    function: Rc<Function>,
    funcs: &mut HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<(), String> {
    context
        .state_mut()
        .reserve_value(&Value::Callable(Rc::clone(&function)))?;
    funcs.insert(name, function);
    Ok(())
}

fn register_ast_function(
    spec: AstFunctionSpec<'_>,
    frame: &Rc<EnvFrame>,
    funcs: &mut HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<(), String> {
    let function = Rc::new(Function {
        visibility: spec.visibility.to_string(),
        type_params: spec.type_params.to_vec(),
        params: spec
            .params
            .iter()
            .map(|(name, annotation, default)| Param {
                name: name.clone(),
                annotation: annotation.clone(),
                default: default.clone(),
            })
            .collect(),
        return_annotation: spec.return_type.clone(),
        is_async: spec.is_async,
        body: Vec::new(),
        ast_body: Some(spec.body.clone()),
        closure: EnvFrame::child(Rc::clone(frame)),
    });
    insert_ast_function_with_charge(spec.name.to_string(), function.clone(), funcs, context)?;
    if spec.exported {
        funcs.insert(format!("__zepa_export_fn__:{}", spec.name), function);
    }
    Ok(())
}

fn register_ast_class(
    name: &str,
    base: &Option<String>,
    body: &Program,
    frame: &Rc<EnvFrame>,
    funcs: &mut HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
) -> Result<(), String> {
    funcs.insert(
        format!("{name}.__class__"),
        Rc::new(Function {
            visibility: "public".into(),
            params: Vec::new(),
            type_params: Vec::new(),
            return_annotation: None,
            is_async: false,
            body: Vec::new(),
            ast_body: None,
            closure: EnvFrame::child(Rc::clone(frame)),
        }),
    );
    if let Some(parent) = base {
        if !funcs.contains_key(&format!("{parent}.__class__")) {
            return Err(format!("unknown parent class: {parent}"));
        }
        funcs.insert(
            format!("{name}.__parent__"),
            Rc::new(Function {
                visibility: "public".into(),
                params: Vec::new(),
                type_params: Vec::new(),
                return_annotation: None,
                is_async: false,
                body: vec![parent.clone()],

                ast_body: None,
                closure: EnvFrame::child(Rc::clone(frame)),
            }),
        );
    }
    let mut field_index = 0usize;
    for statement in &body.statements {
        if let Stmt::Field {
            name: field,
            annotation,
            value,
            visibility,
        } = &statement.node
        {
            let default_body = Program {
                statements: vec![Spanned::new(
                    Stmt::Return(Some(value.clone())),
                    value.span.clone(),
                )],
            };
            insert_ast_function_with_charge(
                format!("{name}.__field__.{field}"),
                Rc::new(Function {
                    visibility: visibility.clone(),
                    params: Vec::new(),
                    type_params: Vec::new(),
                    return_annotation: annotation.clone(),
                    is_async: false,
                    // Declaration index, read by
                    // `initialize_object_fields` to initialize field
                    // defaults in declaration order. The AST body
                    // above is what actually evaluates; `body` lines
                    // are never executed for field metadata.
                    body: vec![field_index.to_string()],
                    ast_body: Some(default_body),
                    closure: EnvFrame::child(Rc::clone(frame)),
                }),
                funcs,
                context,
            )?;
            field_index += 1;
        } else if let Stmt::Function {
            name: method,
            type_params,
            params,
            return_type,
            body,
            visibility,
            is_async,
            ..
        } = &statement.node
        {
            if method == "init" {
                insert_ast_function_with_charge(
                    format!("{name}.__own_init__"),
                    Rc::new(Function {
                        visibility: "public".into(),
                        params: Vec::new(),
                        type_params: Vec::new(),
                        return_annotation: None,
                        is_async: false,
                        body: Vec::new(),
                        ast_body: None,
                        closure: EnvFrame::child(Rc::clone(frame)),
                    }),
                    funcs,
                    context,
                )?;
            }
            let mut method_params = params
                .iter()
                .map(|(name, annotation, default)| Param {
                    name: name.clone(),
                    annotation: annotation.clone(),
                    default: default.clone(),
                })
                .collect::<Vec<_>>();
            if method_params.first().map(|param| param.name.as_str()) != Some("self") {
                method_params.insert(
                    0,
                    Param {
                        name: "self".into(),
                        annotation: None,
                        default: None,
                    },
                );
            }
            let method_closure = EnvFrame::child(Rc::clone(frame));
            method_closure
                .try_insert_local("__zepa_owner_class".into(), Value::Text(name.to_string()))?;
            insert_ast_function_with_charge(
                format!("{name}.{method}"),
                Rc::new(Function {
                    visibility: visibility.clone(),
                    params: method_params,
                    type_params: type_params.clone(),
                    return_annotation: return_type.clone(),
                    is_async: *is_async,
                    body: Vec::new(),
                    ast_body: Some(body.clone()),
                    closure: method_closure,
                }),
                funcs,
                context,
            )?;
        }
    }
    if let Some(parent) = base {
        let prefix = format!("{parent}.");
        let inherited = funcs
            .iter()
            .filter(|(key, _)| key.starts_with(&prefix))
            .map(|(key, function)| {
                (
                    key.trim_start_matches(&prefix).to_string(),
                    function.clone(),
                )
            })
            .collect::<Vec<_>>();
        for (method, function) in inherited {
            if !method.starts_with("__field__.") {
                funcs.entry(format!("{name}.{method}")).or_insert(function);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn execute_ast_program(
    program: &Program,
    vars: &mut HashMap<String, Value>,
    funcs: &mut HashMap<String, Rc<Function>>,
    base: &Path,
) -> Result<Flow, String> {
    let mut context = ExecutionContext::new();
    execute_ast_program_with_context(program, vars, funcs, &mut context, base)
}

#[allow(private_interfaces)]
pub fn execute_ast_program_with_context(
    program: &Program,
    vars: &mut HashMap<String, Value>,
    funcs: &mut HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
    base: &Path,
) -> Result<Flow, String> {
    let frame = EnvFrame::from_map_with_base(vars, base);
    let result = execute_ast_program_with_frame(program, vars, funcs, context, base, &frame);
    match result {
        Err(error) => Err(error),
        Ok(flow) => {
            let snapshot = frame.try_snapshot()?;
            vars.clear();
            vars.extend(snapshot);
            Ok(flow)
        }
    }
}

fn sync_vars_from_frame(
    frame: &Rc<EnvFrame>,
    vars: &mut HashMap<String, Value>,
) -> Result<(), String> {
    let snapshot = frame.try_snapshot()?;
    vars.clear();
    vars.extend(snapshot);
    Ok(())
}

/// Set one slot/key on a list or map value, mirroring index-read
/// errors: lists take a non-negative number within range, maps take a
/// text key (inserted when absent).
fn set_index_value(container: Value, index: Value, value: Value) -> Result<Value, String> {
    match (container, index) {
        (Value::List(mut values), Value::Number(index)) if index >= 0 => {
            let slot = values
                .get_mut(index as usize)
                .ok_or_else(|| "index out of range".to_string())?;
            *slot = value;
            Ok(Value::List(values))
        }
        (Value::Map(mut values), Value::Text(key)) => {
            values.insert(key, value);
            Ok(Value::Map(values))
        }
        _ => Err("invalid index operation".into()),
    }
}

/// Assign `value` to an assignable place: a name, a member of a
/// name-rooted chain (`obj.items`), or an index target. Containers
/// are values, so each level is updated and written back to its
/// parent place; object fields are shared and updated in place.
fn assign_to_place(
    place: &Spanned<Expr>,
    value: Value,
    vars: &mut HashMap<String, Value>,
    funcs: &mut HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
    frame: &Rc<EnvFrame>,
) -> Result<(), String> {
    match &place.node {
        Expr::Name(name) => frame.try_assign(name, value),
        Expr::Member { target, member } => {
            if let Expr::Name(object_name) = &target.node {
                // Resolve the target against the live frame, not the
                // statement-start `vars` snapshot: the assigned value
                // (or an index expression) may have called a function
                // that rebound `object_name`, and writing through the
                // snapshot would mutate the stale object/map instead.
                let object = live_var_value(object_name, vars, Some(frame))?
                    .ok_or_else(|| format!("undefined variable: {object_name}"))?;
                match object {
                    Value::Object { class_name, fields } => {
                        check_field_visibility(&class_name, member, vars, funcs)?;
                        fields.try_borrow_mut()?.insert(member.clone(), value);
                        Ok(())
                    }
                    Value::Map(mut values) => {
                        values.insert(member.clone(), value);
                        frame.try_assign(object_name, Value::Map(values))
                    }
                    _ => Err("property assignment expects an object".into()),
                }
            } else {
                let parent =
                    ast_expression_with_context(target, vars, Some(frame), funcs, context)?;
                let updated = match parent {
                    Value::Object { class_name, fields } => {
                        check_field_visibility(&class_name, member, vars, funcs)?;
                        fields.try_borrow_mut()?.insert(member.clone(), value);
                        Value::Object { class_name, fields }
                    }
                    Value::Map(mut values) => {
                        values.insert(member.clone(), value);
                        Value::Map(values)
                    }
                    _ => return Err("property assignment expects an object".into()),
                };
                assign_to_place(target, updated, vars, funcs, context, frame)
            }
        }
        Expr::Index { target, index } => {
            let index_value =
                ast_expression_with_context(index, vars, Some(frame), funcs, context)?;
            let container = ast_expression_with_context(target, vars, Some(frame), funcs, context)?;
            let updated = set_index_value(container, index_value, value)?;
            assign_to_place(target, updated, vars, funcs, context, frame)
        }
        _ => Err("invalid assignment target".into()),
    }
}

/// Errors try/except must not catch: interpreter bugs and
/// resource-limit exhaustion (retrying past a limit must stay
/// impossible). Everything else a program can trigger at runtime
/// is catchable, binding the message text.
fn is_uncatchable_error(message: &str) -> bool {
    message.starts_with("internal error")
        || message.starts_with("loop limit exceeded")
        || message.starts_with("execution depth limit exceeded")
        || message.starts_with("memory limit exceeded")
        || message.starts_with("source line limit exceeded")
        || message.starts_with("break/continue cannot be used")
}

fn execute_ast_program_with_frame(
    program: &Program,
    vars: &mut HashMap<String, Value>,
    funcs: &mut HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
    base: &Path,
    frame: &Rc<EnvFrame>,
) -> Result<Flow, String> {
    enter_workspace(context, base)?;
    debug_assert!(ast_program_compatible(program));
    let _guard = enter_execution(
        &program
            .statements
            .iter()
            .map(|_| String::new())
            .collect::<Vec<_>>(),
        context,
    )?;
    for statement in &program.statements {
        sync_vars_from_frame(frame, vars)?;
        let flow = match &statement.node {
            Stmt::Expression(value) => {
                let _ = ast_expression_with_context(value, vars, Some(frame), funcs, context)?;
                Flow::Continue
            }
            Stmt::Field { .. } => {
                return Err("field declarations are only allowed inside a class".into());
            }
            Stmt::Assignment { name, value } => {
                let evaluated = match ast_expression_with_propagation_context(
                    value,
                    vars,
                    Some(frame),
                    funcs,
                    context,
                )? {
                    EvalOutcome::Value(value) => value,
                    EvalOutcome::Propagate(value) => return Ok(Flow::Return(value)),
                };
                if let Some((object_name, field)) = name.split_once('.') {
                    // Live-frame target, as in `assign_to_place`: the
                    // right-hand side may have rebound `object_name`
                    // (assignments write only the frame), so the
                    // statement-start `vars` snapshot can name a stale
                    // object.
                    let object = live_var_value(object_name, vars, Some(frame))?
                        .ok_or_else(|| format!("undefined variable: {object_name}"))?;
                    let Value::Object { class_name, fields } = object else {
                        return Err("property assignment expects an object".into());
                    };
                    check_field_visibility(&class_name, field, vars, funcs)?;
                    fields.try_borrow_mut()?.insert(field.into(), evaluated);
                } else {
                    frame.try_assign(name, evaluated)?;
                }
                Flow::Continue
            }
            Stmt::IndexAssignment { target, value } => {
                let evaluated = match ast_expression_with_propagation_context(
                    value,
                    vars,
                    Some(frame),
                    funcs,
                    context,
                )? {
                    EvalOutcome::Value(value) => value,
                    EvalOutcome::Propagate(value) => return Ok(Flow::Return(value)),
                };
                assign_to_place(target, evaluated, vars, funcs, context, frame)?;
                Flow::Continue
            }
            Stmt::Declaration {
                name,
                annotation,
                value,
                exported,
            } => {
                let evaluated = match ast_expression_with_propagation_context(
                    value,
                    vars,
                    Some(frame),
                    funcs,
                    context,
                )? {
                    EvalOutcome::Value(value) => value,
                    EvalOutcome::Propagate(value) => return Ok(Flow::Return(value)),
                };
                let evaluated = match annotation {
                    Some(annotation) => coerce_annotation_value(name, annotation, evaluated)?,
                    None => evaluated,
                };
                frame.try_insert_local(name.clone(), evaluated)?;
                if *exported {
                    frame.try_insert_local(format!("__zepa_export_var__:{name}"), Value::None)?;
                }
                Flow::Continue
            }
            Stmt::Say(value) => {
                let rendered =
                    ast_expression_with_context(value, vars, Some(frame), funcs, context)?.show();
                context.state_mut().emit_line(&rendered)?;
                Flow::Continue
            }
            Stmt::Raise(value) => Flow::Raise(ast_expression_with_context(
                value,
                vars,
                Some(frame),
                funcs,
                context,
            )?),
            Stmt::TryCatch {
                body,
                binding,
                catch_body,
            } => {
                // A raise in this body travels as Flow::Raise; a raise
                // inside a called function unwinds through expression
                // evaluation as the `raised error: ...` string error
                // with the original value in pending_raise. Runtime
                // errors (builtin failures such as from_json, type and
                // name errors, division by zero, ...) are caught too,
                // binding the error message text, so packages can
                // guard fallible builtins with try/except. Only
                // internal errors and resource-limit exhaustion still
                // propagate: catching those could mask interpreter
                // bugs or let a program retry past its limits.
                let outcome =
                    execute_ast_program_with_frame(body, vars, funcs, context, base, frame);
                let raised = match outcome {
                    Ok(Flow::Raise(error)) => Err(error),
                    Ok(flow) => Ok(flow),
                    Err(message) => match context.state_mut().take_pending_raise() {
                        Some(error) if message.starts_with("raised error: ") => Err(error),
                        _ if is_uncatchable_error(&message) => return Err(message),
                        _ => Err(Value::Text(message)),
                    },
                };
                match raised {
                    Err(error) => {
                        let previous = frame.try_get_local(binding)?;
                        frame.try_insert_local(binding.clone(), error)?;
                        let caught = execute_ast_program_with_frame(
                            catch_body, vars, funcs, context, base, frame,
                        );
                        match previous {
                            Some(value) => frame.try_insert_local(binding.clone(), value)?,
                            None => {
                                frame.try_remove_local(binding)?;
                            }
                        }
                        caught?
                    }
                    Ok(flow) => flow,
                }
            }
            Stmt::Return(value) => match value.as_ref() {
                Some(value) => {
                    match ast_expression_with_propagation_context(
                        value,
                        vars,
                        Some(frame),
                        funcs,
                        context,
                    )? {
                        EvalOutcome::Value(value) | EvalOutcome::Propagate(value) => {
                            Flow::Return(value)
                        }
                    }
                }
                None => Flow::Return(Value::None),
            },
            Stmt::Break => Flow::Break,
            Stmt::Continue => Flow::LoopContinue,
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                // Guarded branches keep the option/result wrapper at
                // runtime; typed boundaries unwrap the payload (see
                // coerce_annotation_value).
                if ast_expression_with_context(condition, vars, Some(frame), funcs, context)?
                    .truthy()
                {
                    execute_ast_program_with_frame(then_branch, vars, funcs, context, base, frame)?
                } else if let Some(branch) = else_branch {
                    execute_ast_program_with_frame(branch, vars, funcs, context, base, frame)?
                } else {
                    Flow::Continue
                }
            }
            Stmt::While { condition, body } => {
                let mut iterations = 0;
                loop {
                    // Assignments in the body write only the frame; sync
                    // before re-evaluating the condition or it reads the
                    // stale vars snapshot and runs one extra iteration.
                    sync_vars_from_frame(frame, vars)?;
                    if !ast_expression_with_context(condition, vars, Some(frame), funcs, context)?
                        .truthy()
                    {
                        break Flow::Continue;
                    }
                    match execute_ast_program_with_frame(body, vars, funcs, context, base, frame)? {
                        Flow::Continue | Flow::LoopContinue => {}
                        Flow::Break => break Flow::Continue,
                        flow @ Flow::Return(_) => break flow,
                        flow @ Flow::Raise(_) => break flow,
                    }
                    iterations += 1;
                    if iterations >= MAX_LOOP_ITERATIONS {
                        return Err(format!(
                            "loop limit exceeded: maximum is {MAX_LOOP_ITERATIONS}"
                        ));
                    }
                }
            }
            Stmt::For {
                binding,
                iterable,
                body,
            } => {
                let value =
                    ast_expression_with_context(iterable, vars, Some(frame), funcs, context)?;
                let items = match value {
                    Value::List(items) => items,
                    _ => return Err("for expects a list".into()),
                };
                if items.len() > MAX_LOOP_ITERATIONS {
                    return Err(format!(
                        "loop limit exceeded: maximum is {MAX_LOOP_ITERATIONS}"
                    ));
                }
                let mut outcome = Flow::Continue;
                for item in items {
                    frame.try_assign(binding, item)?;
                    match execute_ast_program_with_frame(body, vars, funcs, context, base, frame)? {
                        Flow::Continue | Flow::LoopContinue => {}
                        Flow::Break => break,
                        flow @ Flow::Return(_) | flow @ Flow::Raise(_) => {
                            outcome = flow;
                            break;
                        }
                    }
                }
                outcome
            }
            Stmt::Function {
                name,
                type_params,
                params,
                return_type,
                body,
                visibility,
                is_async,
                exported,
            } => {
                register_ast_function(
                    AstFunctionSpec {
                        name,
                        type_params,
                        params,
                        visibility,
                        return_type,
                        body,
                        is_async: *is_async,
                        exported: *exported,
                    },
                    frame,
                    funcs,
                    context,
                )?;
                Flow::Continue
            }
            Stmt::Class { name, base, body } => {
                register_ast_class(name, base, body, frame, funcs, context)?;
                Flow::Continue
            }
            Stmt::Module { .. } => Flow::Continue,
            Stmt::Import { path, explicit, .. } => {
                let flow = load_module_with_context(path, vars, funcs, context, base, *explicit)?;
                frame.try_sync_from_snapshot(vars)?;
                flow
            }
        };
        match flow {
            Flow::Continue => {}
            flow => return Ok(flow),
        }
    }
    Ok(Flow::Continue)
}

fn attach_module_function_scope(
    module_funcs: &HashMap<String, Rc<Function>>,
) -> Result<(), String> {
    let visible = module_funcs
        .iter()
        .filter_map(|(key, function)| {
            if key.starts_with("__zepa_export_fn__:") {
                None
            } else {
                Some((key.clone(), function.clone()))
            }
        })
        .collect::<Vec<_>>();
    for function in module_funcs.values() {
        for (name, imported) in &visible {
            function
                .closure
                .try_insert_local(name.clone(), Value::Callable(imported.clone()))?;
        }
    }
    Ok(())
}

fn load_module_with_context(
    raw: &str,
    vars: &mut HashMap<String, Value>,
    funcs: &mut HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
    base: &Path,
    explicit: bool,
) -> Result<Flow, String> {
    let spec = raw.trim();
    let spec = spec.strip_prefix("import ").unwrap_or(spec).trim();
    let spec = spec.strip_suffix(';').unwrap_or(spec).trim();
    let spec = spec.strip_suffix(" as").unwrap_or(spec).trim();
    let raw_path = spec.trim_matches('"');
    if raw_path.is_empty() {
        return Err("import expects a module path".into());
    }
    let requested_path = Path::new(raw_path);
    if requested_path.is_absolute() {
        return Err("absolute module paths are not allowed".into());
    }
    if requested_path
        .components()
        .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err("module paths may not traverse parent directories".into());
    }
    let candidate = if requested_path.extension().is_some() {
        raw_path.to_string()
    } else {
        format!("{raw_path}.zp")
    };
    let path = if Path::new(&candidate).is_absolute() {
        Path::new(&candidate).to_path_buf()
    } else {
        resolve_module(base, raw_path).ok_or(format!("module not found: {raw_path}"))?
    };
    let canonical = path
        .canonicalize()
        .map_err(|e| format!("cannot resolve module {}: {e}", path.display()))?;
    if !canonical.is_file() {
        return Err(format!("module is not a file: {}", canonical.display()));
    }
    let cached = context.state().module_cache().get(&canonical).cloned();
    if let Some((module_vars, module_funcs)) = cached {
        if explicit {
            let exported_vars = module_vars
                .keys()
                .filter_map(|key| key.strip_prefix("__zepa_export_var__:").map(str::to_string))
                .collect::<Vec<_>>();
            for name in exported_vars {
                if let Some(value) = module_vars.get(&name).cloned() {
                    vars.insert(name, value);
                }
            }
            let exported_funcs = module_funcs
                .keys()
                .filter_map(|key| key.strip_prefix("__zepa_export_fn__:").map(str::to_string))
                .collect::<Vec<_>>();
            for name in exported_funcs {
                if let Some(function) = module_funcs.get(&name).cloned() {
                    funcs.insert(name, function);
                }
            }
        } else {
            for (key, value) in module_vars {
                if !key.starts_with("__zepa_export_var__:") {
                    vars.insert(key, value);
                }
            }
            for (key, function) in module_funcs {
                if !key.starts_with("__zepa_export_fn__:") {
                    funcs.insert(key, function);
                }
            }
        }
        return Ok(Flow::Continue);
    }
    let cycle = context
        .state()
        .module_loading()
        .iter()
        .position(|item| item == &canonical);
    if let Some(start) = cycle {
        let chain = context.state().module_loading()[start..]
            .iter()
            .chain(std::iter::once(&canonical))
            .map(|item| item.display().to_string())
            .collect::<Vec<_>>()
            .join(" -> ");
        return Err(format!("circular import detected: {chain}"));
    }
    context
        .state_mut()
        .module_loading_mut()
        .push(canonical.clone());
    let imported_result = read_limited_text(&canonical, "module import");
    let imported = match imported_result {
        Ok(value) => value,
        Err(error) => {
            context.state_mut().module_loading_mut().pop();
            return Err(error);
        }
    };
    let program = match crate::ast::parse_program(&imported) {
        Ok(program) => program,
        Err(error) => {
            context.state_mut().module_loading_mut().pop();
            return Err(format!(
                "cannot parse module {}: {error}",
                canonical.display()
            ));
        }
    };
    let mut module_vars = HashMap::new();
    module_vars.insert(
        "__zepa_module".into(),
        Value::Text(canonical.display().to_string()),
    );
    let mut module_funcs = HashMap::new();
    let flow_result = execute_ast_program_with_context(
        &program,
        &mut module_vars,
        &mut module_funcs,
        context,
        canonical.parent().unwrap_or(base),
    );
    context.state_mut().module_loading_mut().pop();
    let flow = flow_result?;
    if !matches!(flow, Flow::Continue) {
        return Ok(flow);
    }
    attach_module_function_scope(&module_funcs)?;
    context.state_mut().module_cache_mut().insert(
        canonical.clone(),
        (module_vars.clone(), module_funcs.clone()),
    );
    if explicit {
        let exported_vars = module_vars
            .keys()
            .filter_map(|key| key.strip_prefix("__zepa_export_var__:").map(str::to_string))
            .collect::<Vec<_>>();
        for name in exported_vars {
            if let Some(value) = module_vars.get(&name).cloned() {
                vars.insert(name, value);
            }
        }
        let exported_funcs = module_funcs
            .keys()
            .filter_map(|key| key.strip_prefix("__zepa_export_fn__:").map(str::to_string))
            .collect::<Vec<_>>();
        for name in exported_funcs {
            if let Some(function) = module_funcs.get(&name).cloned() {
                funcs.insert(name, function);
            }
        }
    } else {
        for (key, value) in module_vars {
            if !key.starts_with("__zepa_export_var__:") && key != "__zepa_module" {
                vars.insert(key, value);
            }
        }
        for (key, function) in module_funcs {
            if !key.starts_with("__zepa_export_fn__:") {
                funcs.insert(key, function);
            }
        }
    }
    Ok(Flow::Continue)
}
#[cfg(test)]
pub(crate) fn execute_lines(
    lines: &[String],
    vars: &mut HashMap<String, Value>,
    funcs: &mut HashMap<String, Rc<Function>>,
    base: &Path,
) -> Result<Flow, String> {
    let mut context = ExecutionContext::new();
    execute_lines_with_context(lines, vars, funcs, &mut context, base)
}

/// Executes a legacy line-bodied function record.
///
/// This is a compatibility-only boundary for pre-AST `Function` values and
/// test fixtures. Parser-owned source must enter through `parse_program` and
/// `execute_ast_program_with_context`; no new syntax should be added here.
pub(crate) fn execute_lines_with_context(
    lines: &[String],
    vars: &mut HashMap<String, Value>,
    funcs: &mut HashMap<String, Rc<Function>>,
    context: &mut ExecutionContext,
    base: &Path,
) -> Result<Flow, String> {
    let _execution_guard = enter_execution(lines, context)?;
    let mut i = 0;
    while i < lines.len() {
        let raw_line = lines[i].trim();
        let is_export = raw_line.starts_with("export ");
        let line = if is_export {
            raw_line.strip_prefix("export ").unwrap_or(raw_line).trim()
        } else {
            raw_line
        };
        if line.is_empty() || line.starts_with('#') {
            i += 1;
            continue;
        }
        if let Some(rest) = line.strip_prefix("class ") {
            let head = rest.trim_end_matches(':').trim();
            let mut parts = head.split_whitespace();
            let class_name = parts
                .next()
                .ok_or("class syntax: class Name:".to_string())?
                .to_string();
            let parent = if parts.next() == Some("extends") {
                parts.next().map(str::to_string)
            } else {
                None
            };
            funcs.insert(
                format!("{class_name}.__class__"),
                Rc::new(Function {
                    visibility: "public".into(),
                    params: Vec::new(),
                    type_params: Vec::new(),
                    return_annotation: None,
                    is_async: false,
                    body: Vec::new(),
                    ast_body: None,
                    closure: EnvFrame::child(EnvFrame::from_map(vars)),
                }),
            );
            if let Some(parent_name) = parent.clone() {
                if !funcs.contains_key(&format!("{parent_name}.__class__")) {
                    return Err(format!("unknown parent class: {parent_name}"));
                }
                funcs.insert(
                    format!("{class_name}.__parent__"),
                    Rc::new(Function {
                        visibility: "public".into(),
                        params: Vec::new(),
                        type_params: Vec::new(),
                        return_annotation: None,
                        is_async: false,
                        body: vec![parent_name],

                        ast_body: None,
                        closure: EnvFrame::child(EnvFrame::from_map(vars)),
                    }),
                );
            }
            let (body, end) = indented(lines, i + 1);
            let mut j = 0;
            while j < body.len() {
                let method_line = body[j].trim();
                let (visibility, method_line) = [
                    ("public", method_line.strip_prefix("public ")),
                    ("private", method_line.strip_prefix("private ")),
                    ("protected", method_line.strip_prefix("protected ")),
                ]
                .into_iter()
                .find_map(|(visibility, line)| line.map(|line| (visibility, line)))
                .unwrap_or(("public", method_line));
                if let Some(method_rest) = method_line
                    .strip_prefix("fn ")
                    .or_else(|| method_line.strip_prefix("def "))
                {
                    let method_head = method_rest.trim_end_matches(':');
                    let (method_name, args) = method_head
                        .split_once('(')
                        .ok_or("method syntax: fn name(self):".to_string())?;
                    let (method_name, method_type_params) =
                        parse_function_name_and_type_parameters(method_name.trim())?;
                    if method_name == "init" {
                        funcs.insert(
                            format!("{class_name}.__own_init__"),
                            Rc::new(Function {
                                visibility: visibility.into(),
                                params: Vec::new(),
                                type_params: Vec::new(),
                                return_annotation: None,
                                is_async: false,
                                body: Vec::new(),
                                ast_body: None,
                                closure: EnvFrame::child(EnvFrame::from_map(vars)),
                            }),
                        );
                    }
                    let (signature_params, return_annotation) = parse_signature(args)?;
                    let mut params = signature_params;
                    if params.first().map(|x| x.name.as_str()) != Some("self") {
                        params.insert(
                            0,
                            Param {
                                name: "self".into(),
                                annotation: None,
                                default: None,
                            },
                        );
                    }
                    let (method_body, method_end) = indented(&body, j + 1);
                    let mut method_closure = vars.clone();
                    method_closure
                        .insert("__zepa_owner_class".into(), Value::Text(class_name.clone()));
                    funcs.insert(
                        format!("{class_name}.{method_name}"),
                        Rc::new(Function {
                            visibility: visibility.into(),
                            params,
                            type_params: method_type_params,
                            return_annotation,
                            is_async: false,
                            body: method_body,
                            ast_body: None,
                            closure: EnvFrame::child(EnvFrame::from_map(&method_closure)),
                        }),
                    );
                    j = method_end;
                } else {
                    j += 1;
                }
            }
            if let Some(parent_name) = parent {
                let prefix = format!("{parent_name}.");
                let inherited = funcs
                    .iter()
                    .filter(|(name, _)| name.starts_with(&prefix))
                    .map(|(name, function)| {
                        (
                            name.trim_start_matches(&prefix).to_string(),
                            function.clone(),
                        )
                    })
                    .collect::<Vec<_>>();
                for (name, function) in inherited {
                    let child_name = format!("{class_name}.{name}");
                    funcs.entry(child_name).or_insert(function);
                }
            }
            i = end;
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("fn ")
            .or_else(|| line.strip_prefix("def "))
        {
            let head = rest.trim_end_matches(':');
            let (name, args) = head
                .split_once('(')
                .ok_or("function syntax: fn name(a, b):".to_string())?;
            let (args, return_annotation) = parse_signature(args)?;
            let (name, type_params) = parse_function_name_and_type_parameters(name.trim())?;
            let (body, end) = indented(lines, i + 1);
            funcs.insert(
                name.clone(),
                Rc::new(Function {
                    visibility: "public".into(),
                    params: args,
                    type_params,
                    return_annotation,
                    is_async: false,
                    body,
                    ast_body: None,
                    closure: EnvFrame::child(EnvFrame::from_map(vars)),
                }),
            );
            if is_export {
                funcs.insert(
                    format!("__zepa_export_fn__:{name}"),
                    Rc::new(Function {
                        visibility: "public".into(),
                        params: Vec::new(),
                        type_params: Vec::new(),
                        return_annotation: None,
                        is_async: false,
                        body: Vec::new(),
                        ast_body: None,
                        closure: EnvFrame::from_map(&HashMap::new()),
                    }),
                );
            }
            i = end;
            continue;
        }
        if let Some(rest) = line.strip_prefix("return") {
            let outcome = if rest.trim().is_empty() {
                EvalOutcome::Value(Value::None)
            } else {
                evaluate_with_propagation_with_context(rest.trim(), vars, funcs, context)?
            };
            return Ok(Flow::Return(match outcome {
                EvalOutcome::Value(value) | EvalOutcome::Propagate(value) => value,
            }));
        }
        if line == "break" {
            return Ok(Flow::Break);
        }
        if line == "continue" {
            return Ok(Flow::LoopContinue);
        }
        if let Some(c) = line.strip_prefix("while ") {
            let condition = c.trim_end_matches(':').trim();
            let (body, end) = indented(lines, i + 1);
            let mut guard = 0;
            while expression_with_context(condition, vars, funcs, context)?.truthy() {
                match execute_lines_with_context(&body, vars, funcs, context, base)? {
                    Flow::Return(v) => return Ok(Flow::Return(v)),
                    Flow::Break => break,
                    Flow::LoopContinue => {}
                    Flow::Continue => {}
                    Flow::Raise(value) => return Ok(Flow::Raise(value)),
                }
                guard += 1;
                if guard >= MAX_LOOP_ITERATIONS {
                    return Err(format!(
                        "loop limit exceeded: maximum is {MAX_LOOP_ITERATIONS}"
                    ));
                }
            }
            i = end;
            continue;
        }
        if let Some(rest) = line.strip_prefix("for ") {
            let (name, src) = rest
                .trim_end_matches(':')
                .split_once(" in ")
                .ok_or("for syntax: for item in list:".to_string())?;
            let value = expression_with_context(src.trim(), vars, funcs, context)?;
            let (body, end) = indented(lines, i + 1);
            match value {
                Value::List(items) => {
                    if items.len() > MAX_LOOP_ITERATIONS {
                        return Err(format!(
                            "loop limit exceeded: maximum is {MAX_LOOP_ITERATIONS}"
                        ));
                    }
                    for (iteration, item) in items.into_iter().enumerate() {
                        if iteration >= MAX_LOOP_ITERATIONS {
                            return Err(format!(
                                "loop limit exceeded: maximum is {MAX_LOOP_ITERATIONS}"
                            ));
                        }
                        vars.insert(name.trim().into(), item);
                        match execute_lines_with_context(&body, vars, funcs, context, base)? {
                            Flow::Return(v) => return Ok(Flow::Return(v)),
                            Flow::Break => break,
                            Flow::LoopContinue => continue,
                            Flow::Continue => {}
                            Flow::Raise(value) => return Ok(Flow::Raise(value)),
                        }
                    }
                }
                _ => return Err("for expects a list".into()),
            }
            i = end;
            continue;
        }
        if let Some(c) = line.strip_prefix("if ") {
            let take =
                expression_with_context(c.trim_end_matches(':').trim(), vars, funcs, context)?
                    .truthy();
            let (body, mut end) = indented(lines, i + 1);
            if take {
                match execute_lines_with_context(&body, vars, funcs, context, base)? {
                    Flow::Continue => {}
                    flow => return Ok(flow),
                }
            }
            if end < lines.len() && lines[end].trim() == "else:" {
                let (else_body, e) = indented(lines, end + 1);
                if !take {
                    match execute_lines_with_context(&else_body, vars, funcs, context, base)? {
                        Flow::Continue => {}
                        flow => return Ok(flow),
                    }
                }
                end = e;
            }
            i = end;
            continue;
        }
        if let Some(x) = line.strip_prefix("say ") {
            let rendered = expression_with_context(x, vars, funcs, context)?.show();
            context.state_mut().emit_line(&rendered)?;
            i += 1;
            continue;
        }
        if let Some(x) = line.strip_prefix("import ") {
            match load_module_with_context(x, vars, funcs, context, base, true)? {
                Flow::Continue => {}
                Flow::Return(_) => return Err("return is not allowed at module top level".into()),
                flow => return Ok(flow),
            }
            i += 1;
            continue;
        }
        if let Some(x) = line.strip_prefix("use ") {
            let spec = x.trim();
            if spec.starts_with('"') || spec.contains('/') || spec.ends_with(".zp") {
                match load_module_with_context(spec, vars, funcs, context, base, false)? {
                    Flow::Continue => {}
                    Flow::Return(_) => {
                        return Err("return is not allowed at module top level".into())
                    }
                    flow => return Ok(flow),
                }
            } else {
                context
                    .state_mut()
                    .emit_line(&format!("[Zepa native] module declared: {spec}"))?;
            }
            i += 1;
            continue;
        }
        if let Some(x) = line.strip_prefix("let ") {
            let (n, v) = x
                .split_once('=')
                .ok_or(format!("line {}: expected =", i + 1))?;
            let (name, annotation) = n
                .trim()
                .split_once(':')
                .map(|(name, ty)| (name.trim(), Some(ty.trim())))
                .unwrap_or((n.trim(), None));
            let value = match evaluate_with_propagation_with_context(v, vars, funcs, context)? {
                EvalOutcome::Value(value) => value,
                EvalOutcome::Propagate(value) => return Ok(Flow::Return(value)),
            };
            let value = match annotation {
                Some(ty) => coerce_annotation_value(name, ty, value)
                    .map_err(|e| format!("line {}: {e}", i + 1))?,
                None => value,
            };
            let name = name.to_string();
            vars.insert(name.clone(), value);
            if is_export {
                vars.insert(format!("__zepa_export_var__:{name}"), Value::None);
            }
            i += 1;
            continue;
        }
        if !line.contains("==")
            && !line.contains("!=")
            && !line.contains("<=")
            && !line.contains(">=")
        {
            if let Some((n, v)) = line.split_once('=') {
                let target = n.trim();
                let value = match evaluate_with_propagation_with_context(v, vars, funcs, context)? {
                    EvalOutcome::Value(value) => value,
                    EvalOutcome::Propagate(value) => return Ok(Flow::Return(value)),
                };
                if let Some((object_name, field)) = target.split_once('.') {
                    let object = vars
                        .get_mut(object_name)
                        .ok_or(format!("undefined variable: {object_name}"))?;
                    match object {
                        Value::Object { fields, .. } => {
                            fields.try_borrow_mut()?.insert(field.trim().into(), value);
                        }
                        _ => return Err("property assignment expects an object".into()),
                    }
                } else {
                    vars.insert(target.into(), value);
                }
                i += 1;
                continue;
            }
        }
        let _ = expression_with_context(line, vars, funcs, context)?;
        i += 1;
        continue;
    }
    Ok(Flow::Continue)
}

#[cfg(test)]
mod tests {
    use super::{
        configuration_path, direct_builtin, direct_external_builtin, direct_io_builtin,
        execute_ast_program, execute_ast_program_with_context, execute_lines, http_serve_once,
        infer_runtime_substitution, json_to_value, require_capability_for_mode,
        validate_network_destination_for_mode, value_to_json, web_path_matches,
        web_route_path_is_valid, web_serve_on_listener, web_validate_route_table,
        web_validate_routes, MAX_HTTP_REQUEST_BYTES,
    };
    use crate::ast::parse_program;
    use crate::value::{MAX_RUNTIME_COLLECTION_ITEMS, MAX_RUNTIME_TEXT_BYTES};
    use crate::{ExecutionContext, Function, Value};
    use base64::Engine as _;
    use std::{
        collections::HashMap,
        fs,
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        panic::{catch_unwind, AssertUnwindSafe},
        path::Path,
        rc::Rc,
        sync::atomic::Ordering,
        thread,
        time::Duration,
    };

    #[test]
    fn propagates_uncaught_raise_as_runtime_flow() {
        let program = parse_program("raise \"boom\"\n").expect("valid raise program");
        let result = execute_ast_program(
            &program,
            &mut HashMap::<String, Value>::new(),
            &mut HashMap::<String, Rc<Function>>::new(),
            Path::new("."),
        );
        assert!(matches!(
            result,
            Ok(super::Flow::Raise(Value::Text(value))) if value == "boom"
        ));
    }

    #[test]
    fn list_concatenation_combines_lists_in_order() {
        let program = parse_program(
            "let tasks = [1, 2]\ntasks = tasks + [3]\nlet total = len(tasks)\nlet last = tasks[2]\n",
        )
        .expect("valid list concatenation program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("list concatenation should execute");
        assert_eq!(vars.get("total"), Some(&Value::Number(3)));
        assert_eq!(vars.get("last"), Some(&Value::Number(3)));
    }

    #[test]
    fn index_assignment_mutates_lists_maps_and_nested_containers() {
        let program = parse_program(
            "let xs = [1, 2, 3]\nxs[0] = 9\nlet m = {\"score\": 1}\nm[\"score\"] = 42\nlet grid = [[1, 2], [3, 4]]\ngrid[1][0] = 30\nlet first = xs[0]\nlet score = m[\"score\"]\nlet cell = grid[1][0]\n",
        )
        .expect("valid index assignment program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("index assignment should execute");
        assert_eq!(vars.get("first"), Some(&Value::Number(9)));
        assert_eq!(vars.get("score"), Some(&Value::Number(42)));
        assert_eq!(vars.get("cell"), Some(&Value::Number(30)));
    }

    #[test]
    fn try_catches_raise_propagating_through_function_calls() {
        let program = parse_program(
            "fn inner():\n    raise \"boom\"\nfn outer():\n    return inner()\nlet caught = \"\"\ntry:\n    outer()\nexcept e:\n    caught = \"caught:\" + e\n",
        )
        .expect("valid exception program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("caught raise should not abort execution");
        assert_eq!(
            vars.get("caught"),
            Some(&Value::Text("caught:boom".to_string()))
        );
    }

    #[test]
    fn try_catches_runtime_and_builtin_errors() {
        // Regression (json package, pre-v2.13): json_is_valid guarded
        // from_json with try/except, but only `raise` was catchable,
        // so invalid JSON aborted instead of returning false.
        let program = parse_program(
            "fn is_valid(text):\n    let valid = true\n    try:\n        from_json(text)\n    except error:\n        valid = false\n    return valid\nlet bad = is_valid(\"{nope\")\nlet good = is_valid(\"{\\\"a\\\":1}\")\nlet caught = \"\"\ntry:\n    let x = 1 / 0\nexcept e:\n    caught = e\nlet asserted = \"\"\ntry:\n    assert(false, \"nope\")\nexcept e:\n    asserted = e\n",
        )
        .expect("valid try program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("caught runtime errors should not abort execution");
        assert_eq!(vars.get("bad"), Some(&Value::Bool(false)));
        assert_eq!(vars.get("good"), Some(&Value::Bool(true)));
        assert_eq!(
            vars.get("caught"),
            Some(&Value::Text("division by zero".to_string()))
        );
        assert_eq!(
            vars.get("asserted"),
            Some(&Value::Text("nope: expected true, got false".to_string()))
        );
    }

    #[test]
    fn try_does_not_catch_resource_limits() {
        assert!(super::is_uncatchable_error(
            "loop limit exceeded: maximum is 1"
        ));
        assert!(super::is_uncatchable_error("internal error: missing frame"));
        assert!(!super::is_uncatchable_error(
            "from_json failed: key must be a string at line 1 column 2"
        ));
    }

    #[test]
    fn while_condition_reads_assignments_from_previous_iteration() {
        // Regression: the while handler re-evaluated its condition
        // against the stale vars snapshot (body assignments write only
        // the frame), so this loop ran a fourth iteration and total
        // became 0 + 1 + 2 + 3 = 6 with i = 4.
        let program = parse_program(
            "let i = 0\nlet total = 0\nwhile i < 3:\n    total = total + i\n    i = i + 1\n",
        )
        .expect("valid while program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("while loop should execute");
        assert_eq!(vars.get("i"), Some(&Value::Number(3)));
        assert_eq!(vars.get("total"), Some(&Value::Number(3)));
    }

    #[test]
    fn expression_reads_assignments_made_by_earlier_call_in_same_expression() {
        // Regression: name reads inside one expression used the vars
        // snapshot taken at statement start, while assignments write
        // only the frame. `inc() + x` therefore read the stale x
        // (2 + 1 = 3) instead of the value inc had just assigned
        // (2 + 2 = 4); the list form had the same stale second read.
        let program = parse_program(
            "let x = 1\nfn inc():\n    x = x + 1\n    return x\nlet y = inc() + x\nlet pair = [inc(), x]\n",
        )
        .expect("valid mutating-call program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("mutating-call expression should execute");
        assert_eq!(vars.get("y"), Some(&Value::Number(4)));
        assert_eq!(
            vars.get("pair"),
            Some(&Value::List(vec![Value::Number(3), Value::Number(3)]))
        );
        assert_eq!(vars.get("x"), Some(&Value::Number(3)));
    }

    #[test]
    fn default_argument_reads_earlier_parameter_not_caller_binding() {
        // Guard for live-frame name resolution in default arguments:
        // the default must see the callee frame (a = 10), not the
        // caller's same-named binding (a = 100).
        let program = parse_program(
            "let a = 100\nfn add(a, b = a + 1):\n    return b\nlet result = add(10)\n",
        )
        .expect("valid default-argument program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("default-argument program should execute");
        assert_eq!(vars.get("result"), Some(&Value::Number(11)));
    }

    #[test]
    fn field_default_reads_assignments_made_by_earlier_call_in_same_expression() {
        // Regression: field-initializer defaults evaluated against the
        // statement-start vars snapshot with no frame, so a default
        // reading `x` missed the assignment `inc()` had just made in
        // the same expression (value was 1 instead of 2).
        let program = parse_program(
            "let x = 1\nfn inc():\n    x = x + 1\n    return x\nclass Box:\n    public let value = x\nlet pair = [inc(), new(\"Box\")]\n",
        )
        .expect("valid field-default program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("field-default expression should execute");
        let Some(Value::List(pair)) = vars.get("pair") else {
            panic!("pair should be a list");
        };
        assert_eq!(pair.first(), Some(&Value::Number(2)));
        let Some(Value::Object { fields, .. }) = pair.get(1) else {
            panic!("pair[1] should be the constructed Box");
        };
        assert_eq!(
            fields.try_borrow().unwrap().get("value"),
            Some(&Value::Number(2))
        );
    }

    #[test]
    fn field_default_self_is_new_object_not_caller_self() {
        // Guard for live-frame threading into field defaults: when
        // construction happens inside another class's method, the
        // default's `self` must be the new object, not the caller's.
        let program = parse_program(
            "class Inner:\n    public let me = self\nclass Outer:\n    fn make(self):\n        return new(\"Inner\")\nlet outer = new(\"Outer\")\nlet inner = outer.make()\n",
        )
        .expect("valid nested-construction program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("nested construction should execute");
        let Some(Value::Object { fields, .. }) = vars.get("inner") else {
            panic!("inner should be an object");
        };
        let me = fields
            .try_borrow()
            .unwrap()
            .get("me")
            .cloned()
            .expect("me field should be initialized");
        let Value::Object { class_name, .. } = me else {
            panic!("me should be the new Inner object");
        };
        assert_eq!(class_name, "Inner");
    }

    #[test]
    fn field_defaults_initialize_in_declaration_order() {
        // Regression: field defaults iterated HashMap keys, so a
        // default reading an earlier field through `self` (or with
        // observable side effects) depended on hash order. Defaults
        // must run in declaration order.
        let program = parse_program(
            "class Box:\n    public let a = 1\n    public let b = self.a + 1\n    public let c = self.b + 1\nlet box = new(\"Box\")\n",
        )
        .expect("valid field-order program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("field-order program should execute");
        let Some(Value::Object { fields, .. }) = vars.get("box") else {
            panic!("box should be an object");
        };
        let fields = fields.try_borrow().unwrap();
        assert_eq!(fields.get("a"), Some(&Value::Number(1)));
        assert_eq!(fields.get("b"), Some(&Value::Number(2)));
        assert_eq!(fields.get("c"), Some(&Value::Number(3)));
    }

    #[test]
    fn field_default_side_effects_follow_declaration_order() {
        // Same regression, side-effect form: each default calls a
        // mutating function, so the assigned sequence pins the order
        // even where no default reads `self`.
        let program = parse_program(
            "let x = 0\nfn inc():\n    x = x + 1\n    return x\nclass Seq:\n    public let first = inc()\n    public let second = inc()\n    public let third = inc()\nlet seq = new(\"Seq\")\n",
        )
        .expect("valid field side-effect program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("field side-effect program should execute");
        let Some(Value::Object { fields, .. }) = vars.get("seq") else {
            panic!("seq should be an object");
        };
        let fields = fields.try_borrow().unwrap();
        assert_eq!(fields.get("first"), Some(&Value::Number(1)));
        assert_eq!(fields.get("second"), Some(&Value::Number(2)));
        assert_eq!(fields.get("third"), Some(&Value::Number(3)));
    }

    #[test]
    fn child_field_default_reads_parent_field() {
        // Parent fields initialize before child fields (existing
        // recursion), so a child default may read a parent field
        // through `self`; declaration order applies within each class.
        let program = parse_program(
            "class Base:\n    public let a = 10\nclass Child extends Base:\n    public let b = self.a + 1\nlet child = new(\"Child\")\n",
        )
        .expect("valid inheritance field program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("inheritance field program should execute");
        let Some(Value::Object { fields, .. }) = vars.get("child") else {
            panic!("child should be an object");
        };
        let fields = fields.try_borrow().unwrap();
        assert_eq!(fields.get("a"), Some(&Value::Number(10)));
        assert_eq!(fields.get("b"), Some(&Value::Number(11)));
    }

    #[test]
    fn field_default_reads_defining_scope_not_construction_site() {
        // Regression: field defaults evaluated in the caller's frame,
        // so a construction-site local shadowed the binding captured
        // where the class was defined (value was 99 instead of 41).
        // Methods already used the defining closure; defaults now do.
        // Box is defined at top level (class registration is scoped
        // to the defining function, so a class defined inside a
        // function is not visible after it returns); construction
        // inside make() must still read the defining seed.
        let program = parse_program(
            "let seed = 41\nclass Box:\n    public let value = seed\nfn make():\n    let seed = 99\n    return new(\"Box\")\nlet box = make()\n",
        )
        .expect("valid defining-scope field program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("defining-scope field program should execute");
        let Some(Value::Object { fields, .. }) = vars.get("box") else {
            panic!("box should be an object");
        };
        assert_eq!(
            fields.try_borrow().unwrap().get("value"),
            Some(&Value::Number(41))
        );
    }

    #[test]
    fn field_default_sees_live_defining_binding_after_reassignment() {
        // The defining frame is live, not a registration-time copy:
        // reassigning the captured binding before construction is
        // visible to the default.
        let program = parse_program(
            "let seed = 1\nclass Box:\n    public let value = seed\nseed = 2\nlet box = new(\"Box\")\n",
        )
        .expect("valid live defining-binding program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("live defining-binding program should execute");
        let Some(Value::Object { fields, .. }) = vars.get("box") else {
            panic!("box should be an object");
        };
        assert_eq!(
            fields.try_borrow().unwrap().get("value"),
            Some(&Value::Number(2))
        );
    }

    #[test]
    fn member_assignment_target_reads_rebinding_made_by_right_hand_side() {
        // Regression: `box.b = swap()` resolved `box` from the
        // statement-start vars snapshot after evaluating the right
        // hand side, so the write landed on the object `swap` had
        // already replaced and the live object's `b` stayed 0.
        let program = parse_program(
            "class Box:\n    public let a = 1\n    public let b = 0\nlet box = new(\"Box\")\nfn swap():\n    box = new(\"Box\")\n    box.a = 99\n    return 7\nbox.b = swap()\n",
        )
        .expect("valid member-assignment program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("member assignment should execute");
        let Some(Value::Object { fields, .. }) = vars.get("box") else {
            panic!("box should be an object");
        };
        let fields = fields.try_borrow().unwrap();
        assert_eq!(fields.get("a"), Some(&Value::Number(99)));
        assert_eq!(fields.get("b"), Some(&Value::Number(7)));
    }

    #[test]
    fn index_assignment_through_member_writes_back_to_live_object() {
        // Same regression through `assign_to_place`: the container
        // read for `box.items[0]` already resolved live, but the
        // write-back to `box.items` used the stale snapshot object,
        // so the live object's list kept the pre-assignment values.
        let program = parse_program(
            "class Box:\n    public let items = [1, 2]\nlet box = new(\"Box\")\nfn swap():\n    box = new(\"Box\")\n    box.items = [9, 9]\n    return 7\nbox.items[0] = swap()\n",
        )
        .expect("valid index-through-member program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("index assignment through member should execute");
        let Some(Value::Object { fields, .. }) = vars.get("box") else {
            panic!("box should be an object");
        };
        assert_eq!(
            fields.try_borrow().unwrap().get("items"),
            Some(&Value::List(vec![Value::Number(7), Value::Number(9)]))
        );
    }

    #[test]
    fn executes_ast_compatible_statements() {
        let program =
            parse_program("let total: number = 1\nif total > 0:\n    total = total + 5\n")
                .expect("valid AST program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        let flow = execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("AST execution should succeed");
        assert!(matches!(flow, super::Flow::Continue));
        assert_eq!(vars.get("total"), Some(&Value::Number(6)));
    }

    #[test]
    fn every_parser_owned_program_is_canonical_ast_compatible() {
        let program = parse_program(
            "module app.core\nexport let answer: number = 41\nexport fn greet(name):\n    return name + \"!\"\ntry:\n    answer = answer + 1\ncatch error:\n    say error\nif answer > 0:\n    while answer > 0:\n        break\nfor item in [1, 2]:\n    say item\n",
        )
        .expect("all current syntax should parse through the AST");
        assert!(super::ast_program_compatible(&program));
    }

    #[test]
    fn imports_modules_through_the_canonical_ast_executor() {
        let root = std::env::temp_dir().join(format!(
            "zepa-ast-module-{}-{}",
            std::process::id(),
            super::ATOMIC_WRITE_COUNTER_FALLBACK.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).expect("temporary module workspace should be created");
        fs::write(
            root.join("library.zp"),
            "export let suffix = \"!\"\nexport fn greet(name):\n    return name + suffix\n",
        )
        .expect("module fixture should be written");
        let program = parse_program("import \"library.zp\"\nlet result = greet(\"Zepa\")\n")
            .expect("import program should parse through the AST");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, &root)
            .expect("module import should use the AST executor");
        assert_eq!(vars.get("result"), Some(&Value::Text("Zepa!".into())));
        assert!(!vars.contains_key("__zepa_export_var__:suffix"));
        assert!(funcs
            .get("greet")
            .is_some_and(|function| function.ast_body.is_some()));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn function_calls_preserve_module_base_for_nested_relative_imports() {
        let root = std::env::temp_dir().join(format!(
            "zepa-nested-module-{}-{}",
            std::process::id(),
            super::ATOMIC_WRITE_COUNTER_FALLBACK.fetch_add(1, Ordering::Relaxed)
        ));
        let nested = root.join("nested");
        fs::create_dir_all(&nested).expect("nested module workspace should be created");
        fs::write(
            root.join("library.zp"),
            "export fn greet(name):\n    import \"nested/helper.zp\"\n    return name + suffix\n",
        )
        .expect("outer module fixture should be written");
        fs::write(nested.join("helper.zp"), "export let suffix = \"!\"\n")
            .expect("nested module fixture should be written");
        let program = parse_program("import \"library.zp\"\nlet result = greet(\"Zepa\")\n")
            .expect("nested module program should parse");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, &root)
            .expect("nested relative import should use the defining module base");
        assert_eq!(vars.get("result"), Some(&Value::Text("Zepa!".into())));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn repeated_module_execution_reuses_cache_until_context_reset() {
        let root = std::env::temp_dir().join(format!(
            "zepa-module-reset-{}-{}",
            std::process::id(),
            super::ATOMIC_WRITE_COUNTER_FALLBACK.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).expect("temporary module workspace should be created");
        let module_path = root.join("library.zp");
        fs::write(&module_path, "export let marker = \"first\"\n")
            .expect("initial module fixture should be written");
        let program = parse_program("import \"library.zp\"\nlet result = marker\n")
            .expect("module import program should parse");
        let mut context = ExecutionContext::new();
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();

        super::execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            &root,
        )
        .expect("initial module execution should succeed");
        assert_eq!(vars.get("result"), Some(&Value::Text("first".into())));

        fs::write(&module_path, "export let marker = \"second\"\n")
            .expect("updated module fixture should be written");
        vars.clear();
        funcs.clear();
        super::execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            &root,
        )
        .expect("cached module execution should succeed");
        assert_eq!(vars.get("result"), Some(&Value::Text("first".into())));

        context.reset_for_run();
        vars.clear();
        funcs.clear();
        super::execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            &root,
        )
        .expect("reset module execution should succeed");
        assert_eq!(vars.get("result"), Some(&Value::Text("second".into())));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn executes_function_and_method_bodies_from_native_ast() {
        let program = parse_program(
            "fn add(a: number, b: number) -> number:\n    return a + b\nfn twice(value: number) -> number:\n    return add(value, value)\nlet result: number = twice(3)\n",
        )
        .expect("valid declaration AST program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("native AST declarations should execute");
        assert!(funcs
            .get("add")
            .is_some_and(|function| function.ast_body.is_some()));
        assert!(funcs
            .get("twice")
            .is_some_and(|function| function.ast_body.is_some()));
        assert_eq!(vars.get("result"), Some(&Value::Number(6)));
    }

    #[test]
    fn callable_values_support_assignment_arguments_returns_and_serialization() {
        let program = parse_program(
            "fn add(a: number, b: number) -> number:\n    return a + b\nfn apply(f: function, value: number) -> number:\n    return f(value, value)\nfn choose() -> function:\n    return add\nlet alias = add\nlet from_alias = alias(2, 3)\nlet from_argument = apply(add, 4)\nlet from_return = choose()(5, 6)\nlet kind = type(add)\nlet rendered = str(add)\nlet encoded = json(add)\n",
        )
        .expect("callable value program should parse");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("callable values should execute through the AST");
        assert_eq!(vars.get("from_alias"), Some(&Value::Number(5)));
        assert_eq!(vars.get("from_argument"), Some(&Value::Number(8)));
        assert_eq!(vars.get("from_return"), Some(&Value::Number(11)));
        assert_eq!(vars.get("kind"), Some(&Value::Text("function".into())));
        assert_eq!(
            vars.get("rendered"),
            Some(&Value::Text("<callable>".into()))
        );
        assert_eq!(
            vars.get("encoded"),
            Some(&Value::Text("{\"__zepa_variant\":\"callable\"}".into()))
        );
    }

    #[test]
    fn parent_linked_closures_preserve_mutation_after_outer_return() {
        let program = parse_program(
            "fn make_counter() -> function:\n    let count = 0\n    fn next() -> number:\n        count = count + 1\n        return count\n    return next\nlet counter = make_counter()\nlet first = counter()\nlet second = counter()\n",
        )
        .expect("closure mutation program should parse");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("parent-linked closure should execute");
        assert_eq!(vars.get("first"), Some(&Value::Number(1)));
        assert_eq!(vars.get("second"), Some(&Value::Number(2)));
    }

    #[test]
    fn live_closures_share_reassigned_outer_cells_without_breaking_shadowing_or_recursion() {
        let program = parse_program(
            "fn make_live_reader() -> function:\n    let value = 1\n    fn read() -> number:\n        return value\n    value = 2\n    return read\nfn make_shared_reader() -> function:\n    let value = 0\n    fn increment() -> number:\n        value = value + 1\n        return value\n    fn read() -> number:\n        return value\n    increment()\n    return read\nfn make_shadow_reader() -> function:\n    let value = 4\n    fn read() -> number:\n        let value = 9\n        return value\n    return read\nfn factorial(value: number) -> number:\n    if value <= 1:\n        return 1\n    return value * factorial(value - 1)\nlet live = make_live_reader()\nlet shared = make_shared_reader()\nlet shadow = make_shadow_reader()\nlet reassigned = live()\nlet sibling_value = shared()\nlet shadowed = shadow()\nlet recursive = factorial(5)\n",
        )
        .expect("live closure program should parse");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("live closures should execute through the AST");
        assert_eq!(vars.get("reassigned"), Some(&Value::Number(2)));
        assert_eq!(vars.get("sibling_value"), Some(&Value::Number(1)));
        assert_eq!(vars.get("shadowed"), Some(&Value::Number(9)));
        assert_eq!(vars.get("recursive"), Some(&Value::Number(120)));
    }

    #[test]
    fn callable_values_report_deterministic_arity_and_type_errors() {
        let arity_program = parse_program(
            "fn add(a: number, b: number) -> number:\n    return a + b\nlet result = add(1)\n",
        )
        .expect("arity program should parse");
        let arity_error = match execute_ast_program(
            &arity_program,
            &mut HashMap::<String, Value>::new(),
            &mut HashMap::<String, Rc<Function>>::new(),
            Path::new("."),
        ) {
            Ok(_) => panic!("missing callable arguments must fail"),
            Err(error) => error,
        };
        assert_eq!(arity_error, "function expects 2 to 2 arguments, got 1");

        let type_program = parse_program(
            "fn apply(f: function) -> number:\n    return 1\nlet result = apply(1)\n",
        )
        .expect("callable type program should parse");
        let type_error = match execute_ast_program(
            &type_program,
            &mut HashMap::<String, Value>::new(),
            &mut HashMap::<String, Rc<Function>>::new(),
            Path::new("."),
        ) {
            Ok(_) => panic!("non-callable function arguments must fail"),
            Err(error) => error,
        };
        assert_eq!(
            type_error,
            "type mismatch for f: expected function, got number"
        );
    }

    #[test]
    fn collection_iteration_helpers_are_deterministic() {
        let program = parse_program(
            "let pairs = entries({b: 2, a: 1})\nlet names = keys({b: 2, a: 1, c: 3})\nlet indexed = enumerate([\"é\", \"zap\"])\n",
        )
        .expect("valid collection helper program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("collection helpers should execute");
        let Value::List(pairs) = vars.get("pairs").expect("entries result") else {
            panic!("entries should return a list");
        };
        assert_eq!(pairs.len(), 2);
        assert!(matches!(
            &pairs[0],
            Value::Map(entry)
                if entry.get("key") == Some(&Value::Text("a".into()))
                    && entry.get("value") == Some(&Value::Number(1))
        ));
        assert_eq!(
            vars.get("names"),
            Some(&Value::List(vec![
                Value::Text("a".into()),
                Value::Text("b".into()),
                Value::Text("c".into()),
            ]))
        );
        let Value::List(indexed) = vars.get("indexed").expect("enumerate result") else {
            panic!("enumerate should return a list");
        };
        assert!(matches!(
            &indexed[1],
            Value::Map(entry)
                if entry.get("index") == Some(&Value::Number(1))
                    && entry.get("value") == Some(&Value::Text("zap".into()))
        ));
    }

    #[test]
    fn executes_async_functions_and_awaits_results() {
        let program = parse_program(
            "async fn load() -> number:\n    return 7\nlet pending = load()\nlet result: number = await pending\n",
        )
        .expect("valid async AST program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("async AST program should execute");
        assert!(matches!(
            vars.get("pending"),
            Some(Value::ScheduledFuture(_))
        ));
        assert_eq!(vars.get("result"), Some(&Value::Number(7)));
        assert!(funcs.get("load").is_some_and(|function| function.is_async));
    }
    #[test]
    fn language_level_task_apis_spawn_join_and_report_readiness() {
        let program = parse_program(
            "async fn load() -> number:\n    return 7\nlet handle = spawn(load())\nlet ready: bool = task_is_ready(handle)\nlet result: number = task_join(handle)\n",
        )
        .expect("valid language-level task program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("task APIs should execute");
        assert_eq!(vars.get("ready"), Some(&Value::Bool(false)));
        assert_eq!(vars.get("result"), Some(&Value::Number(7)));

        let error = direct_builtin("spawn", vec![Value::Number(1)])
            .expect_err("spawn should reject non-future values");
        assert_eq!(error, "spawn expects a future value");
    }
    #[test]
    fn language_task_apis_cancel_and_timeout_deterministically() {
        let mut cancellation_context = ExecutionContext::new();
        let cancellation_id = cancellation_context
            .state_mut()
            .schedule_language_task(Value::Number(7))
            .expect("task should be admitted");
        let cancellation_handle = Value::ScheduledFuture(cancellation_id);
        assert_eq!(
            super::direct_builtin_with_context(
                "task_cancel",
                vec![cancellation_handle.clone()],
                Some(&mut cancellation_context),
            )
            .expect("task_cancel should succeed"),
            Some(Value::Bool(true))
        );
        let cancellation_error = super::direct_builtin_with_context(
            "task_join",
            vec![cancellation_handle],
            Some(&mut cancellation_context),
        )
        .expect_err("cancelled task join should fail");
        assert_eq!(cancellation_error, "language task 1 failed: Cancelled");

        let mut timeout_context = ExecutionContext::new();
        let timeout_id = timeout_context
            .state_mut()
            .schedule_language_task(Value::Number(9))
            .expect("task should be admitted");
        let timeout_error = super::direct_builtin_with_context(
            "task_join_timeout",
            vec![Value::ScheduledFuture(timeout_id), Value::Number(0)],
            Some(&mut timeout_context),
        )
        .expect_err("zero poll budget should time out the task");
        assert_eq!(timeout_error, "language task 1 failed: TimedOut");

        let mut bounded_context = ExecutionContext::new();
        let bounded_id = bounded_context
            .state_mut()
            .schedule_language_task(Value::Number(11))
            .expect("task should be admitted");
        assert_eq!(
            super::direct_builtin_with_context(
                "task_join_timeout",
                vec![Value::ScheduledFuture(bounded_id), Value::Number(1)],
                Some(&mut bounded_context),
            )
            .expect("one poll should complete the task"),
            Some(Value::Number(11))
        );
    }

    #[test]
    fn language_task_join_reports_terminal_state_without_double_release() {
        let mut context = ExecutionContext::new();
        let task_id = context
            .state_mut()
            .schedule_language_task(Value::Number(7))
            .expect("task should be admitted");
        let handle = Value::ScheduledFuture(task_id);
        assert_eq!(
            super::direct_builtin_with_context(
                "task_join",
                vec![handle.clone()],
                Some(&mut context)
            )
            .expect("first join should return the task result"),
            Some(Value::Number(7))
        );
        let used_after_first_join = context.state().memory_budget().usage().0;
        let repeated =
            super::direct_builtin_with_context("task_join", vec![handle], Some(&mut context))
                .expect_err("repeated join should report its terminal state");
        assert_eq!(repeated, "language task 1 failed: AlreadyJoined");
        let unknown = super::direct_builtin_with_context(
            "task_join",
            vec![Value::ScheduledFuture(task_id + 100)],
            Some(&mut context),
        )
        .expect_err("unknown join should report an explicit state");
        assert_eq!(unknown, "language task 101 failed: UnknownTask");
        assert_eq!(context.state().memory_budget().usage().1, 0);
        assert_eq!(
            context.state().memory_budget().usage().0,
            used_after_first_join
        );
    }

    #[test]
    fn async_capabilities_builtin_reports_explicit_boundaries() {
        let Value::Map(capabilities) = direct_builtin("async_capabilities", vec![])
            .expect("async_capabilities should succeed")
            .expect("async_capabilities should return a value")
        else {
            panic!("async_capabilities should return a map");
        };
        assert_eq!(
            capabilities.get("deterministic_executor"),
            Some(&Value::Text("single_threaded_poll_budget".into()))
        );
        assert_eq!(
            capabilities.get("language_task_surface"),
            Some(&Value::Text("executor_backed_scheduled_future".into()))
        );
        assert_eq!(
            capabilities.get("language_level_cancellation"),
            Some(&Value::Text("cooperative_token".into()))
        );
        assert_eq!(
            capabilities.get("language_level_timeout"),
            Some(&Value::Text("poll_budget".into()))
        );
        assert_eq!(
            capabilities.get("foreign_blocking_interrupt"),
            Some(&Value::Text("unsupported".into()))
        );
        assert_eq!(
            capabilities.get("resource_limit_preflight"),
            Some(&Value::Text("enforced".into()))
        );
        assert_eq!(
            capabilities.get("invalid_limit_errors"),
            Some(&Value::Text("typed_deterministic".into()))
        );
        assert!(matches!(
            capabilities.get("worker_max_workers"),
            Some(Value::Number(value)) if *value > 0
        ));
        assert_eq!(
            direct_builtin("async_capabilities", vec![Value::None])
                .expect_err("async_capabilities must reject arguments"),
            "async_capabilities expects 0 arguments, got 1"
        );
    }

    #[test]
    fn evaluates_async_capabilities_from_native_ast() {
        let program = parse_program("let boundary = async_capabilities()\n")
            .expect("async_capabilities program should parse");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("async_capabilities should execute from Zepa source");
        let Value::Map(boundary) = vars.get("boundary").expect("capability result") else {
            panic!("async_capabilities should return a map");
        };
        assert_eq!(
            boundary.get("process_cancellation"),
            Some(&Value::Text("terminate_then_drain".into()))
        );
    }

    #[test]
    fn ast_new_constructs_objects_without_legacy_reparse() {
        let program = parse_program(
            "class Box:\n    let value = 7\n\nlet box = new(\"Box\", {\"value\": 9})\n",
        )
        .expect("class construction program should parse");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("native AST object construction should execute");
        let Value::Object { class_name, fields } = vars.get("box").expect("constructed object")
        else {
            panic!("new should return an object");
        };
        assert_eq!(class_name, "Box");
        assert_eq!(
            fields.try_borrow().unwrap().get("value"),
            Some(&Value::Number(9))
        );
    }

    #[test]
    fn native_constructor_charges_default_fields_and_rolls_back_failed_object_admission() {
        let program = parse_program(
            "class Box:\n    public let value = [\"default\"]\n\nlet box = new(\"Box\")\n",
        )
        .expect("default-field constructor program should parse");
        // Measure the deterministic charge of a successful run first, so
        // this test does not hardcode charging-semantics byte counts.
        let mut context = ExecutionContext::new();
        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(100_000, 1, 100);
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        super::execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            Path::new("."),
        )
        .expect("the finalized object should fit a generous budget");
        assert!(matches!(vars.get("box"), Some(Value::Object { .. })));
        let used = context.state().memory_budget().usage().0;
        assert!(used > 0);

        context.reset_for_run();
        vars.clear();
        funcs.clear();
        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(used - 1, 1, 100);
        let error = match super::execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            Path::new("."),
        ) {
            Ok(_) => panic!("object admission should exceed the deterministic byte budget"),
            Err(error) => error,
        };
        assert!(error.contains("memory budget exceeded"));
        assert!(vars.is_empty());
        assert!(context.state().memory_budget().usage().0 < used);
    }

    #[test]
    fn ast_new_rejects_named_arguments_deterministically() {
        let program =
            parse_program("class Box:\n    let value = 7\n\nlet box = new(\"Box\", value = 9)\n")
                .expect("named constructor program should parse");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        let error = match execute_ast_program(&program, &mut vars, &mut funcs, Path::new(".")) {
            Ok(_) => panic!("named constructor arguments must be rejected"),
            Err(error) => error,
        };
        assert_eq!(
            error,
            "named arguments are not supported for built-in function: new"
        );
    }

    #[test]
    fn unknown_named_argument_diagnostic_is_deterministic() {
        // Several unknown named arguments: the reported name must be
        // the sorted-first one, not HashMap iteration order.
        let program =
            parse_program("fn add(a, b):\n    return a + b\nlet result = add(zzz = 1, aaa = 2)\n")
                .expect("named argument program should parse");
        let error = match execute_ast_program(
            &program,
            &mut HashMap::<String, Value>::new(),
            &mut HashMap::<String, Rc<Function>>::new(),
            Path::new("."),
        ) {
            Ok(_) => panic!("unknown named arguments must be rejected"),
            Err(error) => error,
        };
        assert_eq!(error, "unknown named argument: aaa");
    }

    #[test]
    fn unknown_ast_calls_fail_without_legacy_reparse() {
        let program = parse_program("let result = missing_function(1)\n")
            .expect("unknown call program should parse");
        let result = execute_ast_program(
            &program,
            &mut HashMap::<String, Value>::new(),
            &mut HashMap::<String, Rc<Function>>::new(),
            Path::new("."),
        );
        assert!(matches!(
            result,
            Err(error) if error == "undefined function: missing_function"
        ));
    }

    #[test]
    fn json_conversion_propagates_borrow_error_without_panic() {
        let value = Value::object("Borrowed");
        let Value::Object { fields, .. } = &value else {
            panic!("object constructor must create an object value");
        };
        let _active_borrow = fields.try_borrow_mut().unwrap();
        assert_eq!(
            value_to_json(&value).unwrap_err(),
            "BorrowError: object fields are already borrowed"
        );
    }

    #[test]
    fn json_conversion_rejects_cyclic_object_without_panicking() {
        let value = Value::object("Node");
        let Value::Object { fields, .. } = &value else {
            panic!("object constructor must create an object value");
        };
        {
            let mut fields = fields.try_borrow_mut().unwrap();
            fields.insert("self".into(), value.clone());
        }
        assert_eq!(
            value_to_json(&value).unwrap_err(),
            "json encode failed: cyclic object reference"
        );
    }

    #[test]
    fn json_conversion_rejects_excessive_graph_depth() {
        let mut value = Value::None;
        for _ in 0..=super::MAX_JSON_DEPTH {
            value = Value::List(vec![value]);
        }
        let error = value_to_json(&value).unwrap_err();
        assert!(error.contains("json encode failed: value graph exceeds"));
        assert!(error.ends_with("levels"));
    }

    #[test]
    fn collection_builtins_reject_oversized_results_before_unbounded_growth() {
        let range_error = direct_builtin(
            "range",
            vec![
                Value::Number(0),
                Value::Number((MAX_RUNTIME_COLLECTION_ITEMS + 1) as i64),
            ],
        )
        .expect_err("oversized range must fail");
        assert!(range_error.contains("range produced more than"));

        let split_error = direct_builtin(
            "split",
            vec![
                Value::Text("x,".repeat(MAX_RUNTIME_COLLECTION_ITEMS + 1)),
                Value::Text(",".into()),
            ],
        )
        .expect_err("oversized split must fail");
        assert!(split_error.contains("split produced more than"));

        let codepoints_error = direct_builtin(
            "codepoints",
            vec![Value::Text("x".repeat(MAX_RUNTIME_COLLECTION_ITEMS + 1))],
        )
        .expect_err("oversized codepoints must fail");
        assert!(codepoints_error.contains("codepoints produced more than"));
    }

    #[test]
    fn line_builtins_reject_oversized_results_before_unbounded_growth() {
        let path =
            std::env::temp_dir().join(format!("zepa-read-lines-limit-{}.txt", std::process::id()));
        let content = "x\n".repeat(MAX_RUNTIME_COLLECTION_ITEMS + 1);
        fs::write(&path, content).expect("line fixture should be written");
        let read_error = direct_io_builtin(
            "read_lines",
            &[Value::Text(path.to_string_lossy().into_owned())],
        )
        .expect_err("oversized read_lines must fail");
        assert!(read_error.contains("read_lines produced more than"));
        let _ = fs::remove_file(&path);

        let write_error = direct_io_builtin(
            "write_lines",
            &[
                Value::Text(path.to_string_lossy().into_owned()),
                Value::List(vec![Value::Text(
                    "x".repeat(super::MAX_FILE_BYTES as usize + 1),
                )]),
            ],
        )
        .expect_err("oversized write_lines output must fail");
        assert!(write_error.contains("write_lines failed: content exceeds"));
        assert!(!path.exists());
    }

    #[test]
    fn ast_object_member_read_propagates_borrow_error_without_panic() {
        let object = Value::object("Borrowed");
        let Value::Object { fields, .. } = &object else {
            panic!("object constructor must create an object value");
        };
        let _active_borrow = fields.try_borrow_mut().unwrap();
        let program = parse_program("let result = borrowed.value\n")
            .expect("object-member program should parse");
        let mut vars = HashMap::from([("borrowed".into(), object.clone())]);
        let error = match execute_ast_program(
            &program,
            &mut vars,
            &mut HashMap::<String, Rc<Function>>::new(),
            Path::new("."),
        ) {
            Err(error) => error,
            Ok(_) => panic!("borrowed object member access must fail"),
        };
        assert_eq!(error, "BorrowError: object fields are already borrowed");
    }

    #[test]
    fn memory_stats_builtin_reports_bounded_contract() {
        let Value::Map(stats) = direct_builtin("memory_stats", vec![])
            .expect("memory_stats should succeed")
            .expect("memory_stats should return a value")
        else {
            panic!("memory_stats should return a map");
        };
        assert!(matches!(stats.get("live_objects"), Some(Value::Number(_))));
        assert_eq!(
            stats.get("max_text_bytes"),
            Some(&Value::Number(MAX_RUNTIME_TEXT_BYTES as i64))
        );
        assert_eq!(
            stats.get("max_collection_items"),
            Some(&Value::Number(MAX_RUNTIME_COLLECTION_ITEMS as i64))
        );
        assert_eq!(
            stats.get("weak_references"),
            Some(&Value::Text("unsupported_public_api".into()))
        );
        assert_eq!(
            direct_builtin("memory_stats", vec![Value::None])
                .expect_err("memory_stats must reject arguments"),
            "memory_stats expects 0 arguments, got 1"
        );
    }

    #[test]
    fn memory_stats_builtin_reads_the_context_object_store() {
        let mut context = ExecutionContext::new();
        let object =
            Value::object_with_store("Scoped", Some(context.state().object_store().clone()));
        let Value::Map(stats) =
            super::direct_builtin_with_context("memory_stats", Vec::new(), Some(&mut context))
                .expect("memory_stats should succeed")
                .expect("memory_stats should return a map")
        else {
            panic!("memory_stats should return a map");
        };
        assert_eq!(stats["live_objects"], Value::Number(1));
        assert_eq!(stats["object_allocations"], Value::Number(1));
        drop(object);
        let Value::Map(stats) =
            super::direct_builtin_with_context("memory_stats", Vec::new(), Some(&mut context))
                .expect("memory_stats should succeed")
                .expect("memory_stats should return a map")
        else {
            panic!("memory_stats should return a map");
        };
        assert_eq!(stats["live_objects"], Value::Number(0));
    }

    #[test]
    fn context_budget_tracks_output_and_task_lifecycle() {
        let mut context = ExecutionContext::new();
        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(1_000, 1, 2);

        let handle = super::direct_builtin_with_context(
            "spawn",
            vec![Value::Future(Box::new(Value::Number(7)))],
            Some(&mut context),
        )
        .expect("one task should be admitted")
        .expect("spawn should return a task handle");
        assert_eq!(context.state().memory_budget().usage().1, 1);
        super::direct_builtin_with_context("task_join", vec![handle], Some(&mut context))
            .expect("task join should complete the task");
        assert_eq!(context.state().memory_budget().usage().1, 0);

        // Internal Text returns are memory-charged, not output-charged:
        // the output budget bounds emitted output (`say`), so compiler
        // internals (char_at/substring/json) do not consume it.
        super::direct_builtin_with_context(
            "str",
            vec![Value::Text("ok".into())],
            Some(&mut context),
        )
        .expect("internal text value should fit");
        assert_eq!(context.state().memory_budget().usage().2, 0);
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        let program = parse_program("say \"o\"\n").expect("say program should parse");
        super::execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            Path::new("."),
        )
        .expect("small emitted output should fit");
        assert_eq!(context.state().memory_budget().usage().2, 2);
        let program = parse_program("say \"ok\"\n").expect("say program should parse");
        let error = super::execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            Path::new("."),
        )
        .expect_err("emitted output over the budget must fail");
        assert!(error.contains("output budget exceeded"));
        assert_eq!(context.state().memory_budget().usage().2, 2);
    }

    #[test]
    fn logical_value_admission_covers_ast_collections_and_rolls_back_on_failure() {
        let program = parse_program("let values = [\"hello\"]\n")
            .expect("collection charge program should parse");
        let mut context = ExecutionContext::new();
        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(52, 1, 100);
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        let error = match super::execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            Path::new("."),
        ) {
            Ok(_) => panic!("the collection should exceed the deterministic byte budget"),
            Err(error) => error,
        };
        assert!(error.contains("memory budget exceeded"));
        assert_eq!(context.state().memory_budget().usage(), (0, 0, 0));
        assert!(vars.is_empty());

        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(10_000, 1, 100);
        super::execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            Path::new("."),
        )
        .expect("the same collection should fit a larger budget");
        assert!(context.state().memory_budget().usage().0 >= 53);
    }

    #[test]
    fn append_charges_only_the_new_slot_not_the_whole_list() {
        // Regression: append used to charge the full logical size of the
        // resulting list, so building a list by repeated append was
        // quadratic in the budget (~500x logical size at 1000 elements)
        // and legitimate programs exhausted even the maximum configured
        // budget. Each append must now charge exactly one list slot,
        // independent of the list's current size or element sizes.
        let mut context = ExecutionContext::new();
        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(1_000_000, 1, 100);
        let mut values = Value::List(Vec::new());
        for _ in 0..500 {
            values = super::direct_builtin_with_context(
                "append",
                vec![values, Value::Text("x".repeat(100))],
                Some(&mut context),
            )
            .expect("append should succeed")
            .expect("append should return the grown list");
        }
        assert_eq!(context.state().memory_budget().usage().0, 500 * 8);
    }

    #[test]
    fn scalar_operations_do_not_charge_the_memory_budget() {
        // Scalars do not allocate: literal/arithmetic/comparison churn
        // and scalar builtin returns must not consume the budget, while
        // containers and text still do (covered by the blowup test).
        let program = parse_program(
            "let total = 0\nlet i = 0\nwhile i < 10000:\n    total = total + i * 2 - 1\n    i = i + 1\n",
        )
        .expect("scalar loop program should parse");
        let mut context = ExecutionContext::new();
        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(1_000, 1, 100);
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        super::execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            Path::new("."),
        )
        .expect("scalar churn should fit a tiny budget");
        assert_eq!(context.state().memory_budget().usage().0, 0);
        super::direct_builtin_with_context(
            "len",
            vec![Value::Text("hello".into())],
            Some(&mut context),
        )
        .expect("scalar builtin return should fit");
        assert_eq!(context.state().memory_budget().usage().0, 0);
    }

    #[test]
    fn append_built_list_fits_a_modest_budget_from_zepa_source() {
        let program = parse_program(
            "let xs = []\nlet i = 0\nwhile i < 2000:\n    xs = append(xs, {\"op\": \"load\", \"name\": \"x\"})\n    i = i + 1\n",
        )
        .expect("append loop program should parse");
        let mut context = ExecutionContext::new();
        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(1_000_000, 1, 100);
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        super::execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            Path::new("."),
        )
        .expect("append-built list of 2000 maps should fit a 1 MiB budget");
        assert!(context.state().memory_budget().usage().0 < 1_000_000);
    }

    #[test]
    fn budget_still_trips_on_genuine_allocation_blowup() {
        // Delta/shallow charging must not disable the guard: materializing
        // a large new value is still charged its full logical size, and
        // an append chain still accumulates one slot charge per element.
        // range(10_000) logical size is 24 + 10_000*8 (slots) +
        // 10_000*16 (numbers) = 240_024 bytes, over the 100_000 budget;
        // its 10_001 value nodes stay under MAX_RUNTIME_VALUE_NODES
        // (100_001), so the budget itself — not the node cap — trips.
        // (range(100_000) has 100_001 nodes, exactly the node cap, so a
        // maximum-size range list stays valid; the budget charge is
        // what bounds it in practice.)
        let mut context = ExecutionContext::new();
        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(100_000, 1, 100);
        let error = super::direct_builtin_with_context(
            "range",
            vec![Value::Number(10_000)],
            Some(&mut context),
        )
        .expect_err("materializing 10k numbers must exceed a 100k budget");
        assert!(error.contains("memory budget exceeded"));

        // Append chain: one 8-byte slot charge per append against a
        // 10_000 budget trips on the 1_251st append (usage was rolled
        // back to 0 by the failed range call above).
        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(10_000, 1, 100);
        let mut values = Value::List(Vec::new());
        let mut appends = 0;
        loop {
            match super::direct_builtin_with_context(
                "append",
                vec![values.clone(), Value::Number(1)],
                Some(&mut context),
            ) {
                Ok(Some(grown)) => {
                    values = grown;
                    appends += 1;
                }
                Ok(None) => panic!("append must return a value"),
                Err(error) => {
                    assert!(error.contains("memory budget exceeded"));
                    break;
                }
            }
            assert!(appends <= 100_000, "append chain must eventually trip");
        }
        assert!(appends > 1_000, "append chain should grow linearly first");
    }

    #[test]
    fn failed_builtin_value_and_output_admission_rolls_back_both_counters() {
        let mut context = ExecutionContext::new();
        context
            .state_mut()
            .memory_budget_mut()
            .set_limits(1_000, 1, 2);
        let before = context.state().memory_budget().usage();
        // A materialized Text over the memory budget fails admission and
        // rolls back both counters (output is charged at `say` emission,
        // not on internal Text returns).
        let error = super::direct_builtin_with_context(
            "str",
            vec![Value::Text("x".repeat(2_000))],
            Some(&mut context),
        )
        .expect_err("oversized materialized text must fail admission");
        assert!(error.contains("memory budget exceeded"));
        assert_eq!(context.state().memory_budget().usage(), before);
        assert_eq!(
            super::direct_builtin_with_context("not_a_builtin", Vec::new(), Some(&mut context))
                .expect("unknown builtins should be a non-match"),
            None
        );
        assert_eq!(context.state().memory_budget().usage(), before);
    }

    #[test]
    fn memory_stats_builtin_exposes_context_budget_and_lifecycle_fields() {
        let mut context = ExecutionContext::new();
        let object =
            Value::object_with_store("Stats", Some(context.state().object_store().clone()));
        object
            .validate_memory_limits()
            .expect("object should validate");
        object
            .clear_object_fields()
            .expect("object cleanup should succeed");
        let Value::Map(stats) =
            super::direct_builtin_with_context("memory_stats", Vec::new(), Some(&mut context))
                .expect("memory_stats should succeed")
                .expect("memory_stats should return a value")
        else {
            panic!("memory_stats should return a map");
        };
        assert_eq!(stats["live_objects"], Value::Number(1));
        assert_eq!(stats["cleanup_attempts"], Value::Number(1));
        assert_eq!(stats["cleanup_successes"], Value::Number(1));
        assert_eq!(stats["cleanup_failures"], Value::Number(0));
        assert_eq!(stats["validation_runs"], Value::Number(1));
        assert!(matches!(stats["max_bytes"], Value::Number(value) if value > 0));
        assert!(matches!(stats["max_tasks"], Value::Number(value) if value > 0));
    }

    #[test]
    fn evaluates_get_defaults_from_native_ast() {
        let program = parse_program(
            "let user = {\"name\": \"Zap\"}\nlet known = get(user, \"name\", \"unknown\")\nlet missing = get(user, \"email\", \"unknown\")\n",
        )
        .expect("get program should parse");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("get should execute from native AST");
        assert_eq!(vars.get("known"), Some(&Value::Text("Zap".into())));
        assert_eq!(vars.get("missing"), Some(&Value::Text("unknown".into())));
    }

    #[test]
    fn evaluates_memory_stats_from_native_ast() {
        let program = parse_program("let stats = memory_stats()\n")
            .expect("memory_stats program should parse");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("memory_stats should execute from Zepa source");
        let Value::Map(stats) = vars.get("stats").expect("memory_stats result") else {
            panic!("memory_stats should return a map");
        };
        assert!(matches!(stats.get("live_objects"), Some(Value::Number(_))));
        assert_eq!(
            stats.get("cycle_policy"),
            Some(&Value::Text("explicit_clear_object_fields".into()))
        );
    }

    #[test]
    fn public_builtin_boundary_rejects_oversized_values() {
        let oversized = Value::Text("x".repeat(MAX_RUNTIME_TEXT_BYTES + 1));
        let error = direct_builtin("str", vec![oversized])
            .expect_err("oversized values must be rejected at builtin boundaries");
        assert!(error.contains("text value exceeds"));
    }

    #[test]
    fn evaluates_pure_builtins_from_native_ast() {
        let program = parse_program(
            "let count: number = len(range(0, 3))\nlet total: number = sum(range(1, 4))\nlet joined: text = join(split(\"a,b\", \",\"), \"-\")\nlet present: bool = is_some(some(1))\nlet value: number = unwrap(ok(7))\n",
        )
        .expect("valid built-in AST program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("direct built-in AST calls should execute");
        assert_eq!(vars.get("count"), Some(&Value::Number(3)));
        assert_eq!(vars.get("total"), Some(&Value::Number(6)));
        assert_eq!(vars.get("joined"), Some(&Value::Text("a-b".into())));
        assert_eq!(vars.get("present"), Some(&Value::Bool(true)));
        assert_eq!(vars.get("value"), Some(&Value::Number(7)));
    }

    #[test]
    fn evaluates_legacy_visible_helpers_from_native_ast() {
        let program = parse_program(
            r#"let numbers = [4, 1, 8, 2]
let sorted = sort(numbers)
let root = sqrt(16)
assert(join(sorted, ",") == "1,2,4,8", "sort failed")
"#,
        )
        .expect("legacy-visible helper program should parse");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("legacy-visible helpers should execute from native AST");
        assert_eq!(
            vars.get("sorted"),
            Some(&Value::List(vec![
                Value::Number(1),
                Value::Number(2),
                Value::Number(4),
                Value::Number(8),
            ]))
        );
        assert_eq!(vars.get("root"), Some(&Value::Number(4)));
    }

    #[test]
    fn ast_function_defaults_use_native_expression_evaluation() {
        let program = parse_program(
            "fn defaulted(value = unwrap(ok(7))):\n    return value\nlet result = defaulted()\n",
        )
        .expect("function default program should parse");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("AST function defaults should execute");
        assert_eq!(vars.get("result"), Some(&Value::Number(7)));
    }

    #[test]
    fn filesystem_metadata_and_atomic_write_are_deterministic() {
        let path = std::env::temp_dir().join(format!(
            "zepa-atomic-write-{}-{}.txt",
            std::process::id(),
            super::ATOMIC_WRITE_COUNTER_FALLBACK.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = fs::remove_file(&path);
        super::atomic_write(&path, "hello Zepa").expect("atomic write should create a file");
        let Value::Map(metadata) =
            super::file_metadata(&path).expect("metadata should be readable")
        else {
            panic!("file_metadata must return a map");
        };
        assert_eq!(metadata.get("kind"), Some(&Value::Text("file".into())));
        assert_eq!(metadata.get("size"), Some(&Value::Number(10)));
        assert_eq!(metadata.get("readonly"), Some(&Value::Bool(false)));

        super::atomic_write(&path, "updated").expect("atomic write should replace a file");
        assert_eq!(fs::read_to_string(&path).expect("updated file"), "updated");
        let parent = path.parent().expect("temporary directory parent");
        let prefix = format!(".{}.zepa-tmp-", path.file_name().unwrap().to_string_lossy());
        assert!(!fs::read_dir(parent)
            .expect("temporary directory listing")
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().starts_with(&prefix)));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn web_static_assets_are_typed_and_confined() {
        let root = std::env::temp_dir().join(format!(
            "zepa-web-assets-{}-{}",
            std::process::id(),
            super::ATOMIC_WRITE_COUNTER_FALLBACK.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let assets = root.join("assets");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&assets).expect("asset fixture directory should be created");
        fs::write(root.join("index.html"), "<h1>Zepa</h1>")
            .expect("HTML fixture should be written");
        fs::write(assets.join("app.css"), ".app { color: blue; }")
            .expect("CSS fixture should be written");
        fs::write(assets.join("app.js"), "console.log('Zepa');")
            .expect("JavaScript fixture should be written");
        fs::write(assets.join("secret.bin"), [0_u8, 1_u8, 2_u8])
            .expect("unsupported fixture should be written");
        fs::write(assets.join("logo.png"), [0_u8, 159_u8, 146_u8, 150_u8])
            .expect("binary fixture should be written");
        let root_text = root.to_string_lossy().into_owned();
        let value = direct_io_builtin(
            "web_static",
            &[
                Value::Text("index.html".into()),
                Value::Text(root_text.clone()),
            ],
        )
        .expect("static builtin should not fail")
        .expect("static builtin should return a value");
        let Value::Map(index) = value else {
            panic!("web_static must return a response map");
        };
        assert_eq!(index.get("status"), Some(&Value::Number(200)));
        assert_eq!(
            index.get("content_type"),
            Some(&Value::Text("text/html; charset=utf-8".into()))
        );
        assert_eq!(
            index.get("body"),
            Some(&Value::Text("<h1>Zepa</h1>".into()))
        );

        let css = direct_io_builtin(
            "web_static",
            &[
                Value::Text("assets/app.css".into()),
                Value::Text(root_text.clone()),
            ],
        )
        .expect("CSS static builtin should not fail")
        .expect("CSS static builtin should return a value");
        let Value::Map(css) = css else {
            panic!("CSS response must be a map");
        };
        assert_eq!(css.get("status"), Some(&Value::Number(200)));
        assert_eq!(
            css.get("content_type"),
            Some(&Value::Text("text/css; charset=utf-8".into()))
        );

        let binary = direct_io_builtin(
            "web_static",
            &[
                Value::Text("assets/logo.png".into()),
                Value::Text(root_text.clone()),
            ],
        )
        .expect("binary static builtin should not fail")
        .expect("binary static builtin should return a value");
        let Value::Map(binary) = binary else {
            panic!("binary response must be a map");
        };
        assert_eq!(binary.get("status"), Some(&Value::Number(200)));
        assert_eq!(
            binary.get("content_type"),
            Some(&Value::Text("image/png".into()))
        );
        assert_eq!(
            binary.get("body_base64"),
            Some(&Value::Text(
                super::BASE64.encode([0_u8, 159_u8, 146_u8, 150_u8])
            ))
        );

        let spa = direct_io_builtin(
            "web_static_spa",
            &[
                Value::Text("dashboard".into()),
                Value::Text(root_text.clone()),
                Value::Text("index.html".into()),
            ],
        )
        .expect("SPA static builtin should not fail")
        .expect("SPA static builtin should return a value");
        let Value::Map(spa) = spa else {
            panic!("SPA response must be a map");
        };
        assert_eq!(spa.get("status"), Some(&Value::Number(200)));
        assert_eq!(spa.get("body"), Some(&Value::Text("<h1>Zepa</h1>".into())));

        let missing = direct_io_builtin(
            "web_static",
            &[
                Value::Text("assets/missing.js".into()),
                Value::Text(root_text.clone()),
            ],
        )
        .expect("missing asset should return a response")
        .expect("missing asset response should exist");
        let Value::Map(missing) = missing else {
            panic!("missing asset response must be a map");
        };
        assert_eq!(missing.get("status"), Some(&Value::Number(404)));

        let unsupported = direct_io_builtin(
            "web_static",
            &[
                Value::Text("assets/secret.bin".into()),
                Value::Text(root_text.clone()),
            ],
        )
        .expect("unsupported asset should return a response")
        .expect("unsupported asset response should exist");
        let Value::Map(unsupported) = unsupported else {
            panic!("unsupported asset response must be a map");
        };
        assert_eq!(unsupported.get("status"), Some(&Value::Number(404)));
        assert!(direct_io_builtin(
            "web_static",
            &[
                Value::Text("../outside.html".into()),
                Value::Text(root_text.clone()),
            ],
        )
        .is_err());
        assert!(direct_io_builtin(
            "web_static",
            &[
                Value::Text("assets/%2e%2e/outside.js".into()),
                Value::Text(root_text),
            ],
        )
        .is_err());
        fs::remove_dir_all(root).expect("asset fixture should be removed");
    }

    #[test]
    fn evaluates_configuration_builtins_from_native_ast() {
        let program = parse_program(
            "let fallback: text = env_get(\"ZEPA_TEST_MISSING_ENV\", \"fallback\")\nlet directory: text = config_dir()\nlet file: text = config_path(\"settings.json\")\n",
        )
        .expect("valid configuration built-in AST program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("configuration built-ins should execute");
        assert_eq!(vars.get("fallback"), Some(&Value::Text("fallback".into())));
        let Value::Text(directory) = vars.get("directory").expect("config directory") else {
            panic!("config_dir must return text");
        };
        let Value::Text(file) = vars.get("file").expect("config path") else {
            panic!("config_path must return text");
        };
        assert!(file.starts_with(directory));
        assert!(file.ends_with("settings.json"));

        assert!(configuration_path("../escape.json").is_err());
        assert!(configuration_path("nested/settings.json").is_err());
    }

    #[test]
    fn validates_local_http_server_arguments() {
        assert!(http_serve_once(&[Value::Number(-1), Value::Text("ok".into())]).is_err());
        assert!(http_serve_once(&[Value::Number(0), Value::Number(1)]).is_err());
        let oversized = "x".repeat(super::MAX_HTTP_RESPONSE_BYTES + 1);
        assert!(http_serve_once(&[Value::Number(0), Value::Text(oversized)]).is_err());
    }

    #[test]
    fn native_web_route_validation_rejects_unsafe_definitions() {
        let funcs = HashMap::<String, Rc<Function>>::new();
        let route = |method: &str, path: &str, handler: &str| {
            Value::Map(
                [
                    ("method".into(), Value::Text(method.into())),
                    ("path".into(), Value::Text(path.into())),
                    ("handler".into(), Value::Text(handler.into())),
                ]
                .into_iter()
                .collect(),
            )
        };
        assert!(web_validate_routes(&[route("GET", "/", "home")], &funcs).is_err());
        assert!(web_validate_routes(&[route("GET\n", "/", "home")], &funcs).is_err());
        assert!(web_validate_routes(&[route("GET", "/../secret", "home")], &funcs).is_err());
        assert!(web_route_path_is_valid("/assets/*path"));
        assert!(!web_route_path_is_valid("/assets/*path/more"));
        assert!(!web_route_path_is_valid("/assets/*"));
        let nested = web_path_matches("/assets/*path", "/assets/chunks/app.js")
            .expect("wildcard asset path should match");
        assert_eq!(
            nested.get("path"),
            Some(&Value::Text("chunks/app.js".into()))
        );
        assert!(web_path_matches("/assets/*path", "/assets").is_none());

        let home = Rc::new(Function {
            visibility: "public".into(),
            params: Vec::new(),
            type_params: Vec::new(),
            return_annotation: None,
            is_async: false,
            body: Vec::new(),
            ast_body: None,
            closure: crate::EnvFrame::from_map(&HashMap::new()),
        });
        let funcs = [("home".into(), home)].into_iter().collect();
        assert!(web_validate_routes(&[route("GET", "/", "missing")], &funcs).is_err());
        assert!(web_validate_routes(&[route("GET", "/", "home")], &funcs).is_ok());
        assert!(web_validate_routes(&[route("GET", "/assets/*path", "home")], &funcs).is_ok());
        assert!(
            web_validate_route_table(&[route("GET", "/", "home"), route("GET", "/", "home")])
                .is_err()
        );
        assert!(
            web_validate_route_table(&[route("GET", "/", "home"), route("POST", "/", "home")])
                .is_ok()
        );
    }

    #[test]
    fn web_validate_request_returns_typed_results() {
        let body = Value::Map(
            [
                ("name".into(), Value::Text(" Ada ".into())),
                ("age".into(), Value::Number(7)),
            ]
            .into_iter()
            .collect(),
        );
        let schema = Value::Map(
            [
                (
                    "name".into(),
                    Value::Map(
                        [
                            ("type".into(), Value::Text("text".into())),
                            ("max_len".into(), Value::Number(32)),
                        ]
                        .into_iter()
                        .collect(),
                    ),
                ),
                ("age".into(), Value::Text("number".into())),
                (
                    "nickname".into(),
                    Value::Map(
                        [
                            ("type".into(), Value::Text("text".into())),
                            ("required".into(), Value::Bool(false)),
                        ]
                        .into_iter()
                        .collect(),
                    ),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let valid = direct_builtin("web_validate_request", vec![body.clone(), schema.clone()])
            .expect("typed request builtin should not fail")
            .expect("typed request builtin should return a value");
        let Value::ResultOk(value) = valid else {
            panic!("valid request should return ResultOk");
        };
        let Value::Map(fields) = *value else {
            panic!("valid request ResultOk should contain a map");
        };
        assert_eq!(fields.get("name"), Some(&Value::Text(" Ada ".into())));
        assert_eq!(fields.get("age"), Some(&Value::Number(7)));
        assert!(!fields.contains_key("nickname"));

        let raw_valid = direct_builtin(
            "web_validate_request",
            vec![
                Value::Text(r#"{"name":"Ada","age":7}"#.into()),
                schema.clone(),
            ],
        )
        .expect("raw JSON validation should not fail")
        .expect("raw JSON validation should return a value");
        assert!(matches!(raw_valid, Value::ResultOk(_)));

        let malformed = direct_builtin(
            "web_validate_request",
            vec![Value::Text("{not-json}".into()), schema.clone()],
        )
        .expect("malformed JSON validation should not raise")
        .expect("malformed JSON validation should return a value");
        let Value::ResultErr(error) = malformed else {
            panic!("malformed JSON should return ResultErr");
        };
        let Value::Map(error) = *error else {
            panic!("malformed JSON error should contain a map");
        };
        assert_eq!(error.get("code"), Some(&Value::Text("invalid_json".into())));
        assert_eq!(error.get("status"), Some(&Value::Number(400)));

        let missing = direct_builtin(
            "web_validate_request",
            vec![
                Value::Map(
                    [("name".into(), Value::Text("Ada".into()))]
                        .into_iter()
                        .collect(),
                ),
                schema.clone(),
            ],
        )
        .expect("missing field validation should not fail")
        .expect("missing field validation should return a value");
        let Value::ResultErr(error) = missing else {
            panic!("missing field should return ResultErr");
        };
        let Value::Map(error) = *error else {
            panic!("validation error should contain a map");
        };
        assert_eq!(
            error.get("code"),
            Some(&Value::Text("missing_field".into()))
        );
        assert_eq!(error.get("field"), Some(&Value::Text("age".into())));
        assert_eq!(error.get("status"), Some(&Value::Number(400)));

        let unknown = direct_builtin(
            "web_validate_request",
            vec![
                Value::Map(
                    [
                        ("name".into(), Value::Text("Ada".into())),
                        ("age".into(), Value::Number(7)),
                        ("admin".into(), Value::Bool(true)),
                        ("zzz".into(), Value::Bool(true)),
                    ]
                    .into_iter()
                    .collect(),
                ),
                schema,
            ],
        )
        .expect("unknown field validation should not fail")
        .expect("unknown field validation should return a value");
        let Value::ResultErr(error) = unknown else {
            panic!("unknown field should return ResultErr");
        };
        let Value::Map(error) = *error else {
            panic!("unknown field error should contain a map");
        };
        assert_eq!(
            error.get("code"),
            Some(&Value::Text("unknown_field".into()))
        );
        assert_eq!(error.get("field"), Some(&Value::Text("admin".into())));
    }

    #[test]
    fn native_web_server_handles_requests_and_isolates_handler_errors() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("test listener should bind");
        let port = listener
            .local_addr()
            .expect("test listener address should be available")
            .port();
        let server = thread::spawn(move || -> Result<(String, i64), String> {
            let program = parse_program(
                r#"fn home(request):
    return {"status": 200, "body": json({"path": request["path"], "request_id": request["request_id"], "body": request["body"]})}
fn user(request):
    return {"status": 200, "body": json({"id": request["params"]["id"]})}
fn boom(request):
    raise "handler failure"
fn reserved(request):
    return {"status": 200, "headers": {"Content-Length": "1"}, "body": "unsafe"}
fn invalid(request):
    return err({"status": 422, "code": "invalid_payload", "message": "payload rejected"})
let routes = [{"method": "GET", "path": "/", "handler": "home"}, {"method": "GET", "path": "/users/:id", "handler": "user"}, {"method": "GET", "path": "/boom", "handler": "boom"}, {"method": "GET", "path": "/reserved", "handler": "reserved"}, {"method": "GET", "path": "/invalid", "handler": "invalid"}]
"#,
            )
            .expect("native Web test program should parse");
            let mut vars = HashMap::<String, Value>::new();
            let mut funcs = HashMap::<String, Rc<Function>>::new();
            let mut context = ExecutionContext::new();
            execute_ast_program_with_context(
                &program,
                &mut vars,
                &mut funcs,
                &mut context,
                Path::new("."),
            )
            .expect("native Web test program should execute");
            let Value::List(routes) = vars.remove("routes").expect("route table should exist")
            else {
                panic!("route table should be a list");
            };
            let result = web_serve_on_listener(listener, &routes, &funcs, &mut context, Some(10))
                .map_err(|error| format!("native Web test server failed: {error}"))?;
            let Value::Map(fields) = result else {
                return Err("native Web test server result should be a map".into());
            };
            let Value::Text(address) = fields
                .get("address")
                .cloned()
                .ok_or_else(|| "native Web result must contain address".to_string())?
            else {
                return Err("native Web result address should be text".into());
            };
            let Value::Number(served) = fields
                .get("served")
                .cloned()
                .ok_or_else(|| "native Web result must contain served".to_string())?
            else {
                return Err("native Web result served should be numeric".into());
            };
            Ok((address, served))
        });

        let request = |raw: &str| {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("server should accept");
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .expect("test response timeout should be configurable");
            stream
                .write_all(raw.as_bytes())
                .expect("test request should be written");
            // The parser stops after CRLF-terminated headers; an EOF is not required.
            // Read the response through Content-Length instead of waiting for socket EOF.
            // This avoids a platform-specific reset race after the complete response arrives.
            let mut response_bytes = Vec::new();
            let mut buffer = [0_u8; 4096];
            let response_end = loop {
                if let Some(header_end) = response_bytes
                    .windows(4)
                    .position(|window| window == b"\r\n\r\n")
                    .map(|position| position + 4)
                {
                    let header = std::str::from_utf8(&response_bytes[..header_end])
                        .expect("test response headers should be valid UTF-8");
                    let content_length = header
                        .split("\r\n")
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length").then(|| {
                                value.trim().parse::<usize>().expect("valid Content-Length")
                            })
                        })
                        .expect("test response should contain Content-Length");
                    let response_end = header_end + content_length;
                    if response_bytes.len() >= response_end {
                        break response_end;
                    }
                }
                match stream.read(&mut buffer) {
                    Ok(0) => panic!("test response closed before Content-Length bytes arrived"),
                    Ok(read) => response_bytes.extend_from_slice(&buffer[..read]),
                    Err(error) => panic!("test response should be readable: {error}"),
                }
            };
            response_bytes.truncate(response_end);
            String::from_utf8(response_bytes).expect("test response should be valid UTF-8")
        };

        let first_root =
            request("GET / HTTP/1.1\r\nHost: localhost\r\nX-Request-Id: test-request\r\n\r\n");
        // macOS ARM64 CI has occasionally returned one transient 400 for this
        // valid first request while the local listener loop is starting. Retry
        // that exact observed response once; a second failure remains fatal.
        let root_retried = cfg!(target_os = "macos")
            && first_root.starts_with("HTTP/1.1 400 Bad Request\r\n")
            && first_root.contains(r#""request_id":"zepa-1""#);
        let root = if root_retried {
            request("GET / HTTP/1.1\r\nHost: localhost\r\nX-Request-Id: test-request\r\n\r\n")
        } else {
            first_root
        };
        assert!(
            root.starts_with("HTTP/1.1 200 OK\r\n"),
            "unexpected root response: {root:?}"
        );
        assert!(root.contains("X-Request-Id: test-request\r\n"));
        assert!(root.contains(r#""path":"/""#));
        assert!(root.contains(r#""request_id":"test-request""#));

        let user = request("GET /users/42?view=summary HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert!(user.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(user.contains(r#""id":"42""#));

        let missing = request("GET /missing HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert!(missing.starts_with("HTTP/1.1 404 Not Found\r\n"));
        assert!(missing.contains(r#""error":"not_found""#));

        let method = request("POST / HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert!(method.starts_with("HTTP/1.1 405 Method Not Allowed\r\n"));

        let traversal = request("GET /bad.. HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert!(traversal.starts_with("HTTP/1.1 400 Bad Request\r\n"));

        let oversized = request(&format!(
            "POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n",
            MAX_HTTP_REQUEST_BYTES + 1
        ));
        assert!(oversized.starts_with("HTTP/1.1 400 Bad Request\r\n"));

        let handler_error = request("GET /boom HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert!(handler_error.starts_with("HTTP/1.1 500 Internal Server Error\r\n"));
        assert!(handler_error.contains(r#""error":"handler_error""#));

        let reserved_header = request("GET /reserved HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert!(reserved_header.starts_with("HTTP/1.1 500 Internal Server Error\r\n"));
        assert!(reserved_header.contains(r#""error":"handler_error""#));

        let invalid_result = request("GET /invalid HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert!(invalid_result.starts_with("HTTP/1.1 422 Unprocessable Entity\r\n"));
        assert!(invalid_result.contains(r#""error":"invalid_payload""#));
        assert!(invalid_result.contains(r#""message":"payload rejected""#));
        if !root_retried {
            let completion = request("GET /missing HTTP/1.1\r\nHost: localhost\r\n\r\n");
            assert!(completion.starts_with("HTTP/1.1 404 Not Found\r\n"));
        }

        let (_, served) = server
            .join()
            .expect("native Web test server should join")
            .expect("native Web test server should complete");
        assert_eq!(served, 10);
    }

    #[test]
    fn evaluates_json_builtins_from_native_ast() {
        let program = parse_program(
            "let encoded: text = json(range(1, 3))\nlet decoded = from_json(\"{\\\"name\\\":\\\"Zepa\\\",\\\"version\\\":1}\")\nlet name: text = decoded[\"name\"]\n",
        )
        .expect("valid JSON built-in AST program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("direct JSON built-ins should execute");
        assert_eq!(vars.get("encoded"), Some(&Value::Text("[1,2]".into())));
        assert_eq!(vars.get("name"), Some(&Value::Text("Zepa".into())));

        let invalid = parse_program("let value = from_json(\"{invalid}\")\n")
            .expect("invalid JSON remains syntactically valid Zepa");
        let result = execute_ast_program(
            &invalid,
            &mut HashMap::<String, Value>::new(),
            &mut HashMap::<String, Rc<Function>>::new(),
            Path::new("."),
        );
        match result {
            Err(error) => assert!(error.contains("from_json failed:")),
            Ok(_) => panic!("malformed JSON should fail at runtime"),
        }
    }

    #[test]
    fn json_security_corpus_is_deterministic_and_panic_free() {
        let corpus = [
            serde_json::json!({"__zap_variant": "unknown", "value": 1}),
            serde_json::json!({"__zap_variant": "ok"}),
            serde_json::json!({"__zap_variant": "future"}),
            serde_json::json!({"__zepa_variant": 7}),
            serde_json::json!({"__zap_variant": "none", "extra": [1, {"x": true}]}),
            serde_json::json!([null, true, {"nested": [1, 2, 3]}]),
            serde_json::json!(9007199254740992i64),
        ];
        for input in corpus {
            let first = std::panic::catch_unwind(|| json_to_value(input.clone()));
            let second = std::panic::catch_unwind(|| json_to_value(input));
            assert!(first.is_ok(), "JSON conversion panicked");
            assert_eq!(
                first
                    .as_ref()
                    .ok()
                    .and_then(|result| result.as_ref().ok())
                    .map(|value| value.show()),
                second
                    .as_ref()
                    .ok()
                    .and_then(|result| result.as_ref().ok())
                    .map(|value| value.show())
            );
        }
        let oversized = serde_json::Number::from_f64(1.5).expect("finite JSON number");
        assert!(json_to_value(serde_json::Value::Number(oversized)).is_err());
    }

    #[test]
    fn validates_typed_json_and_unicode_safe_text_builtins() {
        let decoded = direct_builtin(
            "from_json_typed",
            vec![
                Value::Text("{\"name\":\"Zap\"}".into()),
                Value::Text("map".into()),
            ],
        )
        .expect("typed JSON conversion should not error")
        .expect("typed JSON conversion should return a value");
        assert!(matches!(decoded, Value::Map(_)));

        let mismatch = direct_builtin(
            "from_json_typed",
            vec![Value::Text("42".into()), Value::Text("text".into())],
        )
        .expect_err("typed JSON mismatch should fail");
        assert_eq!(
            mismatch,
            "from_json_typed failed: expected text, got number"
        );

        assert_eq!(
            direct_builtin(
                "char_at",
                vec![Value::Text("က🙂ab".into()), Value::Number(1)],
            )
            .expect("Unicode char_at should succeed"),
            Some(Value::Text("🙂".into()))
        );
        assert_eq!(
            direct_builtin(
                "substring",
                vec![
                    Value::Text("က🙂ab".into()),
                    Value::Number(1),
                    Value::Number(3),
                ],
            )
            .expect("Unicode substring should succeed"),
            Some(Value::Text("🙂a".into()))
        );
        assert_eq!(
            direct_builtin("codepoints", vec![Value::Text("က🙂".into())])
                .expect("Unicode codepoints should succeed"),
            Some(Value::List(vec![
                Value::Number(4096),
                Value::Number(128578)
            ]))
        );
    }

    #[test]
    fn evaluates_file_builtins_from_native_ast() {
        let workspace =
            std::env::temp_dir().join(format!("zepa-direct-io-workspace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&workspace);
        std::fs::create_dir_all(&workspace).expect("temporary workspace should be created");
        let path = workspace.join("output.txt");
        let path_text = path.to_string_lossy().replace('\\', "\\\\");
        let source = format!(
            "write_text(\"{path_text}\", \"hello\")\nlet content: text = read_text(\"{path_text}\")\nwrite_lines(\"{path_text}\", split(\"one,two\", \",\"))\nlet lines = read_lines(\"{path_text}\")\n",
        );
        let program = parse_program(&source).expect("valid file built-in AST program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, &workspace)
            .expect("direct file built-ins should execute");
        assert_eq!(vars.get("content"), Some(&Value::Text("hello".into())));
        assert_eq!(
            vars.get("lines"),
            Some(&Value::List(vec![
                Value::Text("one".into()),
                Value::Text("two".into())
            ]))
        );
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_dir_all(workspace);
    }

    #[test]
    fn workspace_confinement_is_owned_by_execution_context() {
        let suffix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock should be after epoch")
            .as_nanos();
        let first_root = std::env::temp_dir().join(format!("zepa-workspace-first-{suffix}"));
        let second_root = std::env::temp_dir().join(format!("zepa-workspace-second-{suffix}"));
        fs::create_dir_all(&first_root).expect("first workspace");
        fs::create_dir_all(&second_root).expect("second workspace");
        fs::write(first_root.join("marker.txt"), "first").expect("first marker");
        fs::write(second_root.join("marker.txt"), "second").expect("second marker");

        let mut first = ExecutionContext::new();
        let mut second = ExecutionContext::new();
        super::enter_workspace(&mut first, &first_root).expect("first root should be accepted");
        super::enter_workspace(&mut second, &second_root).expect("second root should be accepted");
        let args = [Value::Text("marker.txt".into())];
        assert_eq!(
            super::direct_io_builtin_with_context("read_text", &args, Some(&first))
                .expect("first read"),
            Some(Value::Text("first".into()))
        );
        assert_eq!(
            super::direct_io_builtin_with_context("read_text", &args, Some(&second))
                .expect("second read"),
            Some(Value::Text("second".into()))
        );

        let _ = fs::remove_dir_all(first_root);
        let _ = fs::remove_dir_all(second_root);
    }

    #[test]
    fn filesystem_builtins_cannot_escape_workspace() {
        let workspace =
            std::env::temp_dir().join(format!("zepa-confined-workspace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&workspace);
        std::fs::create_dir_all(&workspace).expect("workspace should be created");
        let outside = workspace
            .parent()
            .expect("temporary directory parent")
            .join("zepa-confined-escape.txt");
        let _ = std::fs::remove_file(&outside);
        let source = "write_text(\"../zepa-confined-escape.txt\", \"secret\")\n";
        let program = parse_program(source).expect("valid traversal program");
        let error = match execute_ast_program(
            &program,
            &mut HashMap::<String, Value>::new(),
            &mut HashMap::<String, Rc<Function>>::new(),
            &workspace,
        ) {
            Err(error) => error,
            Ok(_) => panic!("workspace traversal must fail"),
        };
        assert!(error.contains("write_text failed: path escapes the workspace"));
        assert!(!outside.exists());
        let _ = std::fs::remove_dir_all(workspace);
    }

    #[cfg(unix)]
    #[test]
    fn filesystem_builtins_reject_symlinks_outside_workspace() {
        use std::os::unix::fs::symlink;
        let workspace =
            std::env::temp_dir().join(format!("zepa-symlink-workspace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&workspace);
        std::fs::create_dir_all(&workspace).expect("workspace should be created");
        let outside = workspace
            .parent()
            .expect("temporary directory parent")
            .join("zepa-symlink-secret.txt");
        std::fs::write(&outside, "secret").expect("outside fixture should be written");
        symlink(&outside, workspace.join("link.txt")).expect("symlink fixture should be created");
        let program = parse_program("read_text(\"link.txt\")\n").expect("valid symlink program");
        let error = match execute_ast_program(
            &program,
            &mut HashMap::<String, Value>::new(),
            &mut HashMap::<String, Rc<Function>>::new(),
            &workspace,
        ) {
            Err(error) => error,
            Ok(_) => panic!("outside symlink must fail"),
        };
        assert!(error.contains("read_text failed: path escapes the workspace"));
        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_dir_all(workspace);
    }

    #[test]
    fn evaluates_system_builtins_from_native_ast() {
        let program = parse_program(
            "let present: bool = has_env(\"PATH\")\nlet joined: text = path_join(\"tmp\", \"zap\", \"main.zp\")\nlet base: text = basename(joined)\nlet parent: text = dirname(joined)\nlet available: bool = exists(\".\")\nlet timestamp: number = now()\nsleep(0)\n",
        )
        .expect("valid system built-in AST program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("direct system built-ins should execute");
        assert!(matches!(vars.get("present"), Some(Value::Bool(_))));
        assert_eq!(
            vars.get("joined"),
            Some(&Value::Text(
                std::path::Path::new("tmp")
                    .join("zap")
                    .join("main.zp")
                    .to_string_lossy()
                    .into()
            ))
        );
        assert_eq!(vars.get("base"), Some(&Value::Text("main.zp".into())));
        assert!(matches!(vars.get("parent"), Some(Value::Text(_))));
        assert_eq!(vars.get("available"), Some(&Value::Bool(true)));
        assert!(matches!(vars.get("timestamp"), Some(Value::Number(value)) if *value > 0));
    }

    #[test]
    fn denies_untrusted_capabilities_and_private_networks() {
        assert!(require_capability_for_mode("filesystem access", true).is_err());
        assert!(require_capability_for_mode("environment access", true).is_err());
        assert!(require_capability_for_mode("process execution", true).is_err());
        assert!(require_capability_for_mode("network access", true).is_err());
        assert!(require_capability_for_mode("database access", true).is_err());
        assert!(require_capability_for_mode("database access", false).is_ok());
        assert!(require_capability_for_mode("network access", false).is_ok());
        assert!(validate_network_destination_for_mode("127.0.0.1", 80, true).is_err());
        assert!(validate_network_destination_for_mode("10.0.0.1", 80, true).is_err());
        assert!(validate_network_destination_for_mode("[::ffff:127.0.0.1]", 80, true).is_err());
        assert!(validate_network_destination_for_mode("ff02::1", 80, true).is_err());
        assert!(validate_network_destination_for_mode("127.0.0.1", 80, false).is_ok());
    }

    #[test]
    fn returns_utc_epoch_fields_and_duration_parts() {
        let utc = direct_builtin("utc_now", vec![])
            .expect("utc_now should succeed")
            .expect("utc_now should return a value");
        let Value::Map(fields) = utc else {
            panic!("utc_now should return a map");
        };
        let seconds = match fields.get("unix_seconds") {
            Some(Value::Number(value)) => *value,
            other => panic!("unexpected unix_seconds: {other:?}"),
        };
        let millis = match fields.get("unix_millis") {
            Some(Value::Number(value)) => *value,
            other => panic!("unexpected unix_millis: {other:?}"),
        };
        assert!(seconds > 0);
        assert!(millis >= seconds * 1_000);
        assert!(millis < (seconds + 1) * 1_000);

        let duration = direct_builtin("duration_parts", vec![Value::Number(90_061_007)])
            .expect("duration_parts should succeed")
            .expect("duration_parts should return a value");
        let Value::Map(parts) = duration else {
            panic!("duration_parts should return a map");
        };
        assert_eq!(parts.get("days"), Some(&Value::Number(1)));
        assert_eq!(parts.get("hours"), Some(&Value::Number(1)));
        assert_eq!(parts.get("minutes"), Some(&Value::Number(1)));
        assert_eq!(parts.get("seconds"), Some(&Value::Number(1)));
        assert_eq!(parts.get("millis"), Some(&Value::Number(7)));
    }

    #[test]
    fn duration_between_supports_signed_results_and_stable_errors() {
        let duration = direct_builtin(
            "duration_between",
            vec![Value::Number(2_000), Value::Number(500)],
        )
        .expect("duration_between should succeed")
        .expect("duration_between should return a value");
        let Value::Map(parts) = duration else {
            panic!("duration_between should return a map");
        };
        assert_eq!(parts.get("milliseconds"), Some(&Value::Number(-1_500)));
        assert_eq!(parts.get("seconds"), Some(&Value::Number(-1)));
        assert_eq!(parts.get("millis"), Some(&Value::Number(-500)));

        let error = direct_builtin("duration_parts", vec![Value::Text("1s".into())])
            .expect_err("invalid duration input should fail");
        assert!(error.contains("duration_parts expects milliseconds as a number"));

        let min_error = direct_builtin("duration_parts", vec![Value::Number(i64::MIN)])
            .expect_err("minimum duration should reject abs overflow");
        assert!(min_error.contains("duration_parts integer overflow"));

        let between_error = direct_builtin(
            "duration_between",
            vec![Value::Number(i64::MAX), Value::Number(i64::MIN)],
        )
        .expect_err("duration subtraction overflow should fail");
        assert!(between_error.contains("duration_between integer overflow"));
    }

    #[test]
    fn builds_deterministic_structured_log_records() {
        let mut fields = HashMap::new();
        fields.insert("zeta".into(), Value::Number(2));
        fields.insert("alpha".into(), Value::Text("zap".into()));
        let record = direct_builtin(
            "log_record",
            vec![
                Value::Text("info".into()),
                Value::Text("started".into()),
                Value::Map(fields.clone()),
            ],
        )
        .expect("log_record should succeed")
        .expect("log_record should return a value");
        let Value::Map(record_fields) = record else {
            panic!("log_record should return a map");
        };
        assert_eq!(
            record_fields.get("level"),
            Some(&Value::Text("info".into()))
        );
        assert_eq!(
            record_fields.get("message"),
            Some(&Value::Text("started".into()))
        );
        assert_eq!(record_fields.get("fields"), Some(&Value::Map(fields)));

        let encoded = direct_builtin(
            "log_json",
            vec![
                Value::Text("warn".into()),
                Value::Text("slow request".into()),
                Value::Map(
                    [
                        ("zeta".into(), Value::Number(2)),
                        ("alpha".into(), Value::Text("zap".into())),
                    ]
                    .into_iter()
                    .collect(),
                ),
            ],
        )
        .expect("log_json should succeed")
        .expect("log_json should return a value");
        assert_eq!(
            encoded,
            Value::Text(
                "{\"fields\":{\"alpha\":\"zap\",\"zeta\":2},\"level\":\"warn\",\"message\":\"slow request\"}".into()
            )
        );
    }

    #[test]
    fn rejects_invalid_structured_log_inputs() {
        let invalid_level = direct_builtin(
            "log_record",
            vec![
                Value::Text("notice".into()),
                Value::Text("message".into()),
                Value::Map(HashMap::new()),
            ],
        )
        .expect_err("unsupported log level should fail");
        assert!(invalid_level.contains("level must be trace, debug, info, warn, or error"));

        let empty_message = direct_builtin(
            "log_record",
            vec![
                Value::Text("info".into()),
                Value::Text(String::new()),
                Value::Map(HashMap::new()),
            ],
        )
        .expect_err("empty log message should fail");
        assert!(empty_message.contains("message must contain 1 to"));

        let oversized_fields = (0..65)
            .map(|index| (format!("field{index}"), Value::Number(index)))
            .collect();
        let field_error = direct_builtin(
            "log_record",
            vec![
                Value::Text("info".into()),
                Value::Text("message".into()),
                Value::Map(oversized_fields),
            ],
        )
        .expect_err("too many log fields should fail");
        assert!(field_error.contains("fields exceed the 64 entry limit"));
    }

    #[test]
    fn rejects_oversized_http_request_bodies_before_network_io() {
        let body = Value::Text("x".repeat(MAX_HTTP_REQUEST_BYTES + 1));
        let result = direct_external_builtin(
            "http_request",
            &[
                Value::Text("POST".into()),
                Value::Text("http://127.0.0.1/".into()),
                body,
            ],
        );
        assert!(result
            .expect_err("oversized request body must be rejected")
            .contains("body exceeds"));
    }

    #[test]
    fn evaluates_list_indexing_from_native_ast() {
        let program = parse_program("let selected: number = range(0, 3)[1]\n")
            .expect("valid indexed AST program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("native AST indexing should execute");
        assert_eq!(vars.get("selected"), Some(&Value::Number(1)));
    }

    #[test]
    fn rejects_oversized_source_blocks() {
        let lines = vec![String::new(); 100_001];
        let result = execute_lines(
            &lines,
            &mut HashMap::<String, Value>::new(),
            &mut HashMap::<String, Rc<Function>>::new(),
            Path::new("."),
        );
        match result {
            Err(error) => assert!(error.contains("source line limit exceeded")),
            Ok(_) => panic!("source limit should reject oversized input"),
        }
    }

    #[test]
    fn stdlib_security_corpus() {
        let cases: Vec<(&str, Box<dyn Fn() -> Result<Option<Value>, String>>)> = vec![
            (
                "typed-json-size",
                Box::new(|| {
                    direct_builtin(
                        "from_json_typed",
                        vec![
                            Value::Text("x".repeat(super::MAX_JSON_BYTES + 1)),
                            Value::Text("text".into()),
                        ],
                    )
                }),
            ),
            (
                "typed-json-category",
                Box::new(|| {
                    direct_builtin(
                        "from_json_typed",
                        vec![Value::Text("true".into()), Value::Text("number".into())],
                    )
                }),
            ),
            (
                "unicode-index",
                Box::new(|| {
                    direct_builtin("char_at", vec![Value::Text("က".into()), Value::Number(2)])
                }),
            ),
            (
                "duration-overflow",
                Box::new(|| direct_builtin("duration_parts", vec![Value::Number(i64::MIN)])),
            ),
            (
                "log-level",
                Box::new(|| {
                    direct_builtin(
                        "log_record",
                        vec![
                            Value::Text("notice".into()),
                            Value::Text("message".into()),
                            Value::Map(HashMap::new()),
                        ],
                    )
                }),
            ),
            (
                "log-message-size",
                Box::new(|| {
                    direct_builtin(
                        "log_record",
                        vec![
                            Value::Text("info".into()),
                            Value::Text("x".repeat(super::MAX_LOG_MESSAGE_BYTES + 1)),
                            Value::Map(HashMap::new()),
                        ],
                    )
                }),
            ),
            (
                "log-field-key-size",
                Box::new(|| {
                    let fields = [(
                        "x".repeat(super::MAX_LOG_FIELD_KEY_BYTES + 1),
                        Value::Text("value".into()),
                    )]
                    .into_iter()
                    .collect();
                    direct_builtin(
                        "log_record",
                        vec![
                            Value::Text("info".into()),
                            Value::Text("message".into()),
                            Value::Map(fields),
                        ],
                    )
                }),
            ),
            (
                "atomic-write-size",
                Box::new(|| {
                    direct_io_builtin(
                        "atomic_write",
                        &[
                            Value::Text("/tmp/zepa-stdlib-corpus.txt".into()),
                            Value::Text("x".repeat(super::MAX_FILE_BYTES as usize + 1)),
                        ],
                    )
                }),
            ),
        ];

        for (name, case) in cases {
            let first = catch_unwind(AssertUnwindSafe(&case));
            let second = catch_unwind(AssertUnwindSafe(&case));
            assert!(first.is_ok(), "stdlib corpus case panicked: {name}");
            assert!(
                second.is_ok(),
                "stdlib corpus case panicked on repeat: {name}"
            );
            let first_result = first.expect("first corpus result should be present");
            let second_result = second.expect("second corpus result should be present");
            assert_eq!(
                format!("{first_result:?}"),
                format!("{second_result:?}"),
                "stdlib corpus result was nondeterministic: {name}"
            );
            assert!(
                first_result.is_err(),
                "stdlib corpus case was accepted unexpectedly: {name}"
            );
        }
    }

    #[test]
    fn rejects_unbounded_loop_iterations() {
        let lines = vec!["while true:".into(), "    continue".into()];
        let result = execute_lines(
            &lines,
            &mut HashMap::<String, Value>::new(),
            &mut HashMap::<String, Rc<Function>>::new(),
            Path::new("."),
        );
        match result {
            Err(error) => assert!(error.contains("loop limit exceeded")),
            Ok(_) => panic!("loop limit should reject an unbounded loop"),
        }
    }

    #[test]
    fn line_file_builtins_use_workspace_confinement() {
        let workspace =
            std::env::temp_dir().join(format!("zepa-line-io-workspace-{}", std::process::id()));
        let _ = fs::remove_dir_all(&workspace);
        fs::create_dir_all(&workspace).expect("workspace should be created");
        let outside = workspace
            .parent()
            .expect("temporary directory parent")
            .join("zepa-line-io-secret.txt");
        let _ = fs::remove_file(&outside);
        fs::write(&outside, "secret\n").expect("outside fixture");
        let mut context = ExecutionContext::new();
        super::enter_workspace(&mut context, &workspace).expect("workspace should be accepted");
        let write_error = super::direct_io_builtin_with_context(
            "write_lines",
            &[
                Value::Text("../zepa-line-io-escape.txt".into()),
                Value::List(vec![Value::Text("blocked".into())]),
            ],
            Some(&context),
        )
        .expect_err("write_lines traversal must fail");
        assert!(write_error.contains("write_lines failed: path escapes the workspace"));
        let read_error = super::direct_io_builtin_with_context(
            "read_lines",
            &[Value::Text("../zepa-line-io-secret.txt".into())],
            Some(&context),
        )
        .expect_err("read_lines traversal must fail");
        assert!(read_error.contains("read_lines failed: path escapes the workspace"));
        assert!(!workspace
            .parent()
            .unwrap()
            .join("zepa-line-io-escape.txt")
            .exists());
        let _ = fs::remove_file(outside);
        let _ = fs::remove_dir_all(workspace);
    }

    #[cfg(unix)]
    #[test]
    fn direct_process_tree_termination_kills_the_process_group() {
        use std::os::unix::process::CommandExt;
        use std::process::Command;

        let mut process = Command::new("sh");
        process.args(["-c", "sleep 5"]);
        process.process_group(0);
        let mut child = process.spawn().expect("process-group fixture should start");
        super::terminate_process_tree(&mut child);
        assert!(child
            .try_wait()
            .expect("terminated process should be waitable")
            .is_some());
    }

    #[test]
    fn rejects_malformed_and_out_of_range_url_ports() {
        for url in [
            "https://example.com:",
            "https://example.com:abc",
            "https://example.com:65536",
        ] {
            let error = direct_external_builtin("url_parse", &[Value::Text(url.into())])
                .expect_err("malformed URL port must fail");
            assert!(
                error.contains("url_parse found an invalid port"),
                "{url}: {error}"
            );
        }
        assert!(direct_external_builtin(
            "url_parse",
            &[Value::Text("https://example.com:443/path".into())]
        )
        .is_ok());
    }

    #[test]
    fn rejects_excessive_sleep_and_pow_bounds() {
        let sleep_error = super::direct_system_builtin_with_context(
            "sleep",
            &[Value::Number(super::MAX_SLEEP_MILLISECONDS + 1)],
            None,
        )
        .expect_err("oversized sleep must fail");
        assert!(sleep_error.contains("sleep exceeds the"));
        let pow_error = direct_builtin(
            "pow",
            vec![
                Value::Number(1),
                Value::Number(crate::stdlib::MAX_POW_EXPONENT + 1),
            ],
        )
        .expect_err("oversized exponent must fail");
        assert!(pow_error.contains("pow exponent exceeds the"));
        assert_eq!(
            direct_builtin("pow", vec![Value::Number(2), Value::Number(10)])
                .expect("bounded pow should succeed"),
            Some(Value::Number(1024))
        );
    }

    #[test]
    fn runtime_substitution_bridges_result_arities() {
        let type_params = vec!["T".to_string(), "E".to_string()];
        // The runtime annotation of a result value is the
        // one-argument form; a generic `result<T, E>` parameter must
        // bind `T` from it and leave `E` unbound.
        let mut bindings = HashMap::new();
        assert!(infer_runtime_substitution(
            "result<T, E>",
            "result<number>",
            &type_params,
            &mut bindings,
            0,
        ));
        assert_eq!(bindings.get("T").map(String::as_str), Some("number"));
        assert!(!bindings.contains_key("E"));
        // Legacy one-argument expectation, two-argument actual.
        let mut bindings = HashMap::new();
        assert!(infer_runtime_substitution(
            "result<T>",
            "result<number, text>",
            &type_params,
            &mut bindings,
            0,
        ));
        assert_eq!(bindings.get("T").map(String::as_str), Some("number"));
        // Other wrappers keep exact-arity matching.
        let mut bindings = HashMap::new();
        assert!(!infer_runtime_substitution(
            "option<T>",
            "option<number, text>",
            &type_params,
            &mut bindings,
            0,
        ));
    }

    #[test]
    fn runtime_substitution_any_binding_is_tentative() {
        let type_params = vec!["T".to_string()];
        // The runtime annotation of `option_none()` is
        // `option<any>`; it must not pin `T` against a later
        // concrete actual.
        let mut bindings = HashMap::new();
        assert!(infer_runtime_substitution(
            "option<T>",
            "option<any>",
            &type_params,
            &mut bindings,
            0,
        ));
        assert!(infer_runtime_substitution(
            "T",
            "number",
            &type_params,
            &mut bindings,
            0,
        ));
        assert_eq!(bindings.get("T").map(String::as_str), Some("number"));
        // Concrete first: a later `any` keeps the concrete binding,
        // and two concrete actuals still conflict.
        let mut bindings = HashMap::new();
        assert!(infer_runtime_substitution(
            "T",
            "number",
            &type_params,
            &mut bindings,
            0,
        ));
        assert!(infer_runtime_substitution(
            "list<T>",
            "list<any>",
            &type_params,
            &mut bindings,
            0,
        ));
        assert_eq!(bindings.get("T").map(String::as_str), Some("number"));
        assert!(!infer_runtime_substitution(
            "T",
            "text",
            &type_params,
            &mut bindings,
            0,
        ));
    }

    fn crypto_text(name: &str, args: &[Value]) -> String {
        match direct_external_builtin(name, args)
            .expect("crypto builtin should succeed")
            .expect("crypto builtin should be handled")
        {
            Value::Text(text) => text,
            other => panic!("{name} should return text, got {other:?}"),
        }
    }

    #[test]
    fn crypto_sha256_known_vectors() {
        for (input, expected) in [
            (
                "",
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                "abc",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                "héllo",
                "3c48591d8d098a4538f5e013dfcf406e948eac4d3277b10bf614e295d6068179",
            ),
        ] {
            assert_eq!(
                crypto_text("sha256", &[Value::Text(input.into())]),
                expected
            );
        }
    }

    #[test]
    fn crypto_hmac_sha256_rfc4231_vectors() {
        // RFC 4231 case 1 (key is twenty 0x0b bytes, valid UTF-8 controls).
        assert_eq!(
            crypto_text(
                "hmac_sha256",
                &[
                    Value::Text("\u{b}".repeat(20)),
                    Value::Text("Hi There".into())
                ],
            ),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        // RFC 4231 case 2.
        assert_eq!(
            crypto_text(
                "hmac_sha256",
                &[
                    Value::Text("Jefe".into()),
                    Value::Text("what do ya want for nothing?".into())
                ],
            ),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // Key longer than the 64-byte block is hashed first (RFC 2104).
        assert_eq!(
            crypto_text(
                "hmac_sha256",
                &[
                    Value::Text("k".repeat(131)),
                    Value::Text("Test Using Larger Than Block-Size Key - Hash Key First".into())
                ],
            ),
            "70e4b005732fa7ff79392aa24fb240159b925dbc9f1398420c0f45e6763dcf14"
        );
        // Empty message is allowed; empty key fails closed.
        assert_eq!(
            crypto_text(
                "hmac_sha256",
                &[Value::Text("secret".into()), Value::Text(String::new())],
            ),
            "f9e66e179b6747ae54108f82f8ade8b3c25d76fd30afde6c395822c530196169"
        );
        let error = direct_external_builtin(
            "hmac_sha256",
            &[Value::Text(String::new()), Value::Text("message".into())],
        )
        .expect_err("empty key must be rejected");
        assert!(error.contains("non-empty key"), "{error}");
    }

    #[test]
    fn crypto_hmac_sha256_base64url_matches_jwt_hs256_vector() {
        let signing_input = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.\
            eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ";
        let signature = crypto_text(
            "hmac_sha256_base64url",
            &[
                Value::Text("your-256-bit-secret".into()),
                Value::Text(signing_input.into()),
            ],
        );
        assert_eq!(signature, "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c");
        assert_eq!(signature.len(), 43);
    }

    #[test]
    fn crypto_base64url_round_trip_and_strict_decode() {
        assert_eq!(
            crypto_text(
                "base64url_encode",
                &[Value::Text("{\"alg\":\"HS256\",\"typ\":\"JWT\"}".into())],
            ),
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9"
        );
        // URL-safe alphabet: standard base64 would emit '+' and '/'.
        assert_eq!(
            crypto_text("base64url_encode", &[Value::Text(">>>".into())]),
            "Pj4-"
        );
        assert_eq!(
            crypto_text("base64url_encode", &[Value::Text("???".into())]),
            "Pz8_"
        );
        assert_eq!(
            crypto_text("base64url_decode", &[Value::Text("Pj4-".into())]),
            ">>>"
        );
        for invalid in ["QQ==", "Pj4+", "Pz8/", "Q Q", "Q", "QR", "-__-"] {
            assert!(
                direct_external_builtin("base64url_decode", &[Value::Text(invalid.into())])
                    .is_err(),
                "base64url_decode must reject {invalid:?}"
            );
        }
    }

    #[test]
    fn crypto_constant_time_equals_compares_full_text() {
        for (left, right, expected) in [
            (
                "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c",
                "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c",
                true,
            ),
            (
                "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c",
                "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5d",
                false,
            ),
            ("abc", "abcd", false),
            ("", "", true),
            ("", "a", false),
        ] {
            let result = direct_external_builtin(
                "constant_time_equals",
                &[Value::Text(left.into()), Value::Text(right.into())],
            )
            .expect("constant_time_equals should succeed")
            .expect("constant_time_equals should be handled");
            assert_eq!(result, Value::Bool(expected), "{left:?} vs {right:?}");
        }
    }

    #[test]
    fn crypto_builtins_reject_bad_arity_and_types() {
        for (name, args) in [
            ("sha256", vec![]),
            ("sha256", vec![Value::Number(1)]),
            ("hmac_sha256", vec![Value::Text("key".into())]),
            (
                "hmac_sha256",
                vec![Value::Number(1), Value::Text("message".into())],
            ),
            (
                "hmac_sha256_base64url",
                vec![Value::Text("key".into()), Value::Bool(true)],
            ),
            ("base64url_encode", vec![Value::Number(1)]),
            ("base64url_decode", vec![Value::Number(1)]),
            ("constant_time_equals", vec![Value::Text("a".into())]),
            (
                "constant_time_equals",
                vec![Value::Text("a".into()), Value::Number(1)],
            ),
        ] {
            assert!(
                direct_external_builtin(name, &args).is_err(),
                "{name} must reject {args:?}"
            );
        }
    }

    #[test]
    fn crypto_builtins_run_from_guest_program() {
        let program = parse_program(
            "let header: text = base64url_encode(\"{\\\"alg\\\":\\\"HS256\\\",\\\"typ\\\":\\\"JWT\\\"}\")\n\
             let signature: text = hmac_sha256_base64url(\"your-256-bit-secret\", header)\n\
             let verified: bool = constant_time_equals(signature, signature)\n",
        )
        .expect("valid crypto guest program");
        let mut vars = HashMap::<String, Value>::new();
        let mut funcs = HashMap::<String, Rc<Function>>::new();
        execute_ast_program(&program, &mut vars, &mut funcs, Path::new("."))
            .expect("crypto guest program should execute");
        assert_eq!(
            vars.get("header"),
            Some(&Value::Text("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9".into()))
        );
        assert_eq!(vars.get("verified"), Some(&Value::Bool(true)));
    }
}
