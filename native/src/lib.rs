#![allow(clippy::type_complexity)]

mod ast;
mod async_runtime;
#[cfg(feature = "host")]
mod bootstrap;
mod bytecode;
#[cfg(all(test, feature = "host"))]
mod corpus;
mod diagnostics;
mod env_compat;
mod lexer;

use diagnostics::ZepaError;
use lexer::Token;
mod value;

use value::{collect_bounded_values, EnvFrame, Function, Param, StaticSignature, Value};
#[cfg(feature = "host")]
mod database;
mod parser;
#[cfg(feature = "host")]
mod project;
#[cfg(feature = "host")]
mod registry;

use parser::{
    annotation_matches, generic_parts, generic_type, is_allowed_annotation,
    is_allowed_annotation_with_type_params, matching_paren,
    parse_function_name_and_type_parameters, parse_signature, split_static_args, split_type_args,
    static_literal_type,
};
#[cfg(feature = "host")]
mod cli;
#[cfg(feature = "host")]
mod new_project;

mod evaluator;
#[cfg(feature = "host")]
mod lsp;
mod runtime_state;
mod stdlib;
mod stdlib_catalog;
mod stdlib_db;

use evaluator::{
    bounded_range_values, call_function_with_context, call_method_with_context,
    check_method_visibility, constructor_delegates_to_parent, direct_builtin_with_context,
    duration_value, initialize_object_fields, operate, utc_now_value, validate_source_layout,
    value_to_json, value_type_name, Flow,
};

#[cfg(feature = "host")]
use project::{resolve_module, run_zepa_tests, validate_project};
#[cfg(not(feature = "host"))]
fn resolve_module(_base: &Path, _raw: &str) -> Option<PathBuf> {
    None // Browser: no filesystem module loading; imports fail closed.
}
#[cfg(not(feature = "host"))]
fn validate_project(_dir: &Path) -> Result<String, String> {
    Err("project validation is not available in the browser build".into())
}

use runtime_state::ExecutionContext;

pub use ast::parse_program;
pub use evaluator::{execute_ast_program_with_context, json_to_value};
#[cfg(feature = "host")]
pub use project::parse_resolved_lockfile;
#[cfg(feature = "host")]
pub use project::{manifest_permissions, FilesystemPermission, ManifestPermissions};
#[cfg(feature = "host")]
pub use registry::parse_index_bytes;

use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
    process,
    rc::Rc,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
pub(crate) const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
pub(crate) type ZepaResult<T> = Result<T, ZepaError>;

pub(crate) fn run_checked(source: &str, base: &Path) -> ZepaResult<()> {
    run(source, base).map_err(ZepaError::from_message)
}

pub(crate) fn read_limited_text(path: &Path, operation: &str) -> Result<String, String> {
    let metadata = fs::metadata(path).map_err(|e| format!("{operation} failed: {e}"))?;
    if metadata.len() > MAX_FILE_BYTES {
        return Err(format!(
            "{operation} failed: file exceeds the {MAX_FILE_BYTES} byte limit"
        ));
    }
    fs::read_to_string(path).map_err(|e| format!("{operation} failed: {e}"))
}

pub(crate) fn write_limited_text(
    path: &Path,
    content: &str,
    operation: &str,
) -> Result<(), String> {
    if content.len() as u64 > MAX_FILE_BYTES {
        return Err(format!(
            "{operation} failed: content exceeds the {MAX_FILE_BYTES} byte limit"
        ));
    }
    fs::write(path, content).map_err(|e| format!("{operation} failed: {e}"))
}

