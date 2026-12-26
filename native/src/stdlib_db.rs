//! Guest SQLite builtins: `db_open` / `db_exec` / `db_query` / `db_close`.
//!
//! Design (v1, minimal and fail-closed):
//!
//! * Handles are opaque positive integers owned by one `ExecutionContext`
//!   (see `RuntimeState::guest_dbs`). They are never reused within a
//!   context, do not survive `reset_for_run`, and mean nothing in another
//!   context. There is no process-global connection registry.
//! * The caller (`evaluator::direct_external_builtin_with_context`) gates
//!   every `db_*` name behind `require_capability("database access")`, so
//!   `ZEPA_UNTRUSTED=1` and the no-host (browser/WASM) build deny all four
//!   builtins before any of this code runs. The no-host stub below also
//!   errors if reached directly.
//! * `db_open(":memory:")` opens a private in-memory database. Any other
//!   path must end in `.db`, `.sqlite`, or `.sqlite3`, must resolve inside
//!   the execution workspace (same `confined_path` rule as the filesystem
//!   builtins, symlinks included), and its parent directory must already
//!   exist. URI filenames are disabled (`SQLITE_OPEN_URI` is not set), so
//!   `file:...?mode=...` tricks are plain filenames and fail the extension
//!   or confinement checks. Without an execution context/workspace the
//!   builtins fail closed instead of touching the process working directory.
//! * Exactly one SQL statement per call (rusqlite `prepare` rejects a
//!   second statement), bound only through positional `?` parameters.
//!   Named parameters are rejected. Parameter values may be `none`,
//!   number (i64), bool (stored as 0/1), or text; anything else errors.
//! * `db_query` only runs statements SQLite reports as read-only and
//!   returns a list of row maps. `db_exec` only runs statements that
//!   return no rows (so `... RETURNING` is unsupported in v1 rather than
//!   executed-and-discarded) and returns
//!   `{"changes": n, "last_insert_id": id}`. Transactions are guest SQL:
//!   `db_exec(db, "BEGIN", [])` / `"COMMIT"` / `"ROLLBACK"`; closing a
//!   handle with an open transaction rolls it back.
//! * An authorizer denies the escapes a confined guest must not have even
//!   in trusted mode: `ATTACH`/`DETACH`, virtual-table creation, unknown
//!   actions, `readfile`/`writefile`/`load_extension` functions, and all
//!   `PRAGMA`s except a read-only introspection allowlist. Host pragmas
//!   (foreign keys on, bounded cache/page count, temp store in memory,
//!   mmap off, trusted schema off) are set before the authorizer is
//!   installed. Extension loading is never enabled (the `load_extension`
//!   rusqlite feature is off and SQLite disables the SQL function).
//! * Bounds: open handles, SQL bytes, parameter count/text bytes, result
//!   rows/columns/cell bytes/total text bytes, busy timeout, and a
//!   progress-handler deadline that interrupts runaway statements.
//! * Zepa values have no float or blob type, so a REAL or BLOB result cell
//!   is an error naming the column (cast in SQL, e.g. `CAST(x AS TEXT)`),
//!   never a silent lossy conversion. Duplicate result column names are
//!   an error instead of silently overwriting map entries.

use crate::{ExecutionContext, Value};

#[cfg(feature = "host")]
pub(crate) const MAX_GUEST_DB_HANDLES: usize = 8;
#[cfg(feature = "host")]
pub(crate) const MAX_GUEST_DB_SQL_BYTES: usize = 64 * 1024;
#[cfg(feature = "host")]
pub(crate) const MAX_GUEST_DB_PARAMS: usize = 1024;
#[cfg(feature = "host")]
pub(crate) const MAX_GUEST_DB_PARAM_TEXT_BYTES: usize = 1024 * 1024;
#[cfg(feature = "host")]
pub(crate) const MAX_GUEST_DB_ROWS: usize = 10_000;
#[cfg(feature = "host")]
pub(crate) const MAX_GUEST_DB_COLUMNS: usize = 128;
#[cfg(feature = "host")]
pub(crate) const MAX_GUEST_DB_CELL_TEXT_BYTES: usize = 256 * 1024;
#[cfg(feature = "host")]
pub(crate) const MAX_GUEST_DB_RESULT_TEXT_BYTES: usize = 8 * 1024 * 1024;