struct ExprParser<'a> {
    tokens: &'a [Token],
    pos: usize,
    vars: &'a HashMap<String, Value>,
    funcs: &'a HashMap<String, Rc<Function>>,
    context: &'a mut ExecutionContext,
}
impl<'a> ExprParser<'a> {
    fn new(
        t: &'a [Token],
        v: &'a HashMap<String, Value>,
        f: &'a HashMap<String, Rc<Function>>,
        context: &'a mut ExecutionContext,
    ) -> Self {
        Self {
            tokens: t,
            pos: 0,
            vars: v,
            funcs: f,
            context,
        }
    }
    fn call_args(&mut self) -> Result<Vec<Value>, String> {
        let mut args = Vec::new();
        if *self.peek() != Token::RParen {
            loop {
                args.push(self.parse(0)?);
                if *self.peek() == Token::RParen {
                    break;
                }
                if self.take() != Token::Comma {
                    return Err("expected comma in call".into());
                }
            }
        }
        if self.take() != Token::RParen {
            return Err("expected ) after call".into());
        }
        Ok(args)
    }
    fn peek(&self) -> &Token {
        let last = self.tokens.len().saturating_sub(1);
        &self.tokens[self.pos.min(last)]
    }
    fn take(&mut self) -> Token {
        let token = self.peek().clone();
        self.pos = self.pos.saturating_add(1);
        token
    }
    fn parse_complete(&mut self) -> Result<Value, String> {
        let value = self.parse(0)?;
        if *self.peek() != Token::End {
            return Err(format!(
                "unexpected token after expression: {:?}",
                self.peek()
            ));
        }
        Ok(value)
    }
    fn parse(&mut self, min: u8) -> Result<Value, String> {
        let mut left = match self.take() {
            Token::Number(n) => Value::Number(n),
            Token::Text(s) => Value::Text(s),
            Token::Minus => match self.parse(4)? {
                Value::Number(n) => Value::Number(-n),
                _ => return Err("unary - expects a number".into()),
            },
            Token::Name(n) if n == "true" => Value::Bool(true),
            Token::Name(n) if n == "false" => Value::Bool(false),
            Token::Name(n) if n == "not" => Value::Bool(!self.parse(4)?.truthy()),
            Token::Name(n) if n == "none" => Value::None,
            Token::Name(n) if n == "len" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after len".into());
                }
                match v {
                    Value::List(x) => Value::Number(x.len() as i64),
                    Value::Text(x) => Value::Number(x.chars().count() as i64),
                    _ => return Err("len expects a list or text".into()),
                }
            }
            Token::Name(n) if n == "str" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after str".into());
                }
                Value::Text(v.show())
            }
            Token::Name(n) if n == "now" && *self.peek() == Token::LParen => {
                self.take();
                if self.take() != Token::RParen {
                    return Err("expected ) after now".into());
                }
                Value::Number(
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_err(|_| "system clock is before Unix epoch".to_string())?
                        .as_secs() as i64,
                )
            }
            Token::Name(n)
                if (n == "log_record" || n == "log_json") && *self.peek() == Token::LParen =>
            {
                self.take();
                let level = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err(format!("expected comma in {n}"));
                }
                let message = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err(format!("expected second comma in {n}"));
                }
                let fields = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err(format!("expected ) after {n}"));
                }
                direct_builtin_with_context(
                    n.as_str(),
                    vec![level, message, fields],
                    Some(&mut *self.context),
                )?
                .ok_or_else(|| format!("unknown standard function: {n}"))?
            }
            Token::Name(n) if n == "task_join_timeout" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err(format!("expected comma in {n}"));
                }
                let poll_budget = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err(format!("expected ) after {n}"));
                }
                direct_builtin_with_context(
                    n.as_str(),
                    vec![value, poll_budget],
                    Some(&mut *self.context),
                )?
                .ok_or_else(|| format!("unknown standard function: {n}"))?
            }
            Token::Name(n)
                if (n == "spawn"
                    || n == "task_join"
                    || n == "task_is_ready"
                    || n == "task_cancel")
                    && *self.peek() == Token::LParen =>
            {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err(format!("expected ) after {n}"));
                }
                direct_builtin_with_context(n.as_str(), vec![value], Some(&mut *self.context))?
                    .ok_or_else(|| format!("unknown standard function: {n}"))?
            }
            Token::Name(n) if n == "sleep" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after sleep".into());
                }
                match v {
                    Value::Number(ms) if ms >= 0 => {
                        if ms > stdlib::MAX_SLEEP_MILLISECONDS {
                            return Err(format!(
                                "sleep exceeds the {} millisecond limit",
                                stdlib::MAX_SLEEP_MILLISECONDS
                            ));
                        }
                        thread::sleep(Duration::from_millis(ms as u64));
                        Value::None
                    }
                    _ => return Err("sleep expects a non-negative number of milliseconds".into()),
                }
            }
            Token::Name(n) if n == "env" && *self.peek() == Token::LParen => {
                self.take();
                let key = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after env".into());
                }
                match key {
                    Value::Text(k) => Value::Text(env_compat::env_var(&k).unwrap_or_default()),
                    _ => return Err("env expects a text key".into()),
                }
            }
            Token::Name(n) if n == "has_env" && *self.peek() == Token::LParen => {
                self.take();
                let key = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after has_env".into());
                }
                match key {
                    Value::Text(k) => Value::Bool(env_compat::env_var_os(&k).is_some()),
                    _ => return Err("has_env expects a text key".into()),
                }
            }
            Token::Name(n) if n == "env_get" && *self.peek() == Token::LParen => {
                self.take();
                let key = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected comma in env_get".into());
                }
                let default = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after env_get".into());
                }
                match (key, default) {
                    (Value::Text(key), Value::Text(default)) => {
                        Value::Text(env_compat::env_var(&key).unwrap_or(default))
                    }
                    _ => return Err("env_get expects two text arguments".into()),
                }
            }
            Token::Name(n) if n == "config_dir" && *self.peek() == Token::LParen => {
                self.take();
                if self.take() != Token::RParen {
                    return Err("expected ) after config_dir".into());
                }
                Value::Text(legacy_configuration_directory())
            }
            Token::Name(n) if n == "config_path" && *self.peek() == Token::LParen => {
                self.take();
                let name = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after config_path".into());
                }
                let Value::Text(name) = name else {
                    return Err("config_path expects a text file name".into());
                };
                Value::Text(legacy_configuration_path(&name)?)
            }
            Token::Name(n) if n == "exists" && *self.peek() == Token::LParen => {
                self.take();
                let path = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after exists".into());
                }
                match path {
                    Value::Text(p) => Value::Bool(Path::new(&p).exists()),
                    _ => return Err("exists expects a text path".into()),
                }
            }
            Token::Name(n) if n == "path_join" && *self.peek() == Token::LParen => {
                self.take();
                let mut parts = Vec::new();
                if *self.peek() != Token::RParen {
                    loop {
                        parts.push(match self.parse(0)? {
                            Value::Text(p) => p,
                            _ => return Err("path_join expects text parts".into()),
                        });
                        if *self.peek() == Token::RParen {
                            break;
                        }
                        if self.take() != Token::Comma {
                            return Err("expected comma in path_join".into());
                        }
                    }
                }
                self.take();
                Value::Text(
                    parts
                        .into_iter()
                        .fold(PathBuf::new(), |mut path, part| {
                            path.push(part);
                            path
                        })
                        .to_string_lossy()
                        .into(),
                )
            }
            Token::Name(n) if n == "basename" && *self.peek() == Token::LParen => {
                self.take();
                let path = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after basename".into());
                }
                match path {
                    Value::Text(p) => Value::Text(
                        Path::new(&p)
                            .file_name()
                            .and_then(|x| x.to_str())
                            .unwrap_or("")
                            .into(),
                    ),
                    _ => return Err("basename expects a text path".into()),
                }
            }
            Token::Name(n) if n == "dirname" && *self.peek() == Token::LParen => {
                self.take();
                let path = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after dirname".into());
                }
                match path {
                    Value::Text(p) => Value::Text(
                        Path::new(&p)
                            .parent()
                            .and_then(|x| x.to_str())
                            .unwrap_or("")
                            .into(),
                    ),
                    _ => return Err("dirname expects a text path".into()),
                }
            }
            Token::Name(n)
                if ["pow", "min", "max"].contains(&n.as_str()) && *self.peek() == Token::LParen =>
            {
                self.take();
                let left = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err(format!("expected comma in {n}"));
                }
                let right = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err(format!("expected ) after {n}"));
                }
                stdlib::binary(&n, left, right)?
                    .ok_or_else(|| format!("unknown standard function: {n}"))?
            }
            Token::Name(n)
                if ["sqrt", "abs", "upper", "lower", "trim"].contains(&n.as_str())
                    && *self.peek() == Token::LParen =>
            {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err(format!("expected ) after {n}"));
                }
                stdlib::unary(&n, value)?
                    .ok_or_else(|| format!("unknown standard function: {n}"))?
            }
            Token::Name(n) if n == "split" && *self.peek() == Token::LParen => {
                self.take();
                let text = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected comma in split".into());
                }
                let separator = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after split".into());
                }
                match (text, separator) {
                    (Value::Text(x), Value::Text(sep)) => Value::List(collect_bounded_values(
                        x.split(&sep).map(|part| Value::Text(part.into())),
                        "split",
                    )?),
                    _ => return Err("split expects text and separator".into()),
                }
            }
            Token::Name(n) if n == "utc_now" && *self.peek() == Token::LParen => {
                self.take();
                if self.take() != Token::RParen {
                    return Err("utc_now expects no arguments".into());
                }
                utc_now_value()?
            }
            Token::Name(n) if n == "duration_parts" && *self.peek() == Token::LParen => {
                self.take();
                let milliseconds = match self.parse(0)? {
                    Value::Number(value) => value,
                    _ => return Err("duration_parts expects milliseconds as a number".into()),
                };
                if self.take() != Token::RParen {
                    return Err("expected ) after duration_parts".into());
                }
                duration_value(milliseconds)?
            }
            Token::Name(n) if n == "duration_between" && *self.peek() == Token::LParen => {
                self.take();
                let start = match self.parse(0)? {
                    Value::Number(value) => value,
                    _ => return Err("duration_between expects two millisecond numbers".into()),
                };
                if self.take() != Token::Comma {
                    return Err("expected comma in duration_between".into());
                }
                let end = match self.parse(0)? {
                    Value::Number(value) => value,
                    _ => return Err("duration_between expects two millisecond numbers".into()),
                };
                if self.take() != Token::RParen {
                    return Err("expected ) after duration_between".into());
                }
                let milliseconds = end
                    .checked_sub(start)
                    .ok_or_else(|| "duration_between integer overflow".to_string())?;
                duration_value(milliseconds)?
            }
            Token::Name(n) if n == "type" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after type".into());
                }
                Value::Text(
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
                    .into(),
                )
            }
            Token::Name(n) if n == "keys" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after keys".into());
                }
                match v {
                    Value::Map(m) => Value::List(m.keys().cloned().map(Value::Text).collect()),
                    _ => return Err("keys expects a map".into()),
                }
            }
            Token::Name(n) if n == "entries" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after entries".into());
                }
                match v {
                    Value::Map(m) => {
                        let mut keys = m.keys().cloned().collect::<Vec<_>>();
                        keys.sort();
                        Value::List(
                            keys.into_iter()
                                .map(|key| {
                                    let mut entry = HashMap::new();
                                    entry.insert("key".into(), Value::Text(key.clone()));
                                    entry.insert(
                                        "value".into(),
                                        m.get(&key).cloned().unwrap_or(Value::None),
                                    );
                                    Value::Map(entry)
                                })
                                .collect(),
                        )
                    }
                    _ => return Err("entries expects a map".into()),
                }
            }
            Token::Name(n) if n == "enumerate" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after enumerate".into());
                }
                match v {
                    Value::List(values) => Value::List(
                        values
                            .into_iter()
                            .enumerate()
                            .map(|(index, value)| {
                                let mut entry = HashMap::new();
                                entry.insert("index".into(), Value::Number(index as i64));
                                entry.insert("value".into(), value);
                                Value::Map(entry)
                            })
                            .collect(),
                    ),
                    _ => return Err("enumerate expects a list".into()),
                }
            }
            Token::Name(n) if n == "contains" && *self.peek() == Token::LParen => {
                self.take();
                let collection = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected comma in contains".into());
                }
                let item = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after contains".into());
                }
                Value::Bool(match collection {
                    Value::List(xs) => xs.contains(&item),
                    Value::Text(s) => match item {
                        Value::Text(q) => s.contains(&q),
                        _ => false,
                    },
                    Value::Map(m) => match item {
                        Value::Text(k) => m.contains_key(&k),
                        _ => false,
                    },
                    _ => false,
                })
            }
            Token::Name(n) if n == "join" && *self.peek() == Token::LParen => {
                self.take();
                let values = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected comma in join".into());
                }
                let separator = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after join".into());
                }
                match (values, separator) {
                    (Value::List(xs), Value::Text(sep)) => {
                        Value::Text(xs.iter().map(Value::show).collect::<Vec<_>>().join(&sep))
                    }
                    _ => return Err("join expects a list and text separator".into()),
                }
            }
            Token::Name(n) if n == "is_empty" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after is_empty".into());
                }
                Value::Bool(match v {
                    Value::Text(x) => x.is_empty(),
                    Value::List(x) => x.is_empty(),
                    Value::Map(x) => x.is_empty(),
                    Value::None => true,
                    _ => false,
                })
            }
            Token::Name(n) if n == "sum" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after sum".into());
                }
                match v {
                    Value::List(xs) => {
                        let mut total = 0i64;
                        for item in xs {
                            if let Value::Number(n) = item {
                                total = total.checked_add(n).ok_or("sum overflow".to_string())?;
                            } else {
                                return Err("sum expects a list of numbers".into());
                            }
                        }
                        Value::Number(total)
                    }
                    _ => return Err("sum expects a list".into()),
                }
            }
            Token::Name(n) if n == "reverse" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after reverse".into());
                }
                match v {
                    Value::Text(x) => Value::Text(x.chars().rev().collect()),
                    Value::List(mut x) => {
                        x.reverse();
                        Value::List(x)
                    }
                    _ => return Err("reverse expects text or list".into()),
                }
            }
            Token::Name(n) if n == "sort" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after sort".into());
                }
                match v {
                    Value::List(mut x) => {
                        if x.iter().all(|v| matches!(v, Value::Number(_))) {
                            x.sort_by_key(|v| if let Value::Number(n) = v { *n } else { 0 });
                        } else if x.iter().all(|v| matches!(v, Value::Text(_))) {
                            x.sort_by_key(|v| {
                                if let Value::Text(s) = v {
                                    s.clone()
                                } else {
                                    String::new()
                                }
                            });
                        } else {
                            return Err("sort expects a list of numbers or text".into());
                        }
                        Value::List(x)
                    }
                    _ => return Err("sort expects a list".into()),
                }
            }
            Token::Name(n) if n == "get" && *self.peek() == Token::LParen => {
                self.take();
                let map = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected comma in get".into());
                }
                let key = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected default value in get".into());
                }
                let default = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after get".into());
                }
                match (map, key) {
                    (Value::Map(m), Value::Text(k)) => m.get(&k).cloned().unwrap_or(default),
                    _ => return Err("get expects a map, text key, and default value".into()),
                }
            }
            Token::Name(n) if n == "assert" && *self.peek() == Token::LParen => {
                self.take();
                let condition = self.parse(0)?;
                let message = if *self.peek() == Token::Comma {
                    self.take();
                    self.parse(0)?
                } else {
                    Value::Text("assertion failed".into())
                };
                if self.take() != Token::RParen {
                    return Err("expected ) after assert".into());
                }
                if condition.truthy() {
                    Value::None
                } else {
                    return Err(format!(
                        "{}: expected true, got {}",
                        message.show(),
                        condition.show()
                    ));
                }
            }
            Token::Name(n) if n == "json" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after json".into());
                }
                Value::Text(
                    serde_json::to_string(&value_to_json(&v)?)
                        .map_err(|e| format!("json encode failed: {e}"))?,
                )
            }
            Token::Name(n) if n == "from_json" && *self.peek() == Token::LParen => {
                self.take();
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after from_json".into());
                }
                match v {
                    Value::Text(s) => json_to_value(
                        serde_json::from_str(&s).map_err(|e| format!("from_json failed: {e}"))?,
                    )?,
                    _ => return Err("from_json expects text".into()),
                }
            }
            Token::Name(n) if n == "from_json_typed" && *self.peek() == Token::LParen => {
                self.take();
                let source = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected comma in from_json_typed".into());
                }
                let expected = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after from_json_typed".into());
                }
                let (Value::Text(source), Value::Text(expected)) = (source, expected) else {
                    return Err("from_json_typed expects text and type name".into());
                };
                let value = json_to_value(
                    serde_json::from_str(&source)
                        .map_err(|error| format!("from_json_typed failed: {error}"))?,
                )?;
                let actual = value_type_name(&value);
                if actual != expected {
                    return Err(format!(
                        "from_json_typed failed: expected {expected}, got {actual}"
                    ));
                }
                value
            }
            Token::Name(n) if n == "char_at" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected comma in char_at".into());
                }
                let index = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after char_at".into());
                }
                let (Value::Text(value), Value::Number(index)) = (value, index) else {
                    return Err("char_at expects text and non-negative index".into());
                };
                let index = usize::try_from(index)
                    .map_err(|_| "char_at expects a non-negative index".to_string())?;
                value
                    .chars()
                    .nth(index)
                    .map(|character| Value::Text(character.to_string()))
                    .ok_or_else(|| "char_at index out of range".to_string())?
            }
            Token::Name(n) if n == "substring" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected first index in substring".into());
                }
                let start = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected second index in substring".into());
                }
                let end = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after substring".into());
                }
                let (Value::Text(value), Value::Number(start), Value::Number(end)) =
                    (value, start, end)
                else {
                    return Err("substring expects text and non-negative start/end indices".into());
                };
                let start = usize::try_from(start)
                    .map_err(|_| "substring expects non-negative indices".to_string())?;
                let end = usize::try_from(end)
                    .map_err(|_| "substring expects non-negative indices".to_string())?;
                if start > end {
                    return Err("substring start must not exceed end".into());
                }
                Value::Text(value.chars().skip(start).take(end - start).collect())
            }
            Token::Name(n) if n == "codepoints" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after codepoints".into());
                }
                let Value::Text(value) = value else {
                    return Err("codepoints expects text".into());
                };
                Value::List(collect_bounded_values(
                    value
                        .chars()
                        .map(|character| Value::Number(i64::from(u32::from(character)))),
                    "codepoints",
                )?)
            }
            Token::Name(n) if n == "new" && *self.peek() == Token::LParen => {
                self.take();
                let class = self.parse(0)?;
                let mut ctor_args = Vec::new();
                let mut fields = HashMap::new();
                while *self.peek() == Token::Comma {
                    self.take();
                    let value = self.parse(0)?;
                    if ctor_args.is_empty() {
                        if let Value::Map(m) = value {
                            fields = m;
                            continue;
                        }
                    }
                    ctor_args.push(value);
                }
                if self.take() != Token::RParen {
                    return Err("expected ) after new".into());
                }
                match class {
                    Value::Text(class_name) => {
                        if !self.funcs.contains_key(&format!("{class_name}.__class__")) {
                            return Err(format!("unknown class: {class_name}"));
                        }
                        let explicit_fields = fields;
                        self.context
                            .state_mut()
                            .memory_budget_mut()
                            .reserve_object(class_name.len(), explicit_fields.len())?;
                        let object = Value::object_with_store(
                            class_name.clone(),
                            Some(self.context.state().object_store().clone()),
                        );
                        initialize_object_fields(
                            &class_name,
                            &object,
                            self.vars,
                            None,
                            self.funcs,
                            self.context,
                        )?;
                        if let Value::Object { fields, .. } = &object {
                            fields.try_borrow_mut()?.extend(explicit_fields);
                        }
                        if self
                            .funcs
                            .get(&format!("{class_name}.init"))
                            .is_some_and(|init| !constructor_delegates_to_parent(init))
                            && self
                                .funcs
                                .contains_key(&format!("{class_name}.__own_init__"))
                        {
                            if let Some(parent_meta) =
                                self.funcs.get(&format!("{class_name}.__parent__"))
                            {
                                if let Some(parent_name) = parent_meta.body.first() {
                                    if let Some(parent_init) =
                                        self.funcs.get(&format!("{parent_name}.init")).cloned()
                                    {
                                        check_method_visibility(
                                            &parent_init,
                                            parent_name,
                                            self.vars,
                                            self.funcs,
                                        )?;
                                        call_method_with_context(
                                            &parent_init,
                                            ctor_args.clone(),
                                            object.clone(),
                                            self.funcs,
                                            self.context,
                                        )?;
                                    }
                                }
                            }
                        }
                        if let Some(init) = self.funcs.get(&format!("{class_name}.init")).cloned() {
                            check_method_visibility(&init, &class_name, self.vars, self.funcs)?;
                            call_method_with_context(
                                &init,
                                ctor_args,
                                object.clone(),
                                self.funcs,
                                self.context,
                            )?;
                        }
                        object
                    }
                    _ => return Err("new expects a text class name".into()),
                }
            }
            Token::Name(n) if n == "range" && *self.peek() == Token::LParen => {
                self.take();
                let first = self.parse(0)?;
                let (start, end) = if *self.peek() == Token::Comma {
                    self.take();
                    (first, self.parse(0)?)
                } else {
                    (Value::Number(0), first)
                };
                if self.take() != Token::RParen {
                    return Err("expected ) after range".into());
                }
                match (start, end) {
                    (Value::Number(a), Value::Number(b)) if a <= b => {
                        Value::List(bounded_range_values(a, b)?)
                    }
                    _ => return Err("range expects numeric bounds".into()),
                }
            }
            Token::Name(n) if n == "read_text" && *self.peek() == Token::LParen => {
                self.take();
                let path = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after read_text".into());
                }
                match path {
                    Value::Text(p) => Value::Text(read_limited_text(
                        &evaluator::confined_path(
                            Path::new(&p),
                            "read_text",
                            Some(&*self.context),
                        )?,
                        "read_text",
                    )?),
                    _ => return Err("read_text expects a text path".into()),
                }
            }
            Token::Name(n) if n == "write_text" && *self.peek() == Token::LParen => {
                self.take();
                let path = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected comma in write_text".into());
                }
                let content = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after write_text".into());
                }
                match (path, content) {
                    (Value::Text(p), Value::Text(c)) => {
                        write_limited_text(
                            &evaluator::confined_path(
                                Path::new(&p),
                                "write_text",
                                Some(&*self.context),
                            )?,
                            &c,
                            "write_text",
                        )?;
                        Value::None
                    }
                    _ => return Err("write_text expects text path and content".into()),
                }
            }
            Token::Name(n) if n == "read_lines" && *self.peek() == Token::LParen => {
                self.take();
                let path = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after read_lines".into());
                }
                match path {
                    Value::Text(p) => Value::List(collect_bounded_values(
                        read_limited_text(
                            &evaluator::confined_path(
                                Path::new(&p),
                                "read_lines",
                                Some(&*self.context),
                            )?,
                            "read_lines",
                        )?
                        .lines()
                        .map(|line| Value::Text(line.to_string())),
                        "read_lines",
                    )?),
                    _ => return Err("read_lines expects a text path".into()),
                }
            }
            Token::Name(n) if n == "write_lines" && *self.peek() == Token::LParen => {
                self.take();
                let path = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected comma in write_lines".into());
                }
                let lines = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after write_lines".into());
                }
                match (path, lines) {
                    (Value::Text(p), Value::List(xs)) => {
                        let mut out = String::new();
                        for (i, v) in xs.iter().enumerate() {
                            let Value::Text(s) = v else {
                                return Err("write_lines expects a list of text".into());
                            };
                            let next_len = out
                                .len()
                                .checked_add(usize::from(i > 0))
                                .and_then(|length| length.checked_add(s.len()))
                                .ok_or_else(|| {
                                    "write_lines failed: content length overflow".to_string()
                                })?;
                            if next_len > MAX_FILE_BYTES as usize {
                                return Err(format!(
                                    "write_lines failed: content exceeds the {MAX_FILE_BYTES} byte limit"
                                ));
                            }
                            if i > 0 {
                                out.push('\n');
                            }
                            out.push_str(s);
                        }
                        write_limited_text(
                            &evaluator::confined_path(
                                Path::new(&p),
                                "write_lines",
                                Some(&*self.context),
                            )?,
                            &out,
                            "write_lines",
                        )?;
                        Value::None
                    }
                    _ => return Err("write_lines expects a text path and list".into()),
                }
            }
            Token::Name(n) if n == "ok" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after ok".into());
                }
                Value::ResultOk(Box::new(value))
            }
            Token::Name(n) if n == "err" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after err".into());
                }
                Value::ResultErr(Box::new(value))
            }
            Token::Name(n) if n == "some" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after some".into());
                }
                Value::OptionSome(Box::new(value))
            }
            Token::Name(n) if n == "option_none" && *self.peek() == Token::LParen => {
                self.take();
                if self.take() != Token::RParen {
                    return Err("expected ) after option_none".into());
                }
                Value::OptionNone
            }
            Token::Name(n) if n == "is_ok" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after is_ok".into());
                }
                Value::Bool(matches!(value, Value::ResultOk(_)))
            }
            Token::Name(n) if n == "is_err" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after is_err".into());
                }
                Value::Bool(matches!(value, Value::ResultErr(_)))
            }
            Token::Name(n) if n == "is_some" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after is_some".into());
                }
                Value::Bool(matches!(value, Value::OptionSome(_)))
            }
            Token::Name(n) if n == "is_option_none" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after is_option_none".into());
                }
                Value::Bool(matches!(value, Value::OptionNone))
            }
            Token::Name(n) if n == "unwrap" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after unwrap".into());
                }
                match value {
                    Value::ResultOk(x) | Value::OptionSome(x) => *x,
                    Value::ResultErr(x) => return Err(format!("unwrap failed: {}", x.show())),
                    Value::OptionNone => return Err("unwrap failed: option is none".into()),
                    _ => return Err("unwrap expects a result or option".into()),
                }
            }
            Token::Name(n) if n == "unwrap_or" && *self.peek() == Token::LParen => {
                self.take();
                let value = self.parse(0)?;
                if self.take() != Token::Comma {
                    return Err("expected comma in unwrap_or".into());
                }
                let fallback = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected ) after unwrap_or".into());
                }
                match value {
                    Value::ResultOk(x) | Value::OptionSome(x) => *x,
                    Value::ResultErr(_) | Value::OptionNone => fallback,
                    _ => return Err("unwrap_or expects a result or option".into()),
                }
            }
            Token::Name(n) if *self.peek() == Token::LParen => {
                self.take();
                let mut args = Vec::new();
                if *self.peek() != Token::RParen {
                    loop {
                        args.push(self.parse(0)?);
                        if *self.peek() == Token::RParen {
                            break;
                        }
                        if self.take() != Token::Comma {
                            return Err("expected comma in call".into());
                        }
                    }
                }
                self.take();
                if let Some(value) =
                    direct_builtin_with_context(&n, args.clone(), Some(&mut *self.context))?
                {
                    value
                } else if let Some(value) =
                    evaluator::direct_external_builtin_with_context(&n, &args, Some(self.context))?
                {
                    value
                } else if let Some(Value::Callable(function)) = self.vars.get(&n) {
                    call_function_with_context(function, args, self.funcs, self.context)?
                } else {
                    let f = self
                        .funcs
                        .get(&n)
                        .ok_or(format!("undefined function: {n}"))?
                        .clone();
                    call_function_with_context(&f, args, self.funcs, self.context)?
                }
            }
            Token::Name(n) => self
                .vars
                .get(&n)
                .cloned()
                .or_else(|| {
                    self.funcs
                        .get(&n)
                        .map(|function| Value::Callable(function.clone()))
                })
                .ok_or(format!("undefined variable: {n}"))?,
            Token::LParen => {
                let v = self.parse(0)?;
                if self.take() != Token::RParen {
                    return Err("expected )".into());
                }
                v
            }
            Token::LBracket => {
                let mut x = Vec::new();
                if *self.peek() != Token::RBracket {
                    loop {
                        x.push(self.parse(0)?);
                        if *self.peek() == Token::RBracket {
                            break;
                        }
                        if self.take() != Token::Comma {
                            return Err("expected comma".into());
                        }
                    }
                }
                self.take();
                Value::List(x)
            }
            Token::LBrace => {
                let mut m = HashMap::new();
                if *self.peek() != Token::RBrace {
                    loop {
                        let k = match self.take() {
                            Token::Text(s) | Token::Name(s) => s,
                            _ => return Err("map key must be text or name".into()),
                        };
                        if self.take() != Token::Colon {
                            return Err("expected : in map".into());
                        }
                        m.insert(k, self.parse(0)?);
                        if *self.peek() == Token::RBrace {
                            break;
                        }
                        if self.take() != Token::Comma {
                            return Err("expected comma in map".into());
                        }
                    }
                }
                self.take();
                Value::Map(m)
            }
            x => return Err(format!("unexpected token: {x:?}")),
        };
        loop {
            if *self.peek() == Token::Dot {
                self.take();
                let member = match self.take() {
                    Token::Name(name) => name,
                    _ => return Err("expected a property or method name after .".into()),
                };
                if *self.peek() == Token::LParen {
                    self.take();
                    let args = self.call_args()?;
                    let (dispatch_class, receiver) = match &left {
                        Value::Object { class_name, .. } => (class_name.clone(), left.clone()),
                        Value::Text(class_name)
                            if self.vars.contains_key("self")
                                && self.funcs.contains_key(&format!("{class_name}.__class__")) =>
                        {
                            let receiver = self
                                .vars
                                .get("self")
                                .cloned()
                                .ok_or("super calls require a method receiver".to_string())?;
                            (class_name.clone(), receiver)
                        }
                        _ => return Err("methods can only be called on objects".into()),
                    };
                    let f = self
                        .funcs
                        .get(&format!("{dispatch_class}.{member}"))
                        .ok_or(format!("undefined method: {dispatch_class}.{member}"))?
                        .clone();
                    left = call_method_with_context(&f, args, receiver, self.funcs, self.context)?;
                } else {
                    left = match left {
                        Value::Object { fields, .. } => fields
                            .try_borrow()?
                            .get(&member)
                            .cloned()
                            .ok_or(format!("property not found: {member}"))?,
                        Value::Map(m) => m
                            .get(&member)
                            .cloned()
                            .ok_or(format!("key not found: {member}"))?,
                        _ => return Err("property access expects an object or map".into()),
                    };
                }
                continue;
            }
            if *self.peek() == Token::LBracket {
                self.take();
                let idx = self.parse(0)?;
                if self.take() != Token::RBracket {
                    return Err("expected ]".into());
                }
                left = match (left, idx) {
                    (Value::List(x), Value::Number(n)) if n >= 0 => x
                        .get(n as usize)
                        .cloned()
                        .ok_or("index out of range".to_string())?,
                    (Value::Map(m), Value::Text(k)) => {
                        m.get(&k).cloned().ok_or("key not found".to_string())?
                    }
                    _ => return Err("invalid index operation".into()),
                };
                continue;
            }
            let op = self.peek().clone();
            let p = match op {
                Token::EqEq
                | Token::NotEq
                | Token::Less
                | Token::Greater
                | Token::LessEq
                | Token::GreaterEq
                | Token::And
                | Token::Or => 1,
                Token::Plus | Token::Minus => 2,
                Token::Star | Token::Slash | Token::Percent => 3,
                _ => 0,
            };
            if p == 0 || p < min {
                break;
            }
            self.take();
            left = operate(left, op, self.parse(p + 1)?)?;
        }
        Ok(left)
    }
}
fn run(source: &str, base: &Path) -> Result<(), String> {
    let mut context = ExecutionContext::new();
    context.reset_for_run();
    let mut vars = HashMap::new();
    vars.insert("__zepa_module".into(), Value::Text("__main__".into()));
    let mut funcs = HashMap::new();
    validate_source_layout(source)?;
    let program = ast::parse_program(source).map_err(|error| format!("syntax error: {error}"))?;
    match execute_ast_program_with_context(&program, &mut vars, &mut funcs, &mut context, base)? {
        Flow::Continue => Ok(()),
        // parse_program already rejects a literal top-level `return`;
        // this also covers a propagated Result/Option (`expr?`) at
        // module top level instead of silently exiting 0.
        Flow::Return(_) => Err("return is not allowed at module top level".into()),
        Flow::Break | Flow::LoopContinue => Err("break/continue must be inside a loop".into()),
        Flow::Raise(value) => Err(format!("raised error: {}", value.show())),
    }
}

/// Run Zepa source in-process and capture `say` output.
/// This is the embedding entry point used by the WASM playground:
/// host capabilities (filesystem, network, process, environment) are
/// capability-blocked in the non-host build, and the normal memory /
/// output / depth budgets still apply. Returns captured output on
/// success; on error returns the error message (output emitted before
/// the error is lost — callers that need it should use a sink).
pub fn run_source(source: &str) -> Result<String, String> {
    let (output, error) = run_source_captured(source);
    match error {
        None => Ok(output),
        Some(message) => Err(message),
    }
}

/// Like `run_source`, but always returns the output captured before any
/// error alongside the optional error message.
pub fn run_source_captured(source: &str) -> (String, Option<String>) {
    let sink = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let mut context = ExecutionContext::new();
    context.state_mut().set_output_sink(sink.clone());
    let mut vars = HashMap::new();
    vars.insert("__zepa_module".into(), Value::Text("__main__".into()));
    let mut funcs = HashMap::new();
    let result = (|| -> Result<(), String> {
        validate_source_layout(source)?;
        let program =
            ast::parse_program(source).map_err(|error| format!("syntax error: {error}"))?;
        match execute_ast_program_with_context(
            &program,
            &mut vars,
            &mut funcs,
            &mut context,
            Path::new("."),
        )? {
            Flow::Continue => Ok(()),
            Flow::Return(_) => Err("return is not allowed at module top level".into()),
            Flow::Break | Flow::LoopContinue => Err("break/continue must be inside a loop".into()),
            Flow::Raise(value) => Err(format!("raised error: {}", value.show())),
        }
    })();
    let output = sink.borrow().clone();
    (output, result.err())
}

#[cfg(test)]
mod run_source_tests {
    #[test]
    fn captures_say_output() {
        assert_eq!(
            super::run_source("say \"hi\"\nsay 1 + 2").unwrap(),
            "hi\n3\n"
        );
    }

    #[test]
    fn error_keeps_prior_output() {
        let (output, error) = super::run_source_captured("say \"a\"\nsay missing_name");
        assert_eq!(output, "a\n");
        assert!(error.is_some());
    }

    #[cfg(not(feature = "host"))]
    #[test]
    fn host_capabilities_fail_closed() {
        for source in [
            "say env(\"HOME\")",
            "let x = read_text(\"a.txt\")",
            "say now()",
            "sleep(1)",
        ] {
            let (_, error) = super::run_source_captured(source);
            assert!(error.is_some(), "expected fail-closed for {source}");
        }
    }
}