/// Per-context guest database handles. The connection map only exists in
/// host builds; the handle counter is kept across `reset_for_run` so a
/// stale handle value from a previous run can never alias a new database.
#[derive(Debug, Default)]
#[cfg_attr(not(feature = "host"), allow(dead_code))]
pub(crate) struct GuestDbStore {
    next_handle: i64,
    #[cfg(feature = "host")]
    connections: std::collections::HashMap<i64, rusqlite::Connection>,
}

#[cfg_attr(not(feature = "host"), allow(dead_code))]
impl GuestDbStore {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Close every open database (rolling back open transactions).
    /// `next_handle` deliberately keeps increasing.
    pub(crate) fn clear(&mut self) {
        #[cfg(feature = "host")]
        self.connections.clear();
    }
}

pub(crate) fn is_db_builtin(name: &str) -> bool {
    matches!(name, "db_open" | "db_exec" | "db_query" | "db_close")
}

/// Dispatch one `db_*` builtin. The caller has already applied the
/// untrusted-mode capability gate; this function additionally requires a
/// real execution context so handles always have an owner.
pub(crate) fn direct_db_builtin(
    name: &str,
    args: &[Value],
    context: Option<&ExecutionContext>,
) -> Result<Value, String> {
    #[cfg(not(feature = "host"))]
    {
        let _ = (args, context);
        Err(format!(
            "{name} is not available in the browser build; database access requires the host runtime"
        ))
    }
    #[cfg(feature = "host")]
    {
        host::direct_db_builtin(name, args, context)
    }
}

#[cfg(feature = "host")]
mod host {
    use super::{
        GuestDbStore, MAX_GUEST_DB_CELL_TEXT_BYTES, MAX_GUEST_DB_COLUMNS, MAX_GUEST_DB_HANDLES,
        MAX_GUEST_DB_PARAMS, MAX_GUEST_DB_PARAM_TEXT_BYTES, MAX_GUEST_DB_RESULT_TEXT_BYTES,
        MAX_GUEST_DB_ROWS, MAX_GUEST_DB_SQL_BYTES,
    };
    use crate::evaluator::confined_path;
    use crate::{ExecutionContext, Value};
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    use rusqlite::types::{Value as SqlValue, ValueRef};
    use rusqlite::{params_from_iter, Connection, OpenFlags};
    use std::collections::{HashMap, HashSet};
    use std::path::Path;
    use std::time::{Duration, Instant};

    const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
    const STATEMENT_DEADLINE: Duration = Duration::from_secs(10);
    /// 65,536 pages is 256 MiB at the default 4 KiB page size.
    const MAX_PAGE_COUNT: i64 = 65_536;
    const READ_ONLY_PRAGMAS: [&str; 6] = [
        "table_info",
        "table_xinfo",
        "foreign_key_list",
        "index_list",
        "index_info",
        "index_xinfo",
    ];
    const DENIED_FUNCTIONS: [&str; 3] = ["readfile", "writefile", "load_extension"];

    fn expect_args(name: &str, args: &[Value], count: usize) -> Result<(), String> {
        if args.len() == count {
            Ok(())
        } else {
            Err(format!(
                "{name} expects {count} arguments, got {}",
                args.len()
            ))
        }
    }

    fn handle_arg(name: &str, value: &Value) -> Result<i64, String> {
        match value {
            Value::Number(handle) if *handle > 0 => Ok(*handle),
            _ => Err(format!(
                "{name} expects a database handle returned by db_open"
            )),
        }
    }