fn format_source(source: &str) -> String {
    let mut out = String::new();
    for line in source.lines() {
        let normalized = line.replace('\t', "    ").trim_end().to_string();
        out.push_str(&normalized);
        out.push('\n');
    }
    out
}
#[cfg(test)]
mod stdlib_catalog_tests {
    use super::stdlib_catalog::{contains, PUBLIC_BUILTINS};

    #[test]
    fn public_builtin_catalog_is_unique_and_domain_grouped() {
        for (index, builtin) in PUBLIC_BUILTINS.iter().enumerate() {
            assert!(!builtin.name.is_empty());
            assert!(!builtin.domain.is_empty());
            assert!(!PUBLIC_BUILTINS[index + 1..]
                .iter()
                .any(|other| other.name == builtin.name));
            assert!(contains(builtin.name));
        }
    }
}

fn manifest_value(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') || !line.starts_with(key) {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                return Some(v.trim().trim_matches('"').to_string());
            }
        }
    }
    None
}
pub(crate) fn parse_static_function_header(
    rest: &str,
) -> Result<(String, Vec<String>, Vec<Param>, Option<String>), String> {
    let head = rest.trim_end_matches(':').trim();
    let (raw_name, args) = head
        .split_once('(')
        .ok_or("function signature requires parentheses".to_string())?;
    let (name, type_params) = parse_function_name_and_type_parameters(raw_name)?;
    let (params, return_annotation) = parse_signature(args)?;
    Ok((name, type_params, params, return_annotation))
}

/// Rest of a function/method header after its keyword prefixes, or
/// `None` when the line declares no function. Mirrors the AST
/// parser's accepted prefixes (`export`, visibility, `async`) so
/// generic methods and exported/async functions are visible to the
/// static checker instead of only plain `fn`/`def` declarations.
fn static_function_header_rest(trimmed: &str) -> Option<&str> {
    let header = trimmed.strip_prefix("export ").unwrap_or(trimmed);
    for prefix in [
        "public async fn ",
        "private async fn ",
        "protected async fn ",
        "async fn ",
        "public fn ",
        "private fn ",
        "protected fn ",
        "fn ",
        "def ",
    ] {
        if let Some(rest) = header.strip_prefix(prefix) {
            return Some(rest);
        }
    }
    None
}

fn validate_function_signatures(source: &str, file: &Path) -> Result<(), String> {
    for (index, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        if let Some(rest) = static_function_header_rest(trimmed) {
            let (name, type_params, params, return_annotation) = parse_static_function_header(rest)
                .map_err(|error| {
                    format!("SyntaxError at {}:{}: {error}", file.display(), index + 1)
                })?;
            let valid_annotation =
                |annotation: &str| is_allowed_annotation_with_type_params(annotation, &type_params);
            for param in &params {
                if let Some(annotation) = &param.annotation {
                    if !valid_annotation(annotation) {
                        return Err(format!(
                            "TypeError at {}:{}: unknown type annotation '{}'",
                            file.display(),
                            index + 1,
                            annotation
                        ));
                    }
                }
            }
            if let Some(annotation) = return_annotation {
                if !valid_annotation(&annotation) {
                    return Err(format!(
                        "TypeError at {}:{}: unknown return type annotation '{}'",
                        file.display(),
                        index + 1,
                        annotation
                    ));
                }
            }
            let _ = name;
        }
    }
    Ok(())
}
fn validate_function_returns(source: &str, file: &Path) -> Result<(), String> {
    let mut signatures = HashMap::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = static_function_header_rest(trimmed) {
            let (name, type_params, params, return_annotation) = parse_static_function_header(rest)
                .map_err(|error| format!("SyntaxError at {}: {error}", file.display()))?;
            signatures.insert(
                name,
                StaticSignature {
                    params,
                    type_params,
                    return_annotation,
                },
            );
        }
    }
    // Scope stack so a nested function (closure) inherits the typed
    // names it captures from enclosing functions instead of typing
    // captured parameters as `any`.
    let mut active: Vec<(usize, String, Option<String>, HashMap<String, String>)> = Vec::new();
    for (line_index, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        let indent = line
            .chars()
            .take_while(|character| *character == ' ')
            .count();
        if !trimmed.is_empty() {
            while active
                .last()
                .is_some_and(|(function_indent, ..)| indent <= *function_indent)
            {
                active.pop();
            }
        }
        if let Some(rest) = static_function_header_rest(trimmed) {
            let (name, _type_params, params, return_annotation) =
                parse_static_function_header(rest).map_err(|error| {
                    format!(
                        "SyntaxError at {}:{}: {error}",
                        file.display(),
                        line_index + 1
                    )
                })?;
            let mut vars = active
                .last()
                .map(|(.., enclosing)| enclosing.clone())
                .unwrap_or_default();
            for param in &params {
                if let Some(annotation) = &param.annotation {
                    vars.insert(param.name.clone(), annotation.clone());
                } else {
                    vars.remove(&param.name);
                }
            }
            active.push((indent, name, return_annotation, vars));
            continue;
        }
        let Some((_, function_name, return_annotation, vars)) = active.last_mut() else {
            continue;
        };
        if let Some(rest) = trimmed.strip_prefix("let ") {
            if let Some((left, right)) = rest.split_once('=') {
                let (name, annotation) = left
                    .trim()
                    .split_once(':')
                    .map(|(n, ty)| (n.trim(), Some(ty.trim())))
                    .unwrap_or((left.trim(), None));
                let kind = annotation
                    .map(str::to_string)
                    .or_else(|| static_expr_type(right, vars, &signatures));
                if let Some(kind) = kind {
                    vars.insert(name.to_string(), kind);
                }
            }
            continue;
        }
        let Some(return_value) = trimmed.strip_prefix("return") else {
            continue;
        };
        let Some(expected) = return_annotation.as_deref() else {
            continue;
        };
        let expression = return_value.trim();
        let actual = if expression.is_empty() {
            "none".to_string()
        } else {
            static_expr_type(expression, vars, &signatures).unwrap_or_else(|| "any".into())
        };
        if !annotation_matches_expression(expected, &actual, expression) {
            return Err(format!(
                "TypeError at {}:{}: return from '{}' expects {}, got {}",
                file.display(),
                line_index + 1,
                function_name,
                expected,
                actual
            ));
        }
    }
    Ok(())
}
fn split_static_conditional(value: &str) -> Option<(&str, &str, &str)> {
    let rest = value.strip_prefix("if ")?;
    let then_index = rest.find(" then ")?;
    let after_then = &rest[then_index + 6..];
    let else_index = after_then.rfind(" else ")?;
    let condition = rest[..then_index].trim();
    let then_branch = after_then[..else_index].trim();
    let else_branch = after_then[else_index + 6..].trim();
    (!condition.is_empty() && !then_branch.is_empty() && !else_branch.is_empty()).then_some((
        condition,
        then_branch,
        else_branch,
    ))
}

fn static_expr_type(
    raw: &str,
    vars: &HashMap<String, String>,
    signatures: &HashMap<String, StaticSignature>,
) -> Option<String> {
    let value = raw.trim();
    if let Some(inner) = value.strip_suffix('?') {
        let result_type = static_expr_type(inner.trim(), vars, signatures)?;
        return ["result<", "option<"].iter().find_map(|prefix| {
            // `result<T, E>?` unwraps to the ok payload `T`, not the
            // whole `T, E` argument list.
            result_type
                .strip_prefix(prefix)
                .and_then(|rest| rest.strip_suffix('>'))
                .and_then(split_type_args)
                .and_then(|args| args.first().map(|arg| arg.to_string()))
        });
    }
    if let Some((condition, then_branch, else_branch)) = split_static_conditional(value) {
        if static_expr_type(condition, vars, signatures).as_deref() != Some("bool") {
            return None;
        }
        let then_type = static_expr_type(then_branch, vars, signatures)?;
        let else_type = static_expr_type(else_branch, vars, signatures)?;
        return (then_type == else_type).then_some(then_type);
    }
    if let Some(open) = value.rfind('[') {
        if open > 0 && value.ends_with(']') {
            let base = value[..open].trim();
            let index = value[open + 1..value.len() - 1].trim();
            if let Some(base_type) = static_expr_type(base, vars, signatures) {
                let index_type = static_expr_type(index, vars, signatures);
                if base_type.starts_with("list<") {
                    if index_type.as_deref() != Some("number") {
                        return None;
                    }
                    if let Some(element) = base_type.strip_prefix("list<") {
                        return element.strip_suffix('>').map(str::to_string);
                    }
                }
                if base_type.starts_with("map<") {
                    if index_type.as_deref() != Some("text") {
                        return None;
                    }
                    // Split respecting nested `<>`: a plain
                    // `split_once(',')` truncates the value type of
                    // `map<text,map<text,number>>` to `map<text`.
                    if let Some(args) = base_type
                        .strip_prefix("map<")
                        .and_then(|rest| rest.strip_suffix('>'))
                        .and_then(split_type_args)
                    {
                        if args.len() == 2 {
                            return Some(args[1].to_string());
                        }
                    }
                }
            }
        }
    }
    if value.len() >= 2 && value.starts_with('[') && value.ends_with(']') {
        let inner = &value[1..value.len() - 1];
        let mut item_type: Option<String> = None;
        for item in split_static_args(inner) {
            let Some(kind) = static_expr_type(&item, vars, signatures) else {
                continue;
            };
            if let Some(current) = &item_type {
                if current != &kind {
                    item_type = Some("any".into());
                    break;
                }
            } else {
                item_type = Some(kind);
            }
        }
        return Some(generic_type("list", item_type.as_deref().unwrap_or("any")));
    }
    if value.len() >= 2 && value.starts_with('{') && value.ends_with('}') {
        let inner = &value[1..value.len() - 1];
        // Mirror list literals: every entry counts. Taking only
        // the first entry typed `{"a": 1, "b": "x"}` as
        // `map<text,number>`; a heterogeneous map is
        // `map<text,any>` and only `{}` may take a context type.
        let mut value_type: Option<String> = None;
        for entry in split_static_args(inner) {
            if let Some((_, raw_value)) = entry.split_once(':') {
                let Some(kind) = static_expr_type(raw_value, vars, signatures) else {
                    continue;
                };
                if let Some(current) = &value_type {
                    if current != &kind {
                        value_type = Some("any".into());
                        break;
                    }
                } else {
                    value_type = Some(kind);
                }
            }
        }
        return Some(format!(
            "map<text,{}>",
            value_type.as_deref().unwrap_or("any")
        ));
    }
    if let Some(rest) = value.strip_prefix("not ") {
        return (static_expr_type(rest, vars, signatures).as_deref() == Some("bool"))
            .then(|| "bool".to_string());
    }
    if let Some(rest) = value.strip_prefix('-') {
        // Unary minus only: `-1`, `-x`. A binary `a - b` does not
        // start with `-`, and `--` is not a Zepa operator.
        let rest = rest.trim();
        if !rest.is_empty() && !rest.starts_with('-') {
            return (static_expr_type(rest, vars, signatures).as_deref() == Some("number"))
                .then(|| "number".to_string());
        }
    }
    // Top-level comparison of two known, comparable types is
    // `bool` (`return 1 < 2` previously typed as `any` and was
    // rejected). Angle brackets inside annotations/calls are at
    // depth > 0 or fail the operand-type check.
    {
        let mut depth = 0i32;
        let mut quote = None;
        let bytes = value.as_bytes();
        let mut index = 0usize;
        while index < bytes.len() {
            let ch = bytes[index] as char;
            if let Some(q) = quote {
                if ch == q {
                    quote = None;
                }
                index += 1;
                continue;
            }
            if ch == '"' || ch == '\'' {
                quote = Some(ch);
                index += 1;
                continue;
            }
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ if depth == 0 => {
                    for operator in ["==", "!=", "<=", ">=", "<", ">"] {
                        if value[index..].starts_with(operator) {
                            let left = static_expr_type(&value[..index], vars, signatures);
                            let right = static_expr_type(
                                &value[index + operator.len()..],
                                vars,
                                signatures,
                            );
                            if let (Some(left), Some(right)) = (left, right) {
                                let comparable = left == right
                                    || matches!(
                                        (left.as_str(), right.as_str()),
                                        ("number", "number") | ("text", "text")
                                    );
                                if comparable {
                                    return Some("bool".into());
                                }
                            }
                            return None;
                        }
                    }
                }
                _ => {}
            }
            index += 1;
        }
    }
    for operator in ["and", "or"] {
        let terms = split_boolean_terms(value, operator);
        if terms.len() > 1
            && terms
                .iter()
                .all(|term| static_expr_type(term, vars, signatures).as_deref() == Some("bool"))
        {
            return Some("bool".into());
        }
    }
    if let Some(kind) = static_literal_type(value) {
        return Some(kind.to_string());
    }
    if let Some(kind) = vars.get(value) {
        return Some(kind.clone());
    }
    if value.len() >= 2 && value.starts_with('(') && value.ends_with(')') {
        return static_expr_type(&value[1..value.len() - 1], vars, signatures);
    }
    if let Some(open) = value.find('(') {
        if value.ends_with(')') {
            let name = value[..open].trim();
            let close = matching_paren(value, open)?;
            let args = split_static_args(&value[open + 1..close]);
            if name == "ok" || name == "err" {
                let payload = args
                    .first()
                    .and_then(|arg| static_expr_type(arg, vars, signatures))
                    .unwrap_or_else(|| "any".into());
                return Some(generic_type("result", &payload));
            }
            if name == "some" {
                let payload = args
                    .first()
                    .and_then(|arg| static_expr_type(arg, vars, signatures))
                    .unwrap_or_else(|| "any".into());
                return Some(generic_type("option", &payload));
            }
            if name == "option_none" {
                return Some("option<any>".into());
            }
            if let Some(signature) = signatures.get(name) {
                let return_annotation = signature.return_annotation.as_deref()?;
                if signature.type_params.is_empty() {
                    return Some(return_annotation.to_string());
                }
                let bindings = infer_static_call_bindings(
                    &args,
                    &signature.params,
                    &signature.type_params,
                    vars,
                    signatures,
                )?;
                if !signature
                    .type_params
                    .iter()
                    .all(|parameter| bindings.contains_key(parameter))
                {
                    return None;
                }
                return substitute_generic_annotation(return_annotation, &bindings, 0);
            }
        }
    }
    let mut depth = 0i32;
    let mut quote = None;
    for (index, ch) in value.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            continue;
        }
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '+' | '-' | '*' | '/' | '%' if depth == 0 => {
                let left = static_expr_type(&value[..index], vars, signatures);
                let right = static_expr_type(&value[index + ch.len_utf8()..], vars, signatures);
                if ch == '+' && left.as_deref() == Some("text") && right.as_deref() == Some("text")
                {
                    return Some("text".into());
                }
                if left.as_deref() == Some("number") && right.as_deref() == Some("number") {
                    return Some("number".into());
                }
                return None;
            }
            _ => {}
        }
    }
    None
}

fn infer_generic_substitution(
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
        (generic_parts(expected), generic_parts(actual))
    else {
        return false;
    };
    if expected_base != actual_base {
        return false;
    }
    let (Some(expected_args), Some(actual_args)) = (
        split_type_args(expected_inner),
        split_type_args(actual_inner),
    ) else {
        return false;
    };
    // `result<T>` and `result<T, E>` describe the same wrapper at
    // different arities; bind type parameters from the arguments both
    // forms share (an unshared parameter stays unbound and is reported
    // as an incomplete substitution by the caller).
    let arity_ok = expected_args.len() == actual_args.len()
        || (expected_base == "result" && expected_args.len() <= 2 && actual_args.len() <= 2);
    arity_ok
        && expected_args
            .iter()
            .zip(actual_args)
            .all(|(expected, actual)| {
                infer_generic_substitution(expected, actual, type_params, bindings, depth + 1)
            })
}

fn substitute_generic_annotation(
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
    let Some((base, inner)) = generic_parts(annotation) else {
        return Some(annotation.to_string());
    };
    let args = split_type_args(inner)?;
    let substituted = args
        .into_iter()
        .map(|arg| substitute_generic_annotation(arg, bindings, depth + 1))
        .collect::<Option<Vec<_>>>()?;
    Some(format!("{base}<{}>", substituted.join(",")))
}

/// Split a static call argument into `(name, value)` when it is a
/// named argument (`name = value` with a top-level single `=`).
/// Comparisons (`==`, `<=`, `>=`, `!=`) and `=` inside nested
/// brackets/strings are positional expressions, not named args.
fn split_named_static_arg(arg: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut quote = None;
    let bytes = arg.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        let ch = bytes[index] as char;
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            index += 1;
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '=' if depth == 0 => {
                let prev = if index == 0 {
                    None
                } else {
                    Some(bytes[index - 1])
                };
                let next = bytes.get(index + 1).copied();
                if matches!(prev, Some(b'=' | b'<' | b'>' | b'!')) || next == Some(b'=') {
                    return None;
                }
                let name = arg[..index].trim();
                let valid = !name.is_empty()
                    && name.chars().enumerate().all(|(i, c)| {
                        c == '_' || c.is_ascii_alphanumeric() && (i > 0 || !c.is_ascii_digit())
                    });
                return valid.then(|| (name, arg[index + 1..].trim()));
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// Map static call arguments onto parameters the way the runtime
/// binder does: positional args fill parameters in order, named
/// args fill by name (any order, defaults may be skipped), and
/// duplicate / unknown / positional-after-named / missing-required
/// are errors with the runtime's wording. Returns supplied
/// `(param, arg-expression)` pairs in parameter order.
fn map_static_call_args<'a>(
    args: &'a [String],
    params: &'a [Param],
) -> Result<Vec<(&'a Param, &'a str)>, String> {
    let mut supplied: HashMap<&str, &str> = HashMap::new();
    let mut positional_index = 0usize;
    let mut saw_named = false;
    for arg in args {
        if let Some((name, value)) = split_named_static_arg(arg) {
            saw_named = true;
            if supplied.insert(name, value).is_some() {
                return Err(format!("duplicate named argument: {name}"));
            }
        } else {
            if saw_named {
                return Err("positional argument cannot follow a named argument".into());
            }
            let Some(param) = params.get(positional_index) else {
                return Err(format!(
                    "function expects at most {} arguments",
                    params.len()
                ));
            };
            supplied.insert(param.name.as_str(), arg.trim());
            positional_index += 1;
        }
    }
    // Sorted so the reported unknown argument is deterministic,
    // matching the runtime binder.
    let mut unknown = supplied
        .keys()
        .filter(|name| !params.iter().any(|param| param.name == **name))
        .collect::<Vec<_>>();
    unknown.sort();
    if let Some(name) = unknown.first() {
        return Err(format!("unknown named argument: {name}"));
    }
    let mut mapped = Vec::new();
    for param in params {
        if let Some(value) = supplied.get(param.name.as_str()) {
            mapped.push((param, *value));
        } else if param.default.is_none() {
            return Err(format!("missing required argument: {}", param.name));
        }
    }
    Ok(mapped)
}

fn infer_static_call_bindings(
    args: &[String],
    params: &[Param],
    type_params: &[String],
    vars: &HashMap<String, String>,
    signatures: &HashMap<String, StaticSignature>,
) -> Option<HashMap<String, String>> {
    let mut bindings = HashMap::new();
    // Named arguments bind by parameter name, not position, so a
    // reordered generic call still infers the same substitution.
    let mapped = map_static_call_args(args, params).ok()?;
    for (param, arg) in mapped {
        let Some(expected) = param.annotation.as_deref() else {
            continue;
        };
        let Some(actual) = static_expr_type(arg, vars, signatures) else {
            continue;
        };
        // A concrete annotation that mismatches is the call
        // validator's argument error, not a generic substitution
        // failure; only annotations mentioning a type parameter
        // participate in inference.
        let mentions_type_param = type_params.iter().any(|parameter| {
            expected
                .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                .any(|token| token == parameter)
        });
        if !mentions_type_param {
            continue;
        }
        if !infer_generic_substitution(expected, &actual, type_params, &mut bindings, 0) {
            return None;
        }
    }
    Some(bindings)
}

/// `annotation_matches`, plus the empty collection literals:
/// `[]`/`{}` and heterogeneous literals both infer
/// `list<any>`/`map<text,any>`, but only the empty literal has
/// no element that could disagree with the element type its
/// context fixes, so only it may take that type. A heterogeneous
/// literal stays `any`-element and is rejected against
/// `list<T>`/`map<text,T>` by the plain check above.
fn annotation_matches_expression(expected: &str, actual: &str, expression: &str) -> bool {
    if annotation_matches(expected, actual) {
        return true;
    }
    let expression = expression.trim();
    let empty_literal = |open: char, close: char| {
        expression.starts_with(open)
            && expression.ends_with(close)
            && expression[1..expression.len() - 1].trim().is_empty()
    };
    (expected.trim().starts_with("list<") && empty_literal('[', ']'))
        || (expected.trim().starts_with("map<") && empty_literal('{', '}'))
}

#[allow(clippy::too_many_arguments)]
fn validate_static_call(
    name: &str,
    args: &[String],
    params: &[Param],
    type_params: &[String],
    vars: &HashMap<String, String>,
    signatures: &HashMap<String, StaticSignature>,
    file: &Path,
    line: usize,
    column: usize,
) -> Result<(), String> {
    let required = params
        .iter()
        .filter(|param| param.default.is_none())
        .count();
    if args.len() < required || args.len() > params.len() {
        return Err(format!(
            "TypeError at {}:{}:{}: function '{}' expects {} to {} arguments, got {}",
            file.display(),
            line,
            column,
            name,
            required,
            params.len(),
            args.len()
        ));
    }
    let mapped = map_static_call_args(args, params).map_err(|error| {
        format!(
            "TypeError at {}:{}:{}: {error}",
            file.display(),
            line,
            column
        )
    })?;
    let bindings = infer_static_call_bindings(args, params, type_params, vars, signatures);
    let bindings = if type_params.is_empty() {
        HashMap::new()
    } else {
        let Some(bindings) = bindings.filter(|bindings| {
            type_params
                .iter()
                .all(|parameter| bindings.contains_key(parameter))
        }) else {
            return Err(format!(
                "TypeError at {}:{}:{}: generic argument substitution for '{}' is inconsistent",
                file.display(),
                line,
                column,
                name
            ));
        };
        bindings
    };
    for (param, arg) in mapped {
        if let Some(expected) = param.annotation.as_deref() {
            if expected == "any" {
                continue;
            }
            if let Some(actual) = static_expr_type(arg, vars, signatures) {
                let expected = substitute_generic_annotation(expected, &bindings, 0)
                    .unwrap_or_else(|| expected.to_string());
                if !annotation_matches_expression(&expected, &actual, arg) {
                    return Err(format!(
                        "TypeError at {}:{}:{}: argument '{}' for '{}' expects {}, got {}",
                        file.display(),
                        line,
                        column,
                        param.name,
                        name,
                        expected,
                        actual
                    ));
                }
            }
        }
    }
    Ok(())
}

fn split_boolean_terms(condition: &str, operator: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut quote = None;
    let bytes = condition.as_bytes();
    let token = format!(" {operator} ");
    let mut index = 0usize;
    while index < bytes.len() {
        let ch = bytes[index] as char;
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            index += 1;
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            index += 1;
            continue;
        }
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && condition[index..].starts_with(&token) {
            terms.push(condition[start..index].trim().to_string());
            index += token.len();
            start = index;
        } else {
            index += 1;
        }
    }
    terms.push(condition[start..].trim().to_string());
    terms
}

/// First argument of a generic type argument list, respecting nested
/// `<>` (e.g. `result<list<number>, text>` -> `list<number>`).
fn first_type_argument(inner: &str) -> Option<&str> {
    let mut depth = 0usize;
    for (index, character) in inner.char_indices() {
        match character {
            '<' => depth += 1,
            '>' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => return Some(&inner[..index]),
            _ => {}
        }
    }
    Some(inner)
}

fn single_narrowed_type(
    condition: &str,
    vars: &HashMap<String, String>,
) -> Option<(String, String)> {
    let condition = condition.trim();
    let condition = if condition.starts_with('(') && condition.ends_with(')') {
        &condition[1..condition.len() - 1]
    } else {
        condition
    };
    // `is_err` deliberately does not narrow: the error branch keeps
    // the result wrapper type so `if is_err(checked): return checked`
    // propagates the `ResultErr` itself. `is_some` / `is_ok` narrow
    // statically to the payload; at runtime the wrapper is kept and
    // typed boundaries (typed let/parameter/return) unwrap it, so
    // `if is_ok(checked): return checked` likewise propagates the
    // `ResultOk` itself.
    let (guard, argument) = ["is_some", "is_ok"].iter().find_map(|guard| {
        let prefix = format!("{guard}(");
        let argument = condition.strip_prefix(&prefix)?.strip_suffix(')')?;
        Some((*guard, argument.trim()))
    })?;
    if argument.is_empty() || argument.contains('(') || argument.contains(' ') {
        return None;
    }
    let kind = vars.get(argument)?;
    let prefix = if guard == "is_some" {
        "option<"
    } else {
        "result<"
    };
    let inner = kind.strip_prefix(prefix)?.strip_suffix('>')?;
    // `result<T, E>` narrows to the ok payload `T` only; taking the
    // whole `T, E` text would type the branch variable as neither.
    let payload = if guard == "is_ok" {
        first_type_argument(inner)?
    } else {
        inner
    };
    Some((argument.to_string(), payload.trim().to_string()))
}

fn else_narrowed_branch_type(
    condition: &str,
    vars: &HashMap<String, String>,
) -> Option<(String, String)> {
    let condition = condition.trim();
    let argument = condition
        .strip_prefix("is_option_none(")?
        .strip_suffix(')')?
        .trim();
    if argument.is_empty() || argument.contains('(') || argument.contains(' ') {
        return None;
    }
    let kind = vars.get(argument)?;
    let payload = kind.strip_prefix("option<")?.strip_suffix('>')?;
    Some((argument.to_string(), payload.to_string()))
}