    fn text_arg<'a>(name: &str, value: &'a Value, what: &str) -> Result<&'a str, String> {
        match value {
            Value::Text(text) => Ok(text),
            _ => Err(format!("{name} expects text {what}")),
        }
    }

    fn authorize(context: AuthContext<'_>) -> Authorization {
        match context.action {
            AuthAction::Attach { .. }
            | AuthAction::Detach { .. }
            | AuthAction::CreateVtable { .. }
            | AuthAction::DropVtable { .. }
            | AuthAction::Unknown { .. } => Authorization::Deny,
            AuthAction::Function { function_name }
                if DENIED_FUNCTIONS
                    .iter()
                    .any(|denied| denied.eq_ignore_ascii_case(function_name)) =>
            {
                Authorization::Deny
            }
            AuthAction::Pragma {
                pragma_name,
                pragma_value,
            } => {
                // `PRAGMA table_info(t)` carries the argument as the
                // pragma value; only the introspection allowlist may
                // pass, and only in that argument form. Assignment forms
                // of allowlisted names do not exist in SQLite, and every
                // other pragma (writable_schema, journal_mode, ...) is
                // denied outright.
                if READ_ONLY_PRAGMAS
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(pragma_name))
                {
                    let _ = pragma_value;
                    Authorization::Allow
                } else {
                    Authorization::Deny
                }
            }
            _ => Authorization::Allow,
        }
    }

    fn configure(connection: &mut Connection, name: &str) -> Result<(), String> {
        connection
            .busy_timeout(BUSY_TIMEOUT)
            .map_err(|error| format!("{name} failed: {error}"))?;
        // Host policy, applied before the guest authorizer exists.
        // `max_page_count` bounds file growth; `temp_store = MEMORY`
        // keeps temp b-trees out of the host temp directory.
        connection
            .execute_batch(&format!(
                "PRAGMA foreign_keys = ON;
                 PRAGMA trusted_schema = OFF;
                 PRAGMA temp_store = MEMORY;
                 PRAGMA mmap_size = 0;
                 PRAGMA cache_size = -8192;
                 PRAGMA max_page_count = {MAX_PAGE_COUNT};"
            ))
            .map_err(|error| format!("{name} failed: {error}"))?;
        connection
            .authorizer(Some(authorize))
            .map_err(|error| format!("{name} failed: {error}"))?;
        Ok(())
    }

    fn open_connection(
        name: &str,
        path: &str,
        context: &ExecutionContext,
    ) -> Result<Connection, String> {
        if path == ":memory:" {
            let mut connection =
                Connection::open_in_memory().map_err(|error| format!("{name} failed: {error}"))?;
            configure(&mut connection, name)?;
            return Ok(connection);
        }
        if path.is_empty() || path.contains('\0') {
            return Err(format!("{name} expects a non-empty database path"));
        }
        let extension_ok = Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                ["db", "sqlite", "sqlite3"]
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(extension))
            });
        if !extension_ok {
            return Err(format!(
                "{name} failed: database path must end in .db, .sqlite, or .sqlite3 (or be \":memory:\")"
            ));
        }
        if context.state().workspace_root().is_none() {
            return Err(format!(
                "{name} failed: file databases require an execution workspace"
            ));
        }
        let resolved = confined_path(Path::new(path), name, Some(context))?;
        if resolved.is_dir() {
            return Err(format!("{name} failed: database path is a directory"));
        }
        // No SQLITE_OPEN_URI: the path is a literal filename, never a
        // `file:...?mode=...` URI. The parent must already exist inside
        // the workspace; db_open does not create directories.
        let mut connection = Connection::open_with_flags(
            &resolved,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_FULL_MUTEX,
        )
        .map_err(|error| format!("{name} failed: {error}"))?;
        configure(&mut connection, name)?;
        Ok(connection)
    }

    fn sql_params(name: &str, value: &Value) -> Result<Vec<SqlValue>, String> {
        let Value::List(items) = value else {
            return Err(format!("{name} expects a list of parameters"));
        };
        if items.len() > MAX_GUEST_DB_PARAMS {
            return Err(format!(
                "{name} failed: more than {MAX_GUEST_DB_PARAMS} parameters"
            ));
        }
        let mut text_bytes = 0usize;
        items
            .iter()
            .map(|item| match item {
                Value::None => Ok(SqlValue::Null),
                Value::Number(number) => Ok(SqlValue::Integer(*number)),
                Value::Bool(flag) => Ok(SqlValue::Integer(i64::from(*flag))),
                Value::Text(text) => {
                    text_bytes = text_bytes.saturating_add(text.len());
                    if text_bytes > MAX_GUEST_DB_PARAM_TEXT_BYTES {
                        return Err(format!(
                            "{name} failed: parameter text exceeds the {MAX_GUEST_DB_PARAM_TEXT_BYTES} byte limit"
                        ));
                    }
                    Ok(SqlValue::Text(text.clone()))
                }
                _ => Err(format!(
                    "{name} parameters must be none, number, bool, or text"
                )),
            })
            .collect()
    }

    /// Prepare the single statement, enforcing SQL size, positional-only
    /// parameters, and an exact parameter count before anything executes.
    fn prepare<'conn>(
        name: &str,
        connection: &'conn Connection,
        sql: &str,
        params: &[SqlValue],
    ) -> Result<rusqlite::Statement<'conn>, String> {
        if sql.len() > MAX_GUEST_DB_SQL_BYTES {
            return Err(format!(
                "{name} failed: SQL exceeds the {MAX_GUEST_DB_SQL_BYTES} byte limit"
            ));
        }
        if sql.trim().is_empty() {
            return Err(format!("{name} expects a SQL statement"));
        }
        let statement = connection
            .prepare(sql)
            .map_err(|error| format!("{name} failed: {error}"))?;
        if statement.expanded_sql().is_none() {
            return Err(format!("{name} expects a SQL statement"));
        }
        for index in 1..=statement.parameter_count() {
            if statement.parameter_name(index).is_some() {
                return Err(format!(
                    "{name} failed: named parameters are not supported; use positional ? parameters"
                ));
            }
        }
        if statement.parameter_count() != params.len() {
            return Err(format!(
                "{name} failed: SQL expects {} parameters, got {}",
                statement.parameter_count(),
                params.len()
            ));
        }
        Ok(statement)
    }

    fn with_deadline<T>(
        name: &str,
        connection: &mut Connection,
        deadline: Duration,
        run: impl FnOnce(&Connection) -> Result<T, String>,
    ) -> Result<T, String> {
        let started = Instant::now();
        connection
            .progress_handler(1_000, Some(move || started.elapsed() >= deadline))
            .map_err(|error| format!("{name} failed: {error}"))?;
        let result = run(connection);
        let _ = connection.progress_handler(0, None::<fn() -> bool>);
        result
    }

    fn exec(
        name: &str,
        connection: &mut Connection,
        sql: &str,
        params: Vec<SqlValue>,
        deadline: Duration,
    ) -> Result<Value, String> {
        let changes = with_deadline(name, connection, deadline, |connection| {
            let mut statement = prepare(name, connection, sql, &params)?;
            if statement.column_count() > 0 {
                return Err(format!(
                    "{name} failed: statement returns rows; use db_query for SELECT (RETURNING is not supported)"
                ));
            }
            statement
                .execute(params_from_iter(params.iter()))
                .map_err(|error| format!("{name} failed: {error}"))
        })?;
        Ok(Value::Map(HashMap::from([
            ("changes".into(), Value::Number(changes as i64)),
            (
                "last_insert_id".into(),
                Value::Number(connection.last_insert_rowid()),
            ),
        ])))
    }

    fn query(
        name: &str,
        connection: &mut Connection,
        sql: &str,
        params: Vec<SqlValue>,
        deadline: Duration,
    ) -> Result<Value, String> {
        with_deadline(name, connection, deadline, |connection| {
            let mut statement = prepare(name, connection, sql, &params)?;
            if !statement.readonly() {
                return Err(format!(
                    "{name} failed: statement is not read-only; use db_exec for writes"
                ));
            }
            let columns: Vec<String> = statement.column_names().map(str::to_string).collect();
            if columns.len() > MAX_GUEST_DB_COLUMNS {
                return Err(format!(
                    "{name} failed: more than {MAX_GUEST_DB_COLUMNS} result columns"
                ));
            }
            let mut seen = HashSet::new();
            for column in &columns {
                if !seen.insert(column.clone()) {
                    return Err(format!(
                        "{name} failed: duplicate result column `{column}`; alias it in SQL"
                    ));
                }
            }
            let mut rows = statement
                .query(params_from_iter(params.iter()))
                .map_err(|error| format!("{name} failed: {error}"))?;
            let mut result = Vec::new();
            let mut text_bytes = 0usize;
            while let Some(row) = rows
                .next()
                .map_err(|error| format!("{name} failed: {error}"))?
            {
                if result.len() >= MAX_GUEST_DB_ROWS {
                    return Err(format!(
                        "{name} failed: more than {MAX_GUEST_DB_ROWS} result rows; add LIMIT"
                    ));
                }
                let mut map = HashMap::with_capacity(columns.len());
                for (index, column) in columns.iter().enumerate() {
                    let value = match row
                        .get_ref(index)
                        .map_err(|error| format!("{name} failed: {error}"))?
                    {
                        ValueRef::Null => Value::None,
                        ValueRef::Integer(number) => Value::Number(number),
                        ValueRef::Text(bytes) => {
                            if bytes.len() > MAX_GUEST_DB_CELL_TEXT_BYTES {
                                return Err(format!(
                                    "{name} failed: column `{column}` exceeds the {MAX_GUEST_DB_CELL_TEXT_BYTES} byte text limit"
                                ));
                            }
                            text_bytes = text_bytes.saturating_add(bytes.len());
                            if text_bytes > MAX_GUEST_DB_RESULT_TEXT_BYTES {
                                return Err(format!(
                                    "{name} failed: result text exceeds the {MAX_GUEST_DB_RESULT_TEXT_BYTES} byte limit"
                                ));
                            }
                            Value::Text(String::from_utf8(bytes.to_vec()).map_err(|_| {
                                format!("{name} failed: column `{column}` is not valid UTF-8 text")
                            })?)
                        }
                        ValueRef::Real(_) => {
                            return Err(format!(
                                "{name} failed: column `{column}` is REAL and Zepa has no float type; CAST it in SQL"
                            ));
                        }
                        ValueRef::Blob(_) => {
                            return Err(format!(
                                "{name} failed: column `{column}` is BLOB and Zepa has no blob type; CAST it in SQL"
                            ));
                        }
                    };
                    map.insert(column.clone(), value);
                }
                result.push(Value::Map(map));
            }
            Ok(Value::List(result))
        })
    }

    pub(super) fn direct_db_builtin(
        name: &str,
        args: &[Value],
        context: Option<&ExecutionContext>,
    ) -> Result<Value, String> {
        let context = context.ok_or_else(|| {
            format!("{name} failed: database access requires an execution context")
        })?;
        match name {
            "db_open" => {
                expect_args(name, args, 1)?;
                let path = text_arg(name, &args[0], "path")?;
                let mut store = context.state().guest_dbs().borrow_mut();
                if store.connections.len() >= MAX_GUEST_DB_HANDLES {
                    return Err(format!(
                        "{name} failed: more than {MAX_GUEST_DB_HANDLES} open databases; db_close one first"
                    ));
                }
                let connection = open_connection(name, path, context)?;
                store.next_handle = store
                    .next_handle
                    .checked_add(1)
                    .ok_or_else(|| format!("{name} failed: handle space exhausted"))?;
                let handle = store.next_handle;
                store.connections.insert(handle, connection);
                Ok(Value::Number(handle))
            }
            "db_exec" | "db_query" => {
                expect_args(name, args, 3)?;
                let handle = handle_arg(name, &args[0])?;
                let sql = text_arg(name, &args[1], "SQL")?.to_string();
                let params = sql_params(name, &args[2])?;
                let mut store = context.state().guest_dbs().borrow_mut();
                let connection = store
                    .connections
                    .get_mut(&handle)
                    .ok_or_else(|| format!("{name} failed: unknown or closed database handle"))?;
                if name == "db_exec" {
                    exec(name, connection, &sql, params, STATEMENT_DEADLINE)
                } else {
                    query(name, connection, &sql, params, STATEMENT_DEADLINE)
                }
            }
            "db_close" => {
                expect_args(name, args, 1)?;
                let handle = handle_arg(name, &args[0])?;
                let mut store = context.state().guest_dbs().borrow_mut();
                Ok(Value::Bool(store.connections.remove(&handle).is_some()))
            }
            _ => Err(format!("unknown database builtin: {name}")),
        }
    }

    impl GuestDbStore {
        #[cfg(test)]
        fn open_handles(&self) -> usize {
            self.connections.len()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::super::direct_db_builtin;
        use crate::evaluator::enter_workspace;
        use crate::{ExecutionContext, Value};
        use std::collections::HashMap;
        use std::path::PathBuf;

        fn workspace(label: &str) -> PathBuf {
            let root =
                std::env::temp_dir().join(format!("zepa-guest-db-{label}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).expect("workspace");
            root
        }

        fn context_in(root: &std::path::Path) -> ExecutionContext {
            let mut context = ExecutionContext::new();
            enter_workspace(&mut context, root).expect("enter workspace");
            context
        }

        fn open_memory(context: &ExecutionContext) -> Value {
            direct_db_builtin("db_open", &[Value::Text(":memory:".into())], Some(context))
                .expect("open memory db")
        }

        fn exec(
            context: &ExecutionContext,
            handle: &Value,
            sql: &str,
            params: Vec<Value>,
        ) -> Value {
            direct_db_builtin(
                "db_exec",
                &[handle.clone(), Value::Text(sql.into()), Value::List(params)],
                Some(context),
            )
            .expect("exec")
        }

        fn query(
            context: &ExecutionContext,
            handle: &Value,
            sql: &str,
            params: Vec<Value>,
        ) -> Value {
            direct_db_builtin(
                "db_query",
                &[handle.clone(), Value::Text(sql.into()), Value::List(params)],
                Some(context),
            )
            .expect("query")
        }

        fn err(context: &ExecutionContext, name: &str, args: Vec<Value>) -> String {
            direct_db_builtin(name, &args, Some(context)).expect_err("must fail")
        }

        #[test]
        fn guest_db_crud_with_bound_parameters() {
            let root = workspace("crud");
            let context = context_in(&root);
            let db = open_memory(&context);
            exec(
                &context,
                &db,
                "CREATE TABLE tasks (id INTEGER PRIMARY KEY, title TEXT NOT NULL, done INTEGER NOT NULL)",
                vec![],
            );
            let inserted = exec(
                &context,
                &db,
                "INSERT INTO tasks (title, done) VALUES (?, ?)",
                vec![
                    Value::Text("learn'; DROP TABLE tasks; --".into()),
                    Value::Bool(false),
                ],
            );
            assert_eq!(
                inserted,
                Value::Map(HashMap::from([
                    ("changes".into(), Value::Number(1)),
                    ("last_insert_id".into(), Value::Number(1)),
                ]))
            );
            exec(
                &context,
                &db,
                "INSERT INTO tasks (title, done) VALUES (?, ?)",
                vec![Value::Text("ship".into()), Value::Bool(true)],
            );
            let rows = query(
                &context,
                &db,
                "SELECT id, title, done FROM tasks WHERE done = ? ORDER BY id",
                vec![Value::Bool(false)],
            );
            let Value::List(rows) = rows else {
                panic!("rows")
            };
            assert_eq!(rows.len(), 1);
            let Value::Map(row) = &rows[0] else {
                panic!("row")
            };
            assert_eq!(row.get("id"), Some(&Value::Number(1)));
            // The injection-shaped parameter was stored as data, not run.
            assert_eq!(
                row.get("title"),
                Some(&Value::Text("learn'; DROP TABLE tasks; --".into()))
            );
            assert_eq!(row.get("done"), Some(&Value::Number(0)));
            // NULL round-trips as none.
            let rows = query(&context, &db, "SELECT NULL AS missing", vec![]);
            let Value::List(rows) = rows else {
                panic!("rows")
            };
            let Value::Map(row) = &rows[0] else {
                panic!("row")
            };
            assert_eq!(row.get("missing"), Some(&Value::None));
            let _ = std::fs::remove_dir_all(root);
        }

        #[test]
        fn guest_db_file_persists_inside_workspace_and_close_is_idempotent() {
            let root = workspace("file");
            let context = context_in(&root);
            let db = direct_db_builtin("db_open", &[Value::Text("data.db".into())], Some(&context))
                .expect("open file db");
            exec(&context, &db, "CREATE TABLE t (x INTEGER)", vec![]);
            exec(
                &context,
                &db,
                "INSERT INTO t VALUES (?)",
                vec![Value::Number(7)],
            );
            assert_eq!(
                direct_db_builtin("db_close", std::slice::from_ref(&db), Some(&context))
                    .expect("close"),
                Value::Bool(true)
            );
            assert_eq!(
                direct_db_builtin("db_close", std::slice::from_ref(&db), Some(&context))
                    .expect("second close"),
                Value::Bool(false)
            );
            assert!(err(
                &context,
                "db_query",
                vec![
                    db.clone(),
                    Value::Text("SELECT x FROM t".into()),
                    Value::List(vec![])
                ],
            )
            .contains("unknown or closed"));
            // Reopening the same confined file sees the committed row, and
            // the new handle never reuses the closed handle's value.
            let reopened =
                direct_db_builtin("db_open", &[Value::Text("data.db".into())], Some(&context))
                    .expect("reopen");
            assert_ne!(reopened, db);
            let rows = query(&context, &reopened, "SELECT x FROM t", vec![]);
            let Value::List(rows) = rows else {
                panic!("rows")
            };
            assert_eq!(rows.len(), 1);
            let _ = std::fs::remove_dir_all(root);
        }

        #[test]
        fn guest_db_open_rejects_escapes_and_non_database_paths() {
            let root = workspace("escape");
            let context = context_in(&root);
            for path in [
                "../outside.db",
                "/tmp/zepa-guest-db-outside.db",
                "main.zp",
                "zepa.toml",
                "file:data.db?mode=rwc",
                "missing-dir/data.db",
                "",
            ] {
                let message = err(&context, "db_open", vec![Value::Text(path.into())]);
                assert!(!message.is_empty(), "{path}");
            }
            assert!(!root.parent().unwrap().join("outside.db").exists());
            // No context at all: fail closed, never the process cwd.
            assert!(
                direct_db_builtin("db_open", &[Value::Text(":memory:".into())], None,)
                    .expect_err("no context")
                    .contains("execution context")
            );
            let _ = std::fs::remove_dir_all(root);
        }

        #[cfg(unix)]
        #[test]
        fn guest_db_open_rejects_symlink_escape() {
            let root = workspace("symlink");
            let outside = root
                .parent()
                .unwrap()
                .join(format!("zepa-guest-db-link-{}.db", std::process::id()));
            let _ = std::fs::remove_file(&outside);
            std::fs::write(&outside, b"").expect("outside fixture");
            std::os::unix::fs::symlink(&outside, root.join("link.db")).expect("symlink");
            let context = context_in(&root);
            assert!(
                err(&context, "db_open", vec![Value::Text("link.db".into())],)
                    .contains("escapes the workspace")
            );
            let _ = std::fs::remove_file(outside);
            let _ = std::fs::remove_dir_all(root);
        }

        #[test]
        fn guest_db_authorizer_blocks_attach_pragma_and_file_functions() {
            let root = workspace("authorizer");
            let context = context_in(&root);
            let db = open_memory(&context);
            exec(&context, &db, "CREATE TABLE t (x INTEGER)", vec![]);
            for sql in [
                "ATTACH DATABASE 'other.db' AS other",
                "VACUUM INTO 'escape.db'",
                "PRAGMA writable_schema = ON",
                "PRAGMA journal_mode = WAL",
                "CREATE VIRTUAL TABLE v USING dbstat",
                "SELECT readfile('main.zp')",
                "SELECT writefile('x.txt', 'y')",
                "SELECT load_extension('x')",
            ] {
                let name = if sql.starts_with("SELECT") {
                    "db_query"
                } else {
                    "db_exec"
                };
                err(
                    &context,
                    name,
                    vec![db.clone(), Value::Text(sql.into()), Value::List(vec![])],
                );
            }
            // Read-only schema introspection stays available.
            let rows = query(&context, &db, "PRAGMA table_info(t)", vec![]);
            let Value::List(rows) = rows else {
                panic!("rows")
            };
            assert_eq!(rows.len(), 1);
            let _ = std::fs::remove_dir_all(root);
        }

        #[test]
        fn guest_db_rejects_multi_statement_named_params_and_wrong_modes() {
            let root = workspace("modes");
            let context = context_in(&root);
            let db = open_memory(&context);
            exec(&context, &db, "CREATE TABLE t (x INTEGER)", vec![]);
            for (name, sql, params) in [
                (
                    "db_exec",
                    "INSERT INTO t VALUES (1); INSERT INTO t VALUES (2)",
                    vec![],
                ),
                (
                    "db_exec",
                    "INSERT INTO t VALUES (:x)",
                    vec![Value::Number(1)],
                ),
                ("db_exec", "INSERT INTO t VALUES (?)", vec![]),
                (
                    "db_exec",
                    "INSERT INTO t VALUES (?)",
                    vec![Value::List(vec![])],
                ),
                ("db_query", "INSERT INTO t VALUES (1)", vec![]),
                ("db_exec", "SELECT x FROM t", vec![]),
                ("db_exec", "INSERT INTO t VALUES (1) RETURNING x", vec![]),
                ("db_query", "SELECT 1 AS x, 2 AS x", vec![]),
                ("db_query", "SELECT 1.5 AS x", vec![]),
                ("db_query", "SELECT x'00ff' AS x", vec![]),
                ("db_exec", "", vec![]),
                ("db_exec", "-- only a comment", vec![]),
            ] {
                err(
                    &context,
                    name,
                    vec![db.clone(), Value::Text(sql.into()), Value::List(params)],
                );
            }
            // Nothing above executed: the table is still empty, including
            // the RETURNING insert that must not run-and-discard.
            let rows = query(&context, &db, "SELECT x FROM t", vec![]);
            assert_eq!(rows, Value::List(vec![]));
            let _ = std::fs::remove_dir_all(root);
        }

        #[test]
        fn guest_db_transactions_and_handle_isolation() {
            let root = workspace("tx");
            let first = context_in(&root);
            let second = context_in(&root);
            let db = open_memory(&first);
            exec(&first, &db, "CREATE TABLE t (x INTEGER)", vec![]);
            exec(&first, &db, "BEGIN", vec![]);
            exec(&first, &db, "INSERT INTO t VALUES (1)", vec![]);
            exec(&first, &db, "ROLLBACK", vec![]);
            assert_eq!(
                query(&first, &db, "SELECT x FROM t", vec![]),
                Value::List(vec![])
            );
            // A handle from one context is unknown in another.
            assert!(err(
                &second,
                "db_query",
                vec![
                    db.clone(),
                    Value::Text("SELECT x FROM t".into()),
                    Value::List(vec![]),
                ],
            )
            .contains("unknown or closed"));
            // Reset closes handles (open transaction rolls back) and the
            // next handle value is fresh, never an alias of the old one.
            let mut first = first;
            exec(&first, &db, "BEGIN", vec![]);
            exec(&first, &db, "INSERT INTO t VALUES (2)", vec![]);
            first.reset_for_run();
            assert_eq!(first.state().guest_dbs().borrow().open_handles(), 0);
            let fresh = open_memory(&first);
            assert_ne!(fresh, db);
            let _ = std::fs::remove_dir_all(root);
        }

        #[test]
        fn guest_db_builtins_run_from_zepa_source() {
            let root = workspace("source");
            let source = r#"
let db = db_open(":memory:")
db_exec(db, "CREATE TABLE tasks (id INTEGER PRIMARY KEY, title TEXT, done INTEGER)", [])
let inserted = db_exec(db, "INSERT INTO tasks (title, done) VALUES (?, ?)", ["learn zepa", false])
let rows = db_query(db, "SELECT title, done FROM tasks WHERE id = ?", [inserted["last_insert_id"]])
let title = rows[0]["title"]
let closed = db_close(db)
"#;
            let program = crate::ast::parse_program(source).expect("parse");
            let mut vars = HashMap::new();
            let mut funcs = HashMap::new();
            crate::evaluator::execute_ast_program(&program, &mut vars, &mut funcs, &root)
                .expect("execute");
            assert_eq!(vars.get("title"), Some(&Value::Text("learn zepa".into())));
            assert_eq!(vars.get("closed"), Some(&Value::Bool(true)));
            let _ = std::fs::remove_dir_all(root);
        }

        #[test]
        fn guest_db_bounds_handles_rows_and_runaway_statements() {
            let root = workspace("bounds");
            let context = context_in(&root);
            let mut handles = Vec::new();
            for _ in 0..super::MAX_GUEST_DB_HANDLES {
                handles.push(open_memory(&context));
            }
            assert!(
                err(&context, "db_open", vec![Value::Text(":memory:".into())],)
                    .contains("open databases")
            );
            let db = handles[0].clone();
            // Row cap: generate one row past the limit.
            let message = err(
                &context,
                "db_query",
                vec![
                    db.clone(),
                    Value::Text(format!(
                        "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) \
                         SELECT x FROM c LIMIT {}",
                        super::MAX_GUEST_DB_ROWS + 1
                    )),
                    Value::List(vec![]),
                ],
            );
            assert!(message.contains("result rows"), "{message}");
            // Deadline: an unbounded recursive CTE is interrupted instead
            // of running forever. Exercised through the internal deadline
            // parameter so the test does not wait out the real 10s bound.
            let mut store = context.state().guest_dbs().borrow_mut();
            let Value::Number(handle) = db else {
                panic!("handle")
            };
            let connection = store.connections.get_mut(&handle).expect("connection");
            let message = super::query(
                "db_query",
                connection,
                "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) \
                 SELECT count(*) AS n FROM c",
                vec![],
                std::time::Duration::from_millis(50),
            )
            .expect_err("runaway query must be interrupted");
            assert!(message.contains("interrupted"), "{message}");
            drop(store);
            let _ = std::fs::remove_dir_all(root);
        }
    }
}