fn narrowed_branch_types(condition: &str, vars: &HashMap<String, String>) -> Vec<(String, String)> {
    let condition = condition.trim();
    let conjunction = split_boolean_terms(condition, "and");
    if conjunction.len() > 1 {
        return conjunction
            .iter()
            .filter_map(|term| single_narrowed_type(term, vars))
            .collect();
    }
    if let Some(single) = single_narrowed_type(condition, vars) {
        return vec![single];
    }
    let disjunction = split_boolean_terms(condition, "or");
    if disjunction.len() > 1 {
        let candidates = disjunction
            .iter()
            .filter_map(|term| single_narrowed_type(term, vars))
            .collect::<Vec<_>>();
        // Every disjunct must narrow identically: in
        // `is_some(m) or flag` the branch can be entered with
        // `m` still `option_none()`, so narrowing there is
        // unsound.
        if candidates.len() == disjunction.len()
            && candidates
                .iter()
                .all(|candidate| candidate == &candidates[0])
        {
            return candidates;
        }
    }
    Vec::new()
}

/// The code portion of a line: everything before a `#` comment that
/// starts outside a string literal. The lexer already discards
/// comments, but the line-based static checker below scans raw text,
/// so without this a comment mentioning `route()` was type-checked
/// as a real zero-argument call. A `#` inside a string is data and
/// does not start a comment.
fn code_before_comment(line: &str) -> &str {
    let mut in_string = false;
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
        } else if ch == '"' {
            in_string = true;
        } else if ch == '#' {
            return &line[..index];
        }
    }
    line
}

/// True when the byte at `index` sits inside a string literal, so a
/// `(` there is text, not a call.
fn inside_string_literal(line: &str, index: usize) -> bool {
    let mut in_string = false;
    let mut escaped = false;
    for (position, ch) in line.char_indices() {
        if position >= index {
            break;
        }
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
        } else if ch == '"' {
            in_string = true;
        }
    }
    in_string
}

fn validate_function_calls(
    source: &str,
    file: &Path,
    imported_signatures: &HashMap<String, StaticSignature>,
) -> Result<(), String> {
    let mut signatures = imported_signatures.clone();
    for (line_index, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        if let Some(rest) = static_function_header_rest(trimmed) {
            let (name, type_params, params, return_annotation) = parse_static_function_header(rest)
                .map_err(|error| {
                    format!(
                        "SyntaxError at {}:{}:1: {error}",
                        file.display(),
                        line_index + 1
                    )
                })?;
            signatures.insert(
                name,
                StaticSignature {
                    params,
                    type_params,
                    return_annotation,
                },
            );
        }
    }
    let mut vars: HashMap<String, String> = HashMap::new();
    let mut branch_scopes: Vec<(usize, HashMap<String, String>)> = Vec::new();
    let mut pending_else: Option<(usize, String)> = None;
    for (line_index, raw_line) in source.lines().enumerate() {
        // Comments are not code: never type-check `fnname()` mentions
        // inside them (full-line or trailing).
        let line = code_before_comment(raw_line);
        let indent = line.chars().take_while(|ch| *ch == ' ').count();
        let trimmed = line.trim();
        // Blank/comment-only lines have indent 0 but do not end a
        // scope.
        while !trimmed.is_empty()
            && branch_scopes
                .last()
                .is_some_and(|(scope_indent, _)| indent <= *scope_indent)
        {
            if let Some((_, previous)) = branch_scopes.pop() {
                vars = previous;
            }
        }
        if trimmed == "else:" {
            if let Some((if_indent, condition)) = pending_else.take() {
                if if_indent == indent {
                    if let Some((name, kind)) = else_narrowed_branch_type(&condition, &vars) {
                        let previous = vars.clone();
                        vars.insert(name, kind);
                        branch_scopes.push((indent, previous));
                    }
                }
            }
        } else if pending_else
            .as_ref()
            .is_some_and(|(if_indent, _)| indent <= *if_indent)
        {
            pending_else = None;
        }
        if let Some(rest) = static_function_header_rest(trimmed) {
            // Parameters are in scope for call checking inside the
            // body (mirrors validate_function_returns): without
            // this, `id(n)` for a `number` parameter typed as
            // unknown and generic substitution falsely failed,
            // while plain mismatches were silently skipped.
            if let Ok((_, _, params, _)) = parse_static_function_header(rest) {
                let previous = vars.clone();
                for param in &params {
                    if let Some(annotation) = &param.annotation {
                        vars.insert(param.name.clone(), annotation.clone());
                    } else {
                        vars.remove(&param.name);
                    }
                }
                branch_scopes.push((indent, previous));
            }
            continue;
        }
        if let Some(condition) = trimmed
            .strip_prefix("if ")
            .or_else(|| trimmed.strip_prefix("while "))
        {
            let condition = condition.trim_end_matches(':').trim();
            if let Some(kind) = static_expr_type(condition, &vars, &signatures) {
                if kind != "bool" {
                    return Err(format!(
                        "TypeError at {}:{}:1: control-flow condition expects bool, got {}",
                        file.display(),
                        line_index + 1,
                        kind
                    ));
                }
            }
            if trimmed.starts_with("if ") || trimmed.starts_with("while ") {
                if trimmed.starts_with("if ") {
                    pending_else = Some((indent, condition.to_string()));
                }
                let narrowed = narrowed_branch_types(condition, &vars);
                if !narrowed.is_empty() {
                    let previous = vars.clone();
                    for (name, kind) in narrowed {
                        vars.insert(name, kind);
                    }
                    branch_scopes.push((indent, previous));
                }
            }
        }
        if let Some(rest) = trimmed.strip_prefix("let ") {
            if let Some((left, right)) = rest.split_once('=') {
                let (name, annotation) = left
                    .trim()
                    .split_once(':')
                    .map(|(n, ty)| (n.trim(), Some(ty.trim())))
                    .unwrap_or((left.trim(), None));
                if let Some((condition, then_branch, else_branch)) =
                    split_static_conditional(right.trim())
                {
                    let condition_type = static_expr_type(condition, &vars, &signatures);
                    if condition_type.as_deref() != Some("bool") {
                        return Err(format!(
                            "TypeError at {}:{}:1: conditional expression expects bool condition",
                            file.display(),
                            line_index + 1
                        ));
                    }
                    let then_type = static_expr_type(then_branch, &vars, &signatures);
                    let else_type = static_expr_type(else_branch, &vars, &signatures);
                    if then_type.is_some() && else_type.is_some() && then_type != else_type {
                        return Err(format!(
                            "TypeError at {}:{}:1: conditional branches must have compatible types, got {} and {}",
                            file.display(),
                            line_index + 1,
                            then_type.unwrap_or_default(),
                            else_type.unwrap_or_default()
                        ));
                    }
                }
                if let Some(kind) = static_expr_type(right, &vars, &signatures) {
                    if let Some(expected) = annotation {
                        if !is_allowed_annotation(expected) {
                            return Err(format!(
                                "TypeError at {}:{}:1: unknown type annotation '{}'",
                                file.display(),
                                line_index + 1,
                                expected
                            ));
                        }
                        if !annotation_matches_expression(expected, &kind, right) {
                            return Err(format!(
                                "TypeError at {}:{}:1: variable '{}' expects {}, got {}",
                                file.display(),
                                line_index + 1,
                                name,
                                expected,
                                kind
                            ));
                        }
                        vars.insert(name.to_string(), expected.to_string());
                    } else {
                        vars.insert(name.to_string(), kind);
                    }
                }
            }
        } else if !trimmed.contains("==")
            && !trimmed.contains("!=")
            && !trimmed.contains("<=")
            && !trimmed.contains(">=")
        {
            if let Some((name, right)) = trimmed.split_once('=') {
                let name = name.trim();
                if !name.contains(' ') && !name.contains('(') {
                    if let Some(kind) = static_expr_type(right, &vars, &signatures) {
                        if let Some(expected) = vars.get(name) {
                            if !annotation_matches_expression(expected, &kind, right) {
                                return Err(format!(
                                    "TypeError at {}:{}:1: variable '{}' expects {}, got {}",
                                    file.display(),
                                    line_index + 1,
                                    name,
                                    expected,
                                    kind
                                ));
                            }
                        }
                        vars.insert(name.to_string(), kind);
                    }
                }
            }
        }
        let mut search_from = 0usize;
        while search_from < line.len() {
            let Some(relative) = line[search_from..].find('(') else {
                break;
            };
            let open = search_from + relative;
            if inside_string_literal(line, open) {
                search_from = open + 1;
                continue;
            }
            let prefix = &line[..open];
            let name_start = prefix
                .char_indices()
                .rev()
                .find(|(_, ch)| !ch.is_ascii_alphanumeric() && *ch != '_')
                .map(|(index, _)| index + 1)
                .unwrap_or(0);
            let name = &prefix[name_start..];
            if let Some(signature) = signatures.get(name) {
                if let Some(close) = matching_paren(line, open) {
                    let args_text = &line[open + 1..close];
                    let args = if args_text.trim().is_empty() {
                        Vec::new()
                    } else {
                        split_static_args(args_text)
                    };
                    // A method call (`user.greet()`) supplies the
                    // receiver implicitly, so a leading `self`
                    // parameter is not a call argument.
                    let is_method_call = prefix[..name_start].ends_with('.');
                    let params = if is_method_call
                        && signature
                            .params
                            .first()
                            .is_some_and(|param| param.name == "self")
                    {
                        &signature.params[1..]
                    } else {
                        &signature.params[..]
                    };
                    validate_static_call(
                        name,
                        &args,
                        params,
                        &signature.type_params,
                        &vars,
                        &signatures,
                        file,
                        line_index + 1,
                        name_start + 1,
                    )?;
                }
            }
            search_from = open + 1;
        }
    }
    Ok(())
}

/// Wrap a `parse_program` error in the `Kind at file:line:column:`
/// diagnostic format the CLI JSON and LSP producers classify from.
/// Block-level parser messages carry a real position as
/// `... at line N`; statement/expression errors only carry a
/// statement-local `at 1:C` span, so those point at line 1 rather
/// than inventing a line the parser did not report.
/// An unknown type annotation is a TypeError on every other surface
/// (signature/call validation), so keep that kind here too instead of
/// reporting it as syntax just because the parser found it first.
pub(crate) fn parse_diagnostic(file: &Path, error: &str) -> String {
    let kind = if error.contains("unknown type annotation") {
        "TypeError"
    } else {
        "SyntaxError"
    };
    let mut line = 1usize;
    let mut column = 1usize;
    if let Some((_, rest)) = error.rsplit_once(" at line ") {
        if let Ok(parsed) = rest.trim().parse::<usize>() {
            line = parsed;
        }
    } else if let Some((_, rest)) = error.rsplit_once(" at ") {
        // Embedded `at L:C` span (lexer/parser message): surface the
        // same line/column the message reports instead of pinning
        // 1:1, so CLI JSON and LSP agree with the human message.
        let span = rest.split([':', ' ']).collect::<Vec<_>>();
        if span.len() >= 2 {
            if let (Ok(parsed_line), Ok(parsed_column)) =
                (span[0].parse::<usize>(), span[1].parse::<usize>())
            {
                if parsed_line > 0 && parsed_column > 0 {
                    line = parsed_line;
                    column = parsed_column;
                }
            }
        }
    }
    format!("{kind} at {}:{line}:{column}: {error}", file.display())
}

pub(crate) fn source_diagnostics(source: &str, file: &Path) -> Vec<String> {
    let mut diagnostics = lint_source(source);
    // Same producers, same order as `zepa check` (validate_project):
    // signature annotations, return types, call/let type checks, then
    // parse so syntax errors (e.g. a missing block colon) are reported
    // instead of passing silently. Only the first error is pushed,
    // matching the CLI's single-diagnostic contract.
    let error = validate_function_signatures(source, file)
        .and_then(|()| validate_function_returns(source, file))
        .and_then(|()| validate_function_calls(source, file, &HashMap::new()))
        .and_then(|()| {
            ast::parse_program(source)
                .map(|_| ())
                .map_err(|error| parse_diagnostic(file, &error))
        });
    if let Err(error) = error {
        diagnostics.push(error);
    }
    diagnostics
}
fn json_escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}
fn lint_source(source: &str) -> Vec<String> {
    let mut issues = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let number = index + 1;
        if line.contains('\t') {
            issues.push(format!("line {number}: tabs are not allowed; use spaces"));
        }
        if line.trim_end() != line {
            issues.push(format!("line {number}: trailing whitespace"));
        }
        if line.len() > 120 {
            issues.push(format!("line {number}: line exceeds 120 characters"));
        }
    }
    issues
}

/// Validate one source file (`zepa check file.zp`, with or without
/// `--json`): same chain as validate_project / source_diagnostics —
/// signatures, returns, calls, then parse last via parse_diagnostic
/// so code/kind/line match project check.
pub(crate) fn validate_source_file(path: &Path) -> Result<String, String> {
    let source = read_limited_text(path, "source read")?;
    validate_function_signatures(&source, path)?;
    validate_function_returns(&source, path)?;
    validate_function_calls(&source, path, &HashMap::new())?;
    ast::parse_program(&source).map_err(|error| parse_diagnostic(path, &error))?;
    Ok(path.display().to_string())
}

fn print_project_json(dir: &Path) {
    let result = if dir.is_file() {
        validate_source_file(dir)
    } else {
        validate_project(dir)
    };
    match result {
        Ok(info) => println!(
            "{{\"ok\":true,\"schema\":\"zepa.check\",\"schema_version\":1,\"diagnostics\":[],\"project\":\"{}\"}}",
            json_escape(&info)
        ),
        Err(error) => {
            let diagnostic = ZepaError::from_message(error);
            println!(
                "{{\"ok\":false,\"schema\":\"zepa.check\",\"schema_version\":1,\"diagnostics\":[{}],{}}}",
                diagnostic.json_object(),
                diagnostic.json_fields()
            );
            process::exit(1);
        }
    }
}
fn legacy_configuration_directory() -> String {
    #[cfg(target_os = "windows")]
    {
        env::var("APPDATA")
            .or_else(|_| env::var("LOCALAPPDATA"))
            .unwrap_or_else(|_| ".".into())
    }
    #[cfg(target_os = "macos")]
    {
        env::var("HOME")
            .map(|home| format!("{home}/Library/Application Support"))
            .unwrap_or_else(|_| ".".into())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        env::var("XDG_CONFIG_HOME")
            .or_else(|_| env::var("HOME").map(|home| format!("{home}/.config")))
            .unwrap_or_else(|_| ".".into())
    }
}

fn legacy_configuration_path(name: &str) -> Result<String, String> {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name == "." || name == ".." {
        return Err("config_path expects a single relative file name".into());
    }
    Ok(Path::new(&legacy_configuration_directory())
        .join(name)
        .to_string_lossy()
        .into())
}

#[cfg(feature = "host")]
pub use cli::run_cli;

#[cfg(test)]
mod zepa_error_tests {
    use super::*;

    #[test]
    fn classifies_type_errors_and_preserves_location() {
        let error = ZepaError::from_message("TypeError at main.zp:4:12: expected number, got text");
        assert_eq!(error.kind(), "TypeError");
        assert_eq!(error.parts().1, "main.zp");
        assert_eq!(error.parts().2, 4);
        assert_eq!(error.parts().3, 12);
        assert!(error.to_string().contains("TypeError at main.zp:4:12"));
    }

    #[test]
    fn classifies_io_and_file_errors() {
        assert_eq!(
            ZepaError::from_message("cannot read missing.zp: No such file").kind(),
            "FileNotFound"
        );
        assert_eq!(
            ZepaError::from_message("cannot write output.zp: permission denied").kind(),
            "PermissionError"
        );
        assert_eq!(
            ZepaError::from_message("cannot read config.zp: I/O failure").kind(),
            "IOError"
        );
    }

    #[test]
    fn unknown_errors_use_project_kind_without_losing_message() {
        let error = ZepaError::from_message("module import failed");
        assert_eq!(error.kind(), "ProjectError");
        assert!(error.to_string().contains("module import failed"));
    }

    #[test]
    fn source_diagnostics_match_cli_signature_and_syntax_errors() {
        // Unknown signature annotation: TypeError, like `zepa check`.
        let diagnostics = source_diagnostics(
            "fn bad(value: unknown_type) -> number:\n    return 1\n",
            Path::new("main.zp"),
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        let error = ZepaError::from_message(diagnostics[0].clone());
        assert_eq!(error.kind(), "TypeError");
        assert_eq!(error.code(), "ZEPA-TYPE-001");
        assert_eq!(error.parts().2, 1);

        // Return type mismatch: TypeError, like `zepa check`.
        let diagnostics = source_diagnostics(
            "fn load() -> number:\n    return \"x\"\n",
            Path::new("main.zp"),
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(
            ZepaError::from_message(diagnostics[0].clone()).kind(),
            "TypeError"
        );

        // Missing block colon: SyntaxError from the full parse.
        let diagnostics = source_diagnostics("if true\n    say \"x\"\n", Path::new("main.zp"));
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        let error = ZepaError::from_message(diagnostics[0].clone());
        assert_eq!(error.kind(), "SyntaxError");
        assert_eq!(error.code(), "ZEPA-SYNTAX-001");

        // Missing colon on the other block headers is caught too.
        for source in [
            "while true\n    break\n",
            "for item in [1]\n    say item\n",
            "fn load()\n    return 1\n",
            "class Box\n    pass\n",
        ] {
            let diagnostics = source_diagnostics(source, Path::new("main.zp"));
            assert!(
                diagnostics
                    .iter()
                    .any(|item| ZepaError::from_message(item.clone()).kind() == "SyntaxError"),
                "accepted {source:?}: {diagnostics:?}"
            );
        }

        // Embedded parser span surfaces as line/column, not pinned 1:1,
        // and lexer failures classify as SyntaxError (not ProjectError).
        for (source, column) in [
            ("let values = [1, 2\n", 6usize),
            ("let value = \"unterminated\n", 1),
            ("let value = 99999999999999999999999999\n", 1),
        ] {
            let diagnostics = source_diagnostics(source, Path::new("main.zp"));
            assert_eq!(diagnostics.len(), 1, "{source:?}: {diagnostics:?}");
            let error = ZepaError::from_message(diagnostics[0].clone());
            assert_eq!(error.kind(), "SyntaxError", "{source:?}");
            assert_eq!(error.code(), "ZEPA-SYNTAX-001", "{source:?}");
            assert_eq!(error.parts().2, 1, "{source:?}");
            assert_eq!(error.parts().3, column, "{source:?}: {diagnostics:?}");
        }

        // Valid source stays clean; style lint stays a lone warning.
        let diagnostics = source_diagnostics(
            "let value: number = 1 + 2\nsay value\n",
            Path::new("main.zp"),
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let diagnostics = source_diagnostics(
            "let value: number = 1   \nsay value\n",
            Path::new("main.zp"),
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(diagnostics[0].contains("trailing whitespace"));
    }

    #[test]
    fn rejects_oversized_user_files_before_reading() {
        let path = std::env::temp_dir().join("zepa_oversized_file_test.zp");
        std::fs::write(&path, vec![b'x'; (MAX_FILE_BYTES + 1) as usize]).unwrap();
        let result = read_limited_text(&path, "test read");
        let _ = std::fs::remove_file(&path);
        let error = result.expect_err("oversized files must be rejected");
        assert!(error.contains("file exceeds"));
    }

    #[test]
    fn normal_programs_do_not_fallback_to_legacy_line_execution() {
        let error = run_checked("use core", Path::new("."))
            .expect_err("AST import semantics should reject an unresolved module");
        assert!(error.message().contains("module not found: core"));
    }

    #[test]
    fn compatibility_expression_supports_callable_aliases() {
        let mut context = ExecutionContext::new();
        let mut vars = HashMap::new();
        let mut funcs = HashMap::new();
        funcs.insert(
            "increment".into(),
            Rc::new(Function {
                visibility: "public".into(),
                params: vec![Param {
                    name: "value".into(),
                    annotation: Some("number".into()),
                    default: None,
                }],
                type_params: Vec::new(),
                return_annotation: Some("number".into()),
                is_async: false,
                body: vec!["return value + 1".into()],
                ast_body: None,
                closure: EnvFrame::from_map(&HashMap::new()),
            }),
        );
        let alias_tokens = lexer::tokenize("increment").expect("alias expression should tokenize");
        let alias = ExprParser::new(&alias_tokens, &vars, &funcs, &mut context)
            .parse_complete()
            .expect("legacy function names should produce callable values");
        assert_eq!(alias.show(), "<callable>");
        vars.insert("alias".into(), alias);
        let call_tokens = lexer::tokenize("alias(4)").expect("call expression should tokenize");
        let result = ExprParser::new(&call_tokens, &vars, &funcs, &mut context)
            .parse_complete()
            .expect("callable aliases should be invokable");
        assert_eq!(result, Value::Number(5));
    }

    #[test]
    fn closure_return_uses_captured_parameter_types() {
        let source = "fn make_adder(n: number):\n    fn add(x: number) -> number:\n        return x + n\n    return add\n";
        validate_function_returns(source, Path::new("main.zp"))
            .expect("captured typed parameter must not type as any");
    }

    #[test]
    fn method_call_does_not_count_self_as_argument() {
        let source = "class User:\n    fn greet(self):\n        return \"hi\"\nlet user = new(\"User\")\nsay user.greet()\n";
        validate_function_calls(source, Path::new("main.zp"), &HashMap::new())
            .expect("receiver supplies self implicitly");
    }

    #[test]
    fn comment_and_string_call_mentions_are_not_type_checked() {
        // Regression (api template, 2026-12-25): a comment mentioning
        // `route()` was scanned as a real zero-argument call and
        // failed `zepa check`. Full-line and trailing comments, and
        // string literals, are not calls.
        let source = "# turning requests into route() calls\nfn route(method, path, body):\n    return 200\nlet health = route(\"GET\", \"/health\", {}) # call route() directly\nsay \"route() in a string\"\nsay \"# not a comment\"\n";
        validate_function_calls(source, Path::new("main.zp"), &HashMap::new())
            .expect("comment/string mentions are not calls");
        // A real bad call after a `#` inside a string still errors:
        // the string `#` must not hide the rest of the line.
        let bad = "fn route(method, path, body):\n    return 200\nlet label = \"#\" + route()\n";
        let error = validate_function_calls(bad, Path::new("main.zp"), &HashMap::new())
            .expect_err("real zero-argument call must still fail");
        assert!(error.contains("expects 3 to 3 arguments, got 0"), "{error}");
    }

    #[test]
    fn validate_source_file_accepts_single_file_check() {
        // `zepa check file.zp` without --json must validate the file
        // itself, not look for a project manifest beside it.
        let path = std::env::temp_dir().join("zepa_check_single_file_test.zp");
        std::fs::write(
            &path,
            "# route() mention\nfn route(a, b, c):\n    return a\nsay route(1, 2, 3)\n",
        )
        .unwrap();
        let result = validate_source_file(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            result.expect("valid single file"),
            path.display().to_string()
        );
    }

    #[test]
    fn option_narrowing_binds_payload_at_runtime() {
        let source = "fn need_number(value: number) -> number:\n    return value\nlet maybe: option<number> = some(7)\nif is_some(maybe):\n    say need_number(maybe)\n";
        run_checked(source, Path::new(".")).expect("narrowed branch sees the payload value");
    }

    #[test]
    fn result_err_branch_keeps_wrapper_for_propagation() {
        // The Web scaffold idiom: `if is_err(checked): return checked`
        // must return the ResultErr itself, not the error payload.
        let source = "fn propagate():\n    let checked = err(\"invalid\")\n    if is_err(checked):\n        return checked\n    return ok(1)\nlet result = propagate()\nassert(is_err(result), \"is_err branch must return the ResultErr wrapper\")\n";
        run_checked(source, Path::new(".")).expect("error branch keeps the result wrapper");
    }

    #[test]
    fn result_ok_branch_keeps_wrapper_for_propagation() {
        // Symmetric with `is_err`: `if is_ok(checked): return checked`
        // must return the ResultOk itself, not the ok payload.
        let source = "fn propagate_ok():\n    let checked = ok(7)\n    if is_ok(checked):\n        return checked\n    return err(\"missing\")\nlet result = propagate_ok()\nassert(is_ok(result), \"is_ok branch must return the ResultOk wrapper\")\nassert(unwrap(result) == 7, \"ResultOk payload must be preserved\")\n";
        run_checked(source, Path::new(".")).expect("ok branch keeps the result wrapper");
    }

    #[test]
    fn result_ok_typed_boundaries_unwrap_payload() {
        // Narrowing still gives payload access where a payload type is
        // explicitly expected: typed parameter and typed let.
        let source = "fn need_number(value: number) -> number:\n    return value\nlet checked: result<number, text> = ok(7)\nif is_ok(checked):\n    let payload: number = checked\n    assert(payload == 7, \"typed let must see the ok payload\")\n    assert(need_number(checked) == 7, \"typed parameter must see the ok payload\")\n";
        run_checked(source, Path::new(".")).expect("typed boundaries unwrap the ok payload");
    }

    #[test]
    fn result_ok_narrowing_types_ok_payload_only() {
        let source = "let checked: result<number, text> = ok(7)\nif is_ok(checked):\n    let payload: number = checked\n    say payload\n";
        validate_function_calls(source, Path::new("main.zp"), &HashMap::new())
            .expect("is_ok narrows result<number, text> to number");
    }

    #[test]
    fn result_two_argument_annotation_in_signatures() {
        // `result<T, E>` must be accepted in parameter and return
        // annotations, not only in `let` annotations.
        let source = "fn load() -> result<number, text>:\n    return ok(7)\nfn describe(value: result<number, text>) -> text:\n    if is_ok(value):\n        return \"ok\"\n    return \"err\"\nlet checked: result<number, text> = load()\nassert(describe(checked) == \"ok\", \"result<number, text> signature must be accepted\")\nlet failed: result<number, text> = err(\"missing\")\nassert(describe(failed) == \"err\", \"error payload must match the second type argument\")\n";
        run_checked(source, Path::new("."))
            .expect("result<number, text> parameter and return annotations");
    }

    #[test]
    fn generic_substitution_bridges_result_arities() {
        let type_params = vec!["T".to_string(), "E".to_string()];
        // Two-argument expectation, one-argument actual (the shape
        // `ok()`/`err()` inference produces): the shared argument
        // binds, the unshared one stays unbound.
        let mut bindings = HashMap::new();
        assert!(infer_generic_substitution(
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
        assert!(infer_generic_substitution(
            "result<T>",
            "result<number, text>",
            &type_params,
            &mut bindings,
            0,
        ));
        assert_eq!(bindings.get("T").map(String::as_str), Some("number"));
        // Other wrappers keep exact-arity matching.
        let mut bindings = HashMap::new();
        assert!(!infer_generic_substitution(
            "option<T>",
            "option<number, text>",
            &type_params,
            &mut bindings,
            0,
        ));
        // Result arities outside 1..=2 never bridge.
        let mut bindings = HashMap::new();
        assert!(!infer_generic_substitution(
            "result<T, E, bool>",
            "result<number>",
            &type_params,
            &mut bindings,
            0,
        ));
    }

    #[test]
    fn generic_result_two_argument_parameter_accepts_ok_value() {
        // `ok(7)` infers as one-argument `result<number>` statically
        // and at runtime; a generic `result<T, text>` parameter must
        // still bind `T = number` instead of failing substitution.
        let source = "fn keep_result<T>(value: result<T, text>) -> result<T, text>:\n    return value\nlet checked: result<number, text> = keep_result(ok(7))\nassert(is_ok(checked), \"generic result parameter must keep the ok wrapper\")\nassert(unwrap(checked) == 7, \"generic result parameter must keep the ok payload\")\n";
        run_checked(source, Path::new("."))
            .expect("generic result<T, text> parameter accepts ok(7)");
    }

    #[test]
    fn generic_substitution_any_binding_is_tentative() {
        let type_params = vec!["T".to_string()];
        // `option_none()` infers `option<any>`: the `any` must not
        // pin `T`, so a later concrete actual still binds.
        let mut bindings = HashMap::new();
        assert!(infer_generic_substitution(
            "option<T>",
            "option<any>",
            &type_params,
            &mut bindings,
            0,
        ));
        assert!(infer_generic_substitution(
            "T",
            "number",
            &type_params,
            &mut bindings,
            0,
        ));
        assert_eq!(bindings.get("T").map(String::as_str), Some("number"));
        // Concrete first: a later `any` keeps the concrete binding.
        let mut bindings = HashMap::new();
        assert!(infer_generic_substitution(
            "T",
            "number",
            &type_params,
            &mut bindings,
            0,
        ));
        assert!(infer_generic_substitution(
            "list<T>",
            "list<any>",
            &type_params,
            &mut bindings,
            0,
        ));
        assert_eq!(bindings.get("T").map(String::as_str), Some("number"));
        // Two different concrete actuals still conflict.
        let mut bindings = HashMap::new();
        assert!(infer_generic_substitution(
            "T",
            "number",
            &type_params,
            &mut bindings,
            0,
        ));
        assert!(!infer_generic_substitution(
            "T",
            "text",
            &type_params,
            &mut bindings,
            0,
        ));
    }

    #[test]
    fn generic_pick_accepts_option_none_and_empty_list() {
        // The element type comes from the concrete argument, not
        // from `option_none()` / `[]`, in either argument order.
        let source = "fn pick<T>(first: option<T>, second: T) -> T:\n    return second\nassert(pick(option_none(), 7) == 7, \"option_none must not pin T to any\")\nfn first_or<T>(items: list<T>, fallback: T) -> T:\n    return fallback\nassert(first_or([], 7) == 7, \"empty list must not pin T to any\")\nfn fallback_first<T>(fallback: T, items: list<T>) -> T:\n    return fallback\nassert(fallback_first(7, []) == 7, \"concrete binding must survive a later empty list\")\n";
        run_checked(source, Path::new(".")).expect("generic any bindings are tentative");
    }

    #[test]
    fn empty_list_takes_context_type_but_heterogeneous_does_not() {
        // `[]` and `[1, "wrong"]` both infer `list<any>`; only the
        // empty literal may take the element type its context fixes.
        let valid = "let numbers: list<number> = []\nfn first_or<T>(items: list<T>, fallback: T) -> T:\n    return fallback\nlet picked: number = first_or([], 7)\nlet other: number = first_or([1, 2], 7)\nnumbers = []\n";
        validate_function_calls(valid, Path::new("main.zp"), &HashMap::new())
            .expect("empty list takes the context element type");
        let returns = "fn empty() -> list<number>:\n    return []\n";
        validate_function_returns(returns, Path::new("main.zp"))
            .expect("returned empty list takes the declared element type");
        let invalid_let = "let numbers: list<number> = [1, \"wrong\"]\n";
        let error = validate_function_calls(invalid_let, Path::new("main.zp"), &HashMap::new())
            .expect_err("heterogeneous literal must not pass as list<number>");
        assert!(
            error.contains("expects list<number>, got list<any>"),
            "{error}"
        );
        let invalid_arg = "fn first_or<T>(items: list<T>, fallback: T) -> T:\n    return fallback\nlet picked: number = first_or([1, \"wrong\"], 7)\n";
        validate_function_calls(invalid_arg, Path::new("main.zp"), &HashMap::new())
            .expect_err("heterogeneous argument must not pass as list<number>");
        let invalid_return = "fn bad() -> list<number>:\n    return [1, \"wrong\"]\n";
        validate_function_returns(invalid_return, Path::new("main.zp"))
            .expect_err("heterogeneous return must not pass as list<number>");
    }

    #[test]
    fn empty_map_takes_context_type_but_heterogeneous_does_not() {
        // Mirror of the empty-list rule: `{}` may take the value
        // type its context fixes; `{"a": 1, "b": "x"}` infers
        // `map<text,any>` (every entry counts, not just the
        // first) and must not pass as `map<text,number>`.
        let valid = "let scores: map<text,number> = {}\nlet other: map<text,number> = {\"a\": 1, \"b\": 2}\nscores = {}\n";
        validate_function_calls(valid, Path::new("main.zp"), &HashMap::new())
            .expect("empty and homogeneous maps take the context value type");
        let returns = "fn empty() -> map<text,number>:\n    return {}\n";
        validate_function_returns(returns, Path::new("main.zp"))
            .expect("returned empty map takes the declared value type");
        let invalid_let = "let scores: map<text,number> = {\"a\": 1, \"b\": \"wrong\"}\n";
        let error = validate_function_calls(invalid_let, Path::new("main.zp"), &HashMap::new())
            .expect_err("heterogeneous map must not pass as map<text,number>");
        assert!(
            error.contains("expects map<text,number>, got map<text,any>"),
            "{error}"
        );
        let invalid_return =
            "fn bad() -> map<text,number>:\n    return {\"a\": 1, \"b\": \"wrong\"}\n";
        validate_function_returns(invalid_return, Path::new("main.zp"))
            .expect_err("heterogeneous map return must not pass");
    }

    #[test]
    fn nested_map_index_infers_full_value_type() {
        // Indexing `map<text,map<text,number>>` must yield the
        // whole inner `map<text,number>`, not a comma-truncated
        // fragment.
        let source = "fn need_map(value: map<text,number>) -> number:\n    return value[\"a\"]\nfn pick(table: map<text,map<text,number>>) -> number:\n    return need_map(table[\"row\"])\n";
        validate_function_returns(source, Path::new("main.zp"))
            .expect("nested map index keeps the full value type");
        validate_function_calls(source, Path::new("main.zp"), &HashMap::new())
            .expect("nested map index argument type matches");
    }

    #[test]
    fn parameters_are_in_scope_for_call_checking() {
        // A parameter argument must type from its annotation:
        // generic substitution binds from it, and a plain
        // mismatch is caught statically.
        let valid = "fn id<T>(x: T) -> T:\n    return x\nfn outer(n: number) -> number:\n\n    return id(n)\n";
        validate_function_calls(valid, Path::new("main.zp"), &HashMap::new())
            .expect("generic call binds T from the parameter type");
        let invalid = "fn need_text(s: text) -> text:\n    return s\nfn outer(n: number):\n    say need_text(n)\n";
        let error = validate_function_calls(invalid, Path::new("main.zp"), &HashMap::new())
            .expect_err("parameter mismatch must be caught statically");
        assert!(error.contains("expects text, got number"), "{error}");
    }

    #[test]
    fn generic_methods_and_named_arguments_type_check() {
        // Generic method: `public fn` header must be visible to the
        // static checker and the runtime must keep its type params
        // (previously dropped at class registration, so the call
        // failed at runtime despite static acceptance).
        let method = "class Box:\n    public fn id<T>(self, x: T) -> T:\n        return x\nlet box = new(\"Box\")\nlet n = box.id(7)\nsay n\n";
        validate_function_calls(method, Path::new("main.zp"), &HashMap::new())
            .expect("generic method call type-checks");
        run_checked(method, Path::new(".")).expect("generic method runs");
        let bad_method = "class Box:\n    public fn keep<T>(self, a: T, b: T) -> T:\n        return a\nlet box = new(\"Box\")\nlet n = box.keep(1, \"wrong\")\n";
        validate_function_calls(bad_method, Path::new("main.zp"), &HashMap::new())
            .expect_err("inconsistent generic method substitution is rejected");

        // Named arguments bind by name: reordered generic call
        // infers the same substitution, mismatches are caught on
        // the named parameter, and a defaulted parameter may be
        // skipped.
        let named = "fn pair<T>(a: T, b: text) -> T:\n    return a\nlet n = pair(b = \"x\", a = 1)\nfn greet(name: text = \"World\", punct: text = \"!\") -> text:\n    return name + punct\nlet g = greet(punct = \"?\")\n";
        validate_function_calls(named, Path::new("main.zp"), &HashMap::new())
            .expect("reordered named arguments type-check");
        for (source, needle) in [
            (
                "fn pair<T>(a: T, b: text) -> T:\n    return a\nlet n = pair(b = 2, a = 1)\n",
                "argument 'b' for 'pair' expects text, got number",
            ),
            (
                "fn add(a: number, b: number) -> number:\n    return a + b\nlet n = add(zzz = 1, aaa = 2)\n",
                "unknown named argument: aaa",
            ),
            (
                "fn add(a: number, b: number) -> number:\n    return a + b\nlet n = add(a = 1, a = 2)\n",
                "duplicate named argument: a",
            ),
            (
                "fn add(a: number, b: number = 2) -> number:\n    return a + b\nlet n = add(b = 1, 2)\n",
                "positional argument cannot follow a named argument",
            ),
            (
                "fn add(a: number, b: number = 2) -> number:\n    return a + b\nlet n = add(b = 1)\n",
                "missing required argument: a",
            ),
        ] {
            let error = validate_function_calls(source, Path::new("main.zp"), &HashMap::new())
                .expect_err("invalid named call must be rejected statically");
            assert!(error.contains(needle), "{error}");
        }
    }

    #[test]
    fn unary_and_comparison_returns_infer() {
        let source = "fn neg() -> number:\n    return -1\nfn cmp() -> bool:\n    return 1 < 2\nfn eq() -> bool:\n    return \"a\" == \"b\"\nfn inv(flag: bool) -> bool:\n    return not flag\n";
        validate_function_returns(source, Path::new("main.zp"))
            .expect("unary/comparison expressions infer number/bool");
    }

    #[test]
    fn or_narrowing_requires_every_disjunct_to_guard() {
        // `is_some(m) or flag` can enter the branch with `m`
        // still none, so `m` must not narrow there; the
        // all-guards form still narrows.
        let unsound = "let m: option<number> = option_none()\nlet flag: bool = true\nif is_some(m) or flag:\n    let n: number = m\n";
        validate_function_calls(unsound, Path::new("main.zp"), &HashMap::new())
            .expect_err("non-guard disjunct must not narrow");
        let sound = "let m: option<number> = some(7)\nif is_some(m) or is_some(m):\n    let n: number = m\n";
        validate_function_calls(sound, Path::new("main.zp"), &HashMap::new())
            .expect("all-guard disjunction narrows");
    }

    #[test]
    fn wraps_runtime_string_errors_as_typed_errors() {
        let error =
            run_checked("say missing_name", Path::new(".")).expect_err("unknown names must fail");
        assert_eq!(error.kind(), "NameError");
        assert!(error.message().contains("undefined variable"));
    }
}
