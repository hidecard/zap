use super::project::{
    install_dependencies, manifest_path, migrate_lockfile, project_cache_root, update_dependencies,
    validate_project_locked, write_lockfile, TestOptions,
};
use super::*;
use crate::database::{
    apply_migrations, database_plan, plan_to_json, plan_to_text, validate_project_database,
};
use crate::project::{add_dependency, registry_packages_from_lockfile, run_conformance};

pub const EXIT_PROGRAM_FAILURE: i32 = 1;
pub const EXIT_USAGE_ERROR: i32 = 2;

pub const CLI_HELP: &str = r#"Zepa native runtime

Usage:
  zepa <file.zp>                         Run a Zepa source file
  zepa run <file.zp>                     Run a source file explicitly
  zepa inspect --bytecode <file.json>    Inspect a Zepa bytecode artifact
  zepa fmt [--check] [--json] <file.zp>  Format a source file (--check: no write)
  zepa lint [--json] <file.zp>           Check formatting and style
  zepa doctor [--json] [dir]             Check runtime and project environment
  zepa check [--json] [dir|file.zp]      Validate a Zepa project or source file
                                         (--json: JSON diagnostics, schema v1)
  zepa test [dir]                        Run *_test.zp files
  zepa lock [dir]                        Generate zepa.lock
  zepa lock-migrate [dir]                Upgrade a legacy registry lockfile to v2
  zepa add <name> <ver> [dir]            Add a manifest dependency and invalidate zepa.lock
  zepa install [dir]    Validate and install dependencies from zepa.lock
  zepa install --locked [dir]             Require and validate the existing zepa.lock
  zepa update [dir]     Regenerate zepa.lock from zepa.toml
  zepa registry check <index.json>      Validate a local registry index
  zepa registry fetch <index-url>       Validate a trusted remote index
  zepa registry cache <index> <source> <name> <ver> [cache]
                                      Cache a checksum-verified package
  zepa registry gc [--dry-run] [dir]     Remove unreferenced registry cache files
  zepa registry serve <root> [bind]     Serve an authenticated local registry
  zepa registry publish <url> <archive> <name> <ver> <sha256>
                                      Publish a verified package archive
  zepa registry trust list              List trusted registry origins
  zepa registry trust add <url>         Add a trusted registry origin
  zepa registry trust remove <url>      Remove a trusted registry origin
  zepa registry credential list         List configured credential origins
  zepa registry credential set <url> --token-env <name>
                                      Store a token read from an environment variable
  zepa registry credential remove <url> Remove a configured credential
  zepa build [dir]                       Validate and prepare a project
  zepa build --locked [dir]              Require and validate the existing zepa.lock
  zepa new <dir>                         Create a complete user-managed Zepa project
  zepa new <name> --template <t>         Scaffold a bundled template (hello|cli|api|library)
  zepa new --list [--json]               List bundled templates for `zepa new`
  zepa dev [dir]                         Run the Zepa-native Web server entrypoint
  zepa web check [dir]                   Validate a Zepa Web project
  zepa web routes [dir] [--json]         Inspect the validated route table
  zepa explain route <path> [dir] [--json] Explain Web route matching without serving
  zepa db check [dir]                    Validate Web migration layout and SQL plan
  zepa db plan [dir] [--json]            Show the read-only SQLite migration plan
  zepa db inspect [dir] [--json]         Inspect SQLite adapter and migration status
  zepa db migrate [dir] [--dry-run]      Apply SQLite migrations transactionally
  zepa db migrate [dir] [--check]       Verify migrations are up to date without applying
  zepa init <dir>                        Create a generic Zepa project
  zepa lsp                               Run the LSP server over stdio
  zepa async-check                       Validate the async runtime
  zepa driver status                     Show the Zepa compiler-driver ownership boundary
  zepa driver check <file.zp>             Run driver-owned source checking
  zepa driver build <file.zp>             Run driver-owned source build
  zepa driver run <file.zp>               Run driver-owned source execution
  zepa driver test <file.zp>              Run driver-owned source test pipeline
  zepa bootstrap status                  Show bootstrap stage and schema versions
  zepa bootstrap vm-demo                 Run the reference-only VM smoke program
  zepa bootstrap tokens <file.zp>        Emit the canonical B0 token artifact
  zepa bootstrap ast <file.zp>            Emit the canonical B0 AST artifact
  zepa bootstrap typed-ir <file.zp>       Emit reference-only typed IR
  zepa bootstrap diagnostics <file.zp>   Emit canonical lexer diagnostics
  zepa conformance [dir]                 Run P0-01 native/legacy parity conformance suite
  zepa --version                         Show the version
  zepa --help                            Show this help"#;

fn parse_test_args(args: &[String]) -> Result<(PathBuf, TestOptions), String> {
    let mut options = TestOptions::default();
    let mut dir = PathBuf::from("tests");
    let mut index = 2;
    while index < args.len() {
        match args[index].as_str() {
            "--filter" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| "--filter requires a test name or path".to_string())?;
                options.filter = Some(value.clone());
            }
            "--fail-fast" => options.fail_fast = true,
            "--json" => options.json = true,
            value if value.starts_with('-') => {
                return Err(format!("unknown test option: {value}"));
            }
            value => {
                if dir != Path::new("tests") {
                    return Err("test command accepts only one directory".to_string());
                }
                dir = PathBuf::from(value);
            }
        }
        index += 1;
    }
    Ok((dir, options))
}

fn run_test_command(args: &[String]) {
    let (dir, options) = match parse_test_args(args) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("Zepa test usage error: {error}");
            process::exit(EXIT_USAGE_ERROR);
        }
    };
    if let Err(error) = run_zepa_tests(&dir, &options) {
        if !options.json {
            eprintln!("Zepa test error: {error}");
        }
        process::exit(EXIT_PROGRAM_FAILURE);
    }
}

fn scaffold_package_name(dir: &Path) -> String {
    let raw = dir
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("zepa-app");
    let name: String = raw
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '-'
            }
        })
        .collect();
    if name.is_empty() {
        "zepa-app".to_string()
    } else {
        name
    }
}

fn write_scaffold_file(dir: &Path, relative: &str, content: &str) -> Result<(), String> {
    let path = dir.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    fs::write(&path, content).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn manifest_has_section(dir: &Path, section: &str) -> Result<bool, String> {
    let text = read_limited_text(&manifest_path(dir), "manifest read")?;
    Ok(text
        .lines()
        .any(|line| line.trim() == format!("[{section}]")))
}

fn web_manifest_path(dir: &Path, key: &str) -> Result<PathBuf, String> {
    let text = read_limited_text(&manifest_path(dir), "manifest read")?;
    if !manifest_has_section(dir, "web")? {
        return Err(format!("{} is not a Zepa Web project", dir.display()));
    }
    let value = manifest_value(&text, key)
        .ok_or_else(|| format!("zepa.toml: Web field `{key}` is missing"))?;
    let path = Path::new(&value);
    if path.is_absolute()
        || path
            .components()
            .any(|component| component == std::path::Component::ParentDir)
    {
        return Err(format!(
            "zepa.toml: Web field `{key}` must be a safe relative path"
        ));
    }
    Ok(dir.join(path))
}

fn validate_web_command(dir: &Path) -> Result<String, String> {
    if !manifest_has_section(dir, "web")? {
        return Err(format!("{} is not a Zepa Web project", dir.display()));
    }
    let (info, _routes) = load_web_routes(dir)?;
    Ok(info)
}

fn parse_web_routes_args(args: &[String]) -> Result<(PathBuf, bool), String> {
    let mut dir = PathBuf::from(".");
    let mut json_output = false;
    for argument in args.iter().skip(3) {
        match argument.as_str() {
            "--json" => json_output = true,
            value if value.starts_with('-') => {
                return Err(format!("unknown Web routes option: {value}"));
            }
            _value if dir != Path::new(".") => {
                return Err("Web routes accepts only one directory".into());
            }
            value => dir = PathBuf::from(value),
        }
    }
    Ok((dir, json_output))
}

fn parse_web_explain_args(args: &[String]) -> Result<(PathBuf, String, bool), String> {
    if args.len() < 4 {
        return Err("Web route explanation expects a path".into());
    }
    let raw_path = &args[3];
    let path = raw_path.split('?').next().unwrap_or(raw_path);
    if path.is_empty()
        || path.len() > 2048
        || !path.starts_with('/')
        || path.contains("..")
        || (path != "/"
            && path
                .split('/')
                .enumerate()
                .any(|(index, part)| index != 0 && part.is_empty()))
    {
        return Err("Web route explanation path must be a safe absolute path".into());
    }
    let mut dir = PathBuf::from(".");
    let mut json_output = false;
    for argument in args.iter().skip(4) {
        match argument.as_str() {
            "--json" => json_output = true,
            value if value.starts_with('-') => {
                return Err(format!("unknown Web route explanation option: {value}"));
            }
            _value if dir != Path::new(".") => {
                return Err("Web route explanation accepts only one directory".into());
            }
            value => dir = PathBuf::from(value),
        }
    }
    Ok((dir, path.to_string(), json_output))
}

fn load_web_routes(dir: &Path) -> Result<(String, Vec<Value>), String> {
    if !manifest_has_section(dir, "web")? {
        return Err(format!("{} is not a Zepa Web project", dir.display()));
    }
    let info = validate_project(dir).map(|info| format!("valid Zepa Web project: {info}"))?;
    let routes_path = web_manifest_path(dir, "routes")?;
    let source = read_limited_text(&routes_path, "Web routes source read")?;
    let program = crate::ast::parse_program(&source)
        .map_err(|error| format!("{}: syntax error: {error}", routes_path.display()))?;
    let mut vars = HashMap::new();
    let mut funcs = HashMap::new();
    let mut context = ExecutionContext::new();
    execute_ast_program_with_context(
        &program,
        &mut vars,
        &mut funcs,
        &mut context,
        routes_path.parent().unwrap_or(dir),
    )
    .map_err(|error| {
        format!(
            "{}: route module execution failed: {error}",
            routes_path.display()
        )
    })?;
    let route_factory = funcs.get("routes").ok_or_else(|| {
        format!(
            "{}: exported routes() function is missing",
            routes_path.display()
        )
    })?;
    let value = call_function_with_context(route_factory, Vec::new(), &funcs, &mut context)
        .map_err(|error| format!("{}: routes() failed: {error}", routes_path.display()))?;
    let Value::List(routes) = value else {
        return Err(format!(
            "{}: routes() must return a list",
            routes_path.display()
        ));
    };
    evaluator::web_validate_route_table(&routes)
        .map_err(|error| format!("{}: {error}", routes_path.display()))?;
    Ok((info, routes))
}

fn print_web_routes(dir: &Path, json_output: bool) {
    let (info, routes) = match load_web_routes(dir) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("Zepa Web routes error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
    };
    if json_output {
        let route_json = routes
            .iter()
            .map(value_to_json)
            .collect::<Result<Vec<_>, _>>()
            .unwrap_or_else(|error| {
                eprintln!("Zepa Web routes error: cannot encode route table: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            });
        println!(
            "{}",
            serde_json::json!({"project": info, "routes": route_json})
        );
        return;
    }
    println!("{info}");
    println!("routes: {}", routes.len());
    for (index, route) in routes.iter().enumerate() {
        let Value::Map(fields) = route else {
            continue;
        };
        let method = fields
            .get("method")
            .map(Value::show)
            .unwrap_or_else(|| "<missing>".into());
        let path = fields
            .get("path")
            .map(Value::show)
            .unwrap_or_else(|| "<missing>".into());
        let handler = fields
            .get("handler")
            .map(Value::show)
            .unwrap_or_else(|| "<missing>".into());
        let scope = match fields.get("scope") {
            Some(Value::Text(value)) if !value.is_empty() => format!(" scope={value}"),
            _ => String::new(),
        };
        println!("{:>2}. {method} {path} -> {handler}{scope}", index + 1);
    }
}

fn print_web_route_explanation(dir: &Path, path: &str, json_output: bool) {
    let (info, routes) = match load_web_routes(dir) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("Zepa Web route explanation error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
    };
    let mut matches = Vec::new();
    for (index, route) in routes.iter().enumerate() {
        let Value::Map(fields) = route else {
            continue;
        };
        let Some(Value::Text(route_path)) = fields.get("path") else {
            continue;
        };
        let Some(params) = evaluator::web_path_matches(route_path, path) else {
            continue;
        };
        let method = fields
            .get("method")
            .and_then(|value| match value {
                Value::Text(value) => Some(value.clone()),
                _ => None,
            })
            .unwrap_or_else(|| "<missing>".into());
        let handler = fields
            .get("handler")
            .map(Value::show)
            .unwrap_or_else(|| "<missing>".into());
        let params = value_to_json(&Value::Map(params)).unwrap_or_else(|error| {
            eprintln!("Zepa Web route explanation error: cannot encode parameters: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        });
        matches.push(serde_json::json!({
            "index": index + 1,
            "method": method,
            "path": route_path,
            "handler": handler,
            "params": params,
        }));
    }
    if json_output {
        println!(
            "{}",
            serde_json::json!({"project": info, "path": path, "matches": matches})
        );
        return;
    }
    println!("{info}");
    println!("route explanation: {path}");
    println!("path matches: {}", matches.len());
    for candidate in matches {
        let index = candidate["index"].as_u64().unwrap_or_default();
        let method = candidate["method"].as_str().unwrap_or("<missing>");
        let route_path = candidate["path"].as_str().unwrap_or("<missing>");
        let handler = candidate["handler"].as_str().unwrap_or("<missing>");
        println!(
            "{:>2}. {method} {route_path} -> {handler} params={}",
            index, candidate["params"]
        );
    }
}

fn validate_migration_layout(dir: &Path) -> Result<String, String> {
    validate_project_database(dir)
}

fn print_database_plan(dir: &Path, json_output: bool) {
    match database_plan(dir, true) {
        Ok(plan) if json_output => println!("{}", plan_to_json(&plan)),
        Ok(plan) => print!("{}", plan_to_text(&plan)),
        Err(error) => {
            eprintln!("Zepa DB plan error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
    }
}

fn print_database_inspect(dir: &Path, json_output: bool) {
    match database_plan(dir, true) {
        Ok(plan) if json_output => {
            let mut output = plan_to_json(&plan);
            if let Some(object) = output.as_object_mut() {
                object.insert("mode".into(), serde_json::Value::String("inspect".into()));
                object.insert("read_only".into(), serde_json::Value::Bool(true));
                object.insert(
                    "ledger".into(),
                    serde_json::Value::String("__zepa_migrations".into()),
                );
            }
            println!("{output}");
        }
        Ok(plan) => println!(
            "SQLite database inspection: driver={}, url={}, database={}, applied={}, pending={}, ledger=__zepa_migrations",
            plan.config.driver,
            plan.config.url,
            plan.database_path,
            plan.applied_count,
            plan.pending.len()
        ),
        Err(error) => {
            eprintln!("Zepa DB inspect error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
    }
}

fn run_database_migrate(dir: &Path, json_output: bool, dry_run: bool, check_only: bool) {
    if dry_run || check_only {
        match database_plan(dir, true) {
            Ok(plan) => {
                let up_to_date = plan.pending.is_empty();
                if json_output {
                    let mut output = plan_to_json(&plan);
                    if check_only {
                        if let Some(object) = output.as_object_mut() {
                            object.insert("ok".into(), serde_json::Value::Bool(up_to_date));
                            object.insert(
                                "check".into(),
                                serde_json::Value::String("migrations_up_to_date".into()),
                            );
                        }
                    }
                    println!("{output}");
                } else if dry_run {
                    print!("{}", plan_to_text(&plan));
                } else if up_to_date {
                    println!(
                        "SQLite migration check passed: {} applied migration(s) at {}",
                        plan.applied_count, plan.database_path
                    );
                } else {
                    print!("{}", plan_to_text(&plan));
                }
                if check_only && !up_to_date {
                    eprintln!("Zepa DB migrate check failed: pending migrations exist");
                    process::exit(EXIT_PROGRAM_FAILURE);
                }
            }
            Err(error) => {
                eprintln!("Zepa DB migrate check error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    match apply_migrations(dir) {
        Ok(plan) if json_output => println!("{}", plan_to_json(&plan)),
        Ok(plan) => println!(
            "SQLite migrations applied: {} applied migration(s) at {}",
            plan.applied_count, plan.database_path
        ),
        Err(error) => {
            eprintln!("Zepa DB migrate error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
    }
}

fn parse_database_command(args: &[String]) -> Result<(PathBuf, bool, bool, bool), String> {
    let mut dir = PathBuf::from(".");
    let mut json_output = false;
    let mut dry_run = false;
    let mut check_only = false;
    for argument in args.iter().skip(3) {
        match argument.as_str() {
            "--json" => json_output = true,
            "--dry-run" => dry_run = true,
            "--check" => check_only = true,
            value if value.starts_with('-') => {
                return Err(format!("unknown database option: {value}"))
            }
            _value if dir != Path::new(".") => {
                return Err("database command accepts only one directory".into())
            }
            value => dir = PathBuf::from(value),
        }
    }
    if dry_run && check_only {
        return Err("--dry-run and --check cannot be combined".into());
    }
    Ok((dir, json_output, dry_run, check_only))
}

fn create_web_project(dir: &Path) -> Result<(), String> {
    if dir.exists() {
        return Err(format!(
            "cannot initialize existing path: {}",
            dir.display()
        ));
    }
    fs::create_dir_all(dir).map_err(|error| format!("cannot create {}: {error}", dir.display()))?;
    for directory in [
        "models",
        "functions",
        "routes",
        "middleware",
        "ui",
        "public",
        "migrations",
        "admin",
        "tests",
    ] {
        fs::create_dir_all(dir.join(directory))
            .map_err(|error| format!("cannot create {}: {error}", dir.join(directory).display()))?;
    }
    let name = scaffold_package_name(dir);
    let manifest = format!(
        "# Zepa-first Web project\n[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[web]\nroutes = \"routes/routes.zp\"\nmodels = \"models\"\nmiddleware = \"middleware/middleware.zp\"\nmigrations = \"migrations\"\nassets = \"public\"\nadmin = \"admin/admin.zp\"\nserver = \"server.zp\"\nserialization = \"json-by-default\"\n\n[frontend]\nframework = \"plain\"\noutput = \"public\"\nspa_fallback = \"index.html\"\n\n[database]\ndriver = \"sqlite\"\nurl = \"data/zepa.sqlite3\"\n"
    );
    write_scaffold_file(dir, "zepa.toml", &manifest)?;
    write_scaffold_file(
        dir,
        "zepa.lock",
        &format!(
            r#"# This file is generated by Zepa. Do not edit manually.
lockfile_version = 1

[package]
name = "{name}"
version = "0.1.0"

[dependencies]
"#
        ),
    )?;
    write_scaffold_file(
        dir,
        "web.zp",
        "# Zepa-native Web primitives for this project.\nexport fn web_app(name):\n    return {\"name\": name, \"serialization\": \"json\", \"error_mode\": \"centralized\"}\n\nexport fn web_route(method, path, handler, scope):\n    return {\"method\": method, \"path\": path, \"handler\": handler, \"scope\": scope}\n",
    )?;
    write_scaffold_file(
        dir,
        "ui/ui.zp",
        "# UI contract: browser-facing entrypoint and asset boundary.\nexport fn ui_manifest():\n    return {\"kind\": \"web-ui\", \"framework\": \"plain\", \"entry\": \"public/index.html\", \"assets\": \"public/assets\", \"runtime\": \"browser\", \"node_required_at_runtime\": false}\n",
    )?;
    write_scaffold_file(
        dir,
        "public/index.html",
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Zepa Web</title>
  <link rel="stylesheet" href="/assets/app.css">
</head>
<body>
  <main>
    <h1>Zepa Web</h1>
    <p>A browser-native frontend running on a Zepa JSON API.</p>
    <ul id="tasks" aria-live="polite"></ul>
  </main>
  <script type="module" src="/assets/app.js"></script>
</body>
</html>
"#,
    )?;
    write_scaffold_file(
        dir,
        "public/assets/app.css",
        r#"body { font-family: system-ui, sans-serif; margin: 3rem auto; max-width: 42rem; padding: 0 1rem; }
li { margin: .5rem 0; }
"#,
    )?;
    write_scaffold_file(
        dir,
        "public/assets/app.js",
        r##"const list = document.querySelector("#tasks");
const response = await fetch("/api/tasks", { headers: { Accept: "application/json" } });
if (!response.ok) throw new Error(`API returned ${response.status}`);
const payload = await response.json();
for (const task of payload.tasks) {
  const item = document.createElement("li");
  item.textContent = `${task.done ? "✓" : "○"} ${task.title}`;
  list.append(item);
}
"##,
    )?;
    write_scaffold_file(
        dir,
        "routes/routes.zp",
        "export fn routes():\n    return [{\"method\": \"GET\", \"path\": \"/\", \"handler\": \"home\", \"scope\": \"\"}, {\"method\": \"GET\", \"path\": \"/health\", \"handler\": \"health\", \"scope\": \"\"}, {\"method\": \"GET\", \"path\": \"/assets/*path\", \"handler\": \"frontend_asset\", \"scope\": \"\"}, {\"method\": \"GET\", \"path\": \"/api/tasks\", \"handler\": \"frontend_tasks_api\", \"scope\": \"tasks:read\"}, {\"method\": \"GET\", \"path\": \"/users/:id\", \"handler\": \"get_user\", \"scope\": \"users:read\"}, {\"method\": \"POST\", \"path\": \"/users\", \"handler\": \"create_user\", \"scope\": \"users:write\"}, {\"method\": \"GET\", \"path\": \"/*path\", \"handler\": \"frontend_spa\", \"scope\": \"\"}]\n",
    )?;
    write_scaffold_file(
        dir,
        "models/user.zp",
        "export fn user_model():\n    return {\"name\": \"User\", \"table\": \"users\", \"fields\": {\"id\": \"number primary_key\", \"name\": \"text required\", \"email\": \"email unique\"}}\n",
    )?;
    write_scaffold_file(
        dir,
        "functions/user_functions.zp",
        "export fn home(request):\n    return web_static(\"index.html\", \"public\")\n\nexport fn health(request):\n    return {\"status\": 200, \"body\": json({\"status\": \"ok\", \"request_id\": request[\"request_id\"]})}\n\nexport fn frontend_asset(request):\n    return web_static(\"assets/\" + request[\"params\"][\"path\"], \"public\")\n\nexport fn frontend_spa(request):\n    return web_static_spa(request[\"params\"][\"path\"], \"public\", \"index.html\")\n\nexport fn frontend_tasks_api(request):\n    return {\"status\": 200, \"body\": json({\"tasks\": [{\"id\": 1, \"title\": \"Try the Zepa API\", \"done\": false}], \"summary\": {\"total\": 1, \"completed\": 0, \"remaining\": 1}, \"request_id\": request[\"request_id\"]})}\n\nexport fn get_user(request):\n    return {\"status\": 200, \"body\": json({\"id\": request[\"params\"][\"id\"], \"request_id\": request[\"request_id\"]})}\n\nexport fn create_user(request):\n    let schema = {\"name\": {\"type\": \"text\", \"max_len\": 120}, \"email\": {\"type\": \"text\", \"max_len\": 254}}\n    let validated = web_validate_request(request[\"body\"], schema)\n    if is_err(validated):\n        return validated\n    let payload = unwrap(validated)\n    return ok({\"status\": 201, \"body\": json({\"created\": true, \"body\": payload, \"request_id\": request[\"request_id\"]})})\n",
    )?;
    write_scaffold_file(
        dir,
        "middleware/middleware.zp",
        "export fn middleware_stack():\n    return [{\"name\": \"request_id\", \"stage\": \"before\", \"order\": 10}, {\"name\": \"security_headers\", \"stage\": \"after\", \"order\": 90}, {\"name\": \"auth\", \"stage\": \"before_handler\", \"order\": 40}]\n",
    )?;
    write_scaffold_file(
        dir,
        "admin/admin.zp",
        "export fn admin_registry():\n    return [{\"model\": \"User\", \"list\": [\"id\", \"name\", \"email\"], \"permissions\": [\"admin:read\", \"admin:write\"]}]\n",
    )?;
    write_scaffold_file(
        dir,
        "migrations/0001_initial.zp",
        "export fn migration():\n    return {\"id\": \"0001_initial\", \"depends_on\": [], \"operations\": [{\"kind\": \"create_table\", \"table\": \"users\", \"columns\": {\"id\": \"integer primary key\", \"name\": \"text not null\", \"email\": \"text not null unique\"}}]}\n",
    )?;
    write_scaffold_file(
        dir,
        "main.zp",
        &format!(
            "# Zepa-first Web project entrypoint.\nimport \"web\"\nimport \"routes/routes\"\nimport \"models/user\"\nimport \"functions/user_functions\"\nimport \"middleware/middleware\"\nimport \"admin/admin\"\nimport \"ui/ui\"\nlet app = web_app(\"{name}\")\nlet route_table = routes()\nlet model = user_model()\nlet middleware_table = middleware_stack()\nlet admin_table = admin_registry()\nlet ui = ui_manifest()\nsay json({{\"framework\": \"zepa-web\", \"app\": app, \"routes\": route_table, \"model\": model, \"middleware\": middleware_table, \"admin\": admin_table, \"ui\": ui}})\n"
        ),
    )?;
    write_scaffold_file(
        dir,
        "server.zp",
        "# Zepa-native Web development server.\nimport \"web\"\nimport \"routes/routes\"\nimport \"functions/user_functions\"\nlet port = from_json(env_get(\"ZEPA_WEB_PORT\", \"3000\"))\nlet result = web_serve(routes(), port, 0)\nsay json(result)\n",
    )?;
    write_scaffold_file(
        dir,
        "tests/web_test.zp",
        "import \"routes/routes\"\nimport \"functions/user_functions\"\nimport \"ui/ui\"\n\nlet valid_create = create_user({\"body\": \"{\\\"name\\\":\\\"Ada\\\",\\\"email\\\":\\\"ada@example.com\\\"}\", \"request_id\": \"test-create\"})\nlet invalid_create = create_user({\"body\": \"{\\\"name\\\":7,\\\"email\\\":\\\"bad\\\"}\", \"request_id\": \"test-invalid\"})\nassert(is_ok(valid_create), \"typed Web request should return ResultOk\")\nassert(is_err(invalid_create), \"invalid Web request should return ResultErr\")\n\nlet route_table = routes()\nlet ui = ui_manifest()\nassert(len(route_table) == 7, \"web scaffold must contain seven starter routes\")\nassert(route_table[0][\"path\"] == \"/\", \"root route must be present\")\nassert(route_table[2][\"path\"] == \"/assets/*path\", \"asset route must be present\")\nassert(route_table[3][\"path\"] == \"/api/tasks\", \"JSON API route must be present\")\nassert(route_table[5][\"scope\"] == \"users:write\", \"write scope must be explicit\")\nassert(route_table[6][\"handler\"] == \"frontend_spa\", \"SPA fallback route must be present\")\nassert(ui[\"node_required_at_runtime\"] == false, \"UI must not require Node at runtime\")\nsay \"Zepa Web scaffold test passed\"\n",
    )?;
    Ok(())
}

fn run_dev_command(dir: &Path) {
    if let Err(error) = validate_web_command(dir) {
        eprintln!("Zepa dev error: {error}");
        process::exit(EXIT_PROGRAM_FAILURE);
    }
    let server = match web_manifest_path(dir, "server") {
        Ok(path) => path,
        Err(error) => {
            eprintln!("Zepa dev error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
    };
    let source = read_limited_text(&server, "Web server source read").unwrap_or_else(|error| {
        eprintln!("Zepa dev error: {error}");
        process::exit(EXIT_PROGRAM_FAILURE);
    });
    if let Err(error) = run_checked(&source, dir) {
        eprintln!("Zepa dev error: {error}");
        process::exit(EXIT_PROGRAM_FAILURE);
    }
}

fn run_driver_command(command: &str, source_path: &Path) {
    let source = read_limited_text(source_path, "driver source read").unwrap_or_else(|error| {
        eprintln!("ZEPA-DRIVER-003: {error}");
        process::exit(EXIT_PROGRAM_FAILURE);
    });
    let source_json = serde_json::to_string(&source).unwrap_or_else(|error| {
        eprintln!("ZEPA-DRIVER-003: cannot encode source: {error}");
        process::exit(EXIT_PROGRAM_FAILURE);
    });
    let name_json = serde_json::to_string(&source_path.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|error| {
            eprintln!("ZEPA-DRIVER-003: cannot encode source name: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        });
    let command_json = serde_json::to_string(command).unwrap_or_else(|error| {
        eprintln!("ZEPA-DRIVER-003: cannot encode command: {error}");
        process::exit(EXIT_PROGRAM_FAILURE);
    });
    let runner = format!(
        "import \"bootstrap/b4/compiler_driver.zp\"\nlet result = driver_command({command_json}, {source_json}, {name_json})\nsay json(result)\nif result[\"status\"] != \"ok\":\n    raise \"driver command failed\"\n"
    );
    let runner_path =
        std::env::temp_dir().join(format!("zepa-driver-{}-{}.zp", std::process::id(), command));
    if let Err(error) = fs::write(&runner_path, &runner) {
        eprintln!("ZEPA-DRIVER-003: cannot create driver runner: {error}");
        process::exit(EXIT_PROGRAM_FAILURE);
    }
    let result = super::run(&runner, Path::new("."));
    let _ = fs::remove_file(&runner_path);
    if let Err(error) = result {
        eprintln!("ZEPA-DRIVER-004: {error}");
        process::exit(EXIT_PROGRAM_FAILURE);
    }
}

/// Dispatches Zepa command-line arguments and owns CLI exit behavior.
fn inspect_bytecode_file(path: &Path) -> Result<(), String> {
    let source = read_limited_text(path, "bytecode artifact read")?;
    let artifact: serde_json::Value =
        serde_json::from_str(&source).map_err(|error| format!("invalid bytecode JSON: {error}"))?;
    let object = artifact
        .as_object()
        .ok_or_else(|| "bytecode artifact must be a JSON object".to_string())?;
    // Dual-read: artifacts emitted before the rename carry "zap.bytecode".
    if !matches!(
        object.get("kind").and_then(serde_json::Value::as_str),
        Some("zepa.bytecode") | Some("zap.bytecode")
    ) {
        return Err("bytecode artifact kind must be zepa.bytecode".into());
    }
    let schema = object
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| "bytecode artifact schema_version is missing or invalid".to_string())?;
    if schema != crate::bytecode::BYTECODE_SCHEMA_VERSION as u64 {
        return Err(format!(
            "unsupported bytecode schema {schema}; expected {}",
            crate::bytecode::BYTECODE_SCHEMA_VERSION
        ));
    }
    let instructions = object
        .get("instructions")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "bytecode artifact instructions must be an array".to_string())?;
    println!("kind=zepa.bytecode");
    println!("schema_version={schema}");
    println!("instruction_count={}", instructions.len());
    for (index, instruction) in instructions.iter().enumerate() {
        let rendered = serde_json::to_string(instruction)
            .map_err(|error| format!("cannot render instruction {index}: {error}"))?;
        println!("{index:04} {rendered}");
    }
    Ok(())
}

// ---- AI-agent tooling: doctor / fmt / lint machine-readable envelopes ----
// Schemas zepa.doctor / zepa.fmt / zepa.lint, schema_version 1. Within v1
// fields and codes are only added, never renamed or removed. Exit codes:
// 0 ok, 1 findings/failure, 2 usage error. Human output stays the legacy
// text for fmt (silent on write) and lint (`path: line N: message`).

fn tool_usage_error(schema: &str, json_output: bool, message: &str) -> ! {
    if json_output {
        println!(
            "{{\"ok\":false,\"schema\":\"{schema}\",\"schema_version\":1,\"diagnostics\":[{{\"code\":\"ZEPA-USAGE-001\",\"kind\":\"UsageError\",\"severity\":\"error\",\"file\":\"\",\"line\":0,\"column\":0,\"message\":\"{}\"}}]}}",
            json_escape(message)
        );
    } else {
        eprintln!("Zepa usage error: {message}");
    }
    process::exit(EXIT_USAGE_ERROR);
}

fn tool_io_error(schema: &str, json_output: bool, path: &Path, message: &str) -> ! {
    if json_output {
        println!(
            "{{\"ok\":false,\"schema\":\"{schema}\",\"schema_version\":1,\"path\":\"{}\",\"diagnostics\":[{{\"code\":\"ZEPA-IO-001\",\"kind\":\"IOError\",\"severity\":\"error\",\"file\":\"{}\",\"line\":0,\"column\":0,\"message\":\"{}\"}}]}}",
            json_escape(&path.display().to_string()),
            json_escape(&path.display().to_string()),
            json_escape(message)
        );
    } else {
        eprintln!("{message}");
    }
    process::exit(EXIT_PROGRAM_FAILURE);
}

/// Parse `[--json] [--check] <path>` style args after the subcommand.
/// Returns (json, check, path) or a usage message.
fn parse_tool_args(args: &[String], allow_check: bool) -> Result<(bool, bool, PathBuf), String> {
    let mut json_output = false;
    let mut check_only = false;
    let mut path: Option<PathBuf> = None;
    for arg in &args[2..] {
        match arg.as_str() {
            "--json" => json_output = true,
            "--check" if allow_check => check_only = true,
            flag if flag.starts_with('-') => {
                return Err(format!("unknown option: {flag}"));
            }
            value => {
                if path.is_some() {
                    return Err(format!("unexpected extra argument: {value}"));
                }
                path = Some(PathBuf::from(value));
            }
        }
    }
    match path {
        Some(path) => Ok((json_output, check_only, path)),
        None => Err("missing file argument".to_string()),
    }
}

fn run_lint_command(args: &[String]) {
    let (json_output, _, path) = match parse_tool_args(args, false) {
        Ok(value) => value,
        Err(message) => tool_usage_error(
            "zepa.lint",
            args.iter().any(|arg| arg == "--json"),
            &message,
        ),
    };
    let source = read_limited_text(&path, "source read").unwrap_or_else(|e| {
        tool_io_error(
            "zepa.lint",
            json_output,
            &path,
            &format!("cannot read {}: {e}", path.display()),
        )
    });
    let issues = lint_source(&source);
    if json_output {
        // Codes mirror the LSP style diagnostics (ZEPA-STYLE-001..003).
        let lines: Vec<&str> = source.lines().collect();
        let diagnostics: Vec<String> = issues
            .iter()
            .map(|issue| {
                let (line, message) = issue
                    .strip_prefix("line ")
                    .and_then(|rest| rest.split_once(": "))
                    .and_then(|(number, message)| {
                        number.parse::<usize>().ok().map(|n| (n, message))
                    })
                    .unwrap_or((0, issue.as_str()));
                let text = lines.get(line.saturating_sub(1)).copied().unwrap_or("");
                let (code, column) = if message.contains("tabs are not allowed") {
                    (
                        "ZEPA-STYLE-001",
                        text.chars().position(|c| c == '\t').map_or(1, |i| i + 1),
                    )
                } else if message.contains("trailing whitespace") {
                    ("ZEPA-STYLE-002", text.trim_end().chars().count() + 1)
                } else {
                    ("ZEPA-STYLE-003", 121)
                };
                format!(
                    "{{\"code\":\"{code}\",\"kind\":\"StyleWarning\",\"severity\":\"warning\",\"file\":\"{}\",\"line\":{line},\"column\":{column},\"message\":\"{}\"}}",
                    json_escape(&path.display().to_string()),
                    json_escape(message)
                )
            })
            .collect();
        println!(
            "{{\"ok\":{},\"schema\":\"zepa.lint\",\"schema_version\":1,\"path\":\"{}\",\"diagnostics\":[{}]}}",
            issues.is_empty(),
            json_escape(&path.display().to_string()),
            diagnostics.join(",")
        );
    } else if issues.is_empty() {
        println!("lint ok: {}", path.display());
    } else {
        for issue in &issues {
            println!("{}: {}", path.display(), issue);
        }
    }
    if !issues.is_empty() {
        process::exit(EXIT_PROGRAM_FAILURE);
    }
}

fn run_fmt_command(args: &[String]) {
    let (json_output, check_only, path) = match parse_tool_args(args, true) {
        Ok(value) => value,
        Err(message) => {
            tool_usage_error("zepa.fmt", args.iter().any(|arg| arg == "--json"), &message)
        }
    };
    let source = read_limited_text(&path, "source read").unwrap_or_else(|e| {
        tool_io_error(
            "zepa.fmt",
            json_output,
            &path,
            &format!("cannot read {}: {e}", path.display()),
        )
    });
    let formatted = format_source(&source);
    let changed = formatted != source;
    if changed && !check_only {
        write_limited_text(&path, &formatted, "format write").unwrap_or_else(|e| {
            tool_io_error(
                "zepa.fmt",
                json_output,
                &path,
                &format!("cannot write {}: {e}", path.display()),
            )
        });
    }
    if json_output {
        println!(
            "{{\"ok\":{},\"schema\":\"zepa.fmt\",\"schema_version\":1,\"path\":\"{}\",\"check\":{},\"changed\":{},\"diagnostics\":[]}}",
            !(check_only && changed),
            json_escape(&path.display().to_string()),
            check_only,
            changed
        );
    } else if check_only {
        if changed {
            println!("would reformat: {}", path.display());
        } else {
            println!("fmt ok: {}", path.display());
        }
    }
    if check_only && changed {
        process::exit(EXIT_PROGRAM_FAILURE);
    }
}

fn run_doctor_command(args: &[String]) {
    let mut json_output = false;
    let mut dir: Option<PathBuf> = None;
    for arg in &args[2..] {
        match arg.as_str() {
            "--json" => json_output = true,
            flag if flag.starts_with('-') => tool_usage_error(
                "zepa.doctor",
                json_output || args.iter().any(|a| a == "--json"),
                &format!("unknown option: {flag}"),
            ),
            value => {
                if dir.is_some() {
                    tool_usage_error(
                        "zepa.doctor",
                        json_output,
                        &format!("unexpected extra argument: {value}"),
                    );
                }
                dir = Some(PathBuf::from(value));
            }
        }
    }
    let explicit_dir = dir.is_some();
    let dir = dir.unwrap_or_else(|| PathBuf::from("."));
    // (name, status ok|warn|fail, detail)
    let mut checks: Vec<(&str, &str, String)> = vec![
        (
            "runtime",
            "ok",
            format!("zepa {} (native)", env!("CARGO_PKG_VERSION")),
        ),
        (
            "platform",
            "ok",
            format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        ),
    ];
    if !dir.is_dir() {
        checks.push((
            "project-dir",
            "fail",
            format!("{} is not a directory", dir.display()),
        ));
    } else {
        checks.push(("project-dir", "ok", dir.display().to_string()));
        let manifest = manifest_path(&dir);
        if manifest.is_file() {
            checks.push((
                "manifest",
                "ok",
                manifest
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "zepa.toml".to_string()),
            ));
            let main_file = fs::read_to_string(&manifest).ok().and_then(|text| {
                text.lines().find_map(|line| {
                    let line = line.trim();
                    line.strip_prefix("main")
                        .and_then(|rest| rest.trim_start().strip_prefix('='))
                        .map(|value| value.trim().trim_matches('"').to_string())
                })
            });
            match main_file {
                Some(main_file) if dir.join(&main_file).is_file() => {
                    checks.push(("main", "ok", main_file));
                }
                Some(main_file) => {
                    checks.push(("main", "fail", format!("{main_file} not found")));
                }
                None => checks.push(("main", "warn", "no main in zepa.toml".to_string())),
            }
        } else if explicit_dir {
            checks.push(("manifest", "fail", "zepa.toml not found".to_string()));
        } else {
            checks.push((
                "manifest",
                "warn",
                "no zepa.toml in current directory".to_string(),
            ));
        }
    }
    let ok = checks.iter().all(|(_, status, _)| *status != "fail");
    if json_output {
        let rendered: Vec<String> = checks
            .iter()
            .map(|(name, status, detail)| {
                format!(
                    "{{\"name\":\"{name}\",\"status\":\"{status}\",\"detail\":\"{}\"}}",
                    json_escape(detail)
                )
            })
            .collect();
        println!(
            "{{\"ok\":{ok},\"schema\":\"zepa.doctor\",\"schema_version\":1,\"version\":\"{}\",\"checks\":[{}]}}",
            env!("CARGO_PKG_VERSION"),
            rendered.join(",")
        );
    } else {
        for (name, status, detail) in &checks {
            println!("{name}: {status} ({detail})");
        }
        println!(
            "{}",
            if ok {
                "doctor ok"
            } else {
                "doctor found problems"
            }
        );
    }
    if !ok {
        process::exit(EXIT_PROGRAM_FAILURE);
    }
}

pub fn run_cli(args: &[String]) {
    if args.len() == 2 && (args[1] == "--version" || args[1] == "-V") {
        println!("zepa {} (native)", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.len() == 2 && (args[1] == "--help" || args[1] == "-h") {
        println!("{CLI_HELP}");
        return;
    }
    if args.len() >= 2 && args[1] == "new" && crate::new_project::is_template_mode(&args[2..]) {
        process::exit(crate::new_project::run_new_command(&args[2..]));
    }
    if args.len() == 3 && args[1] == "new" {
        let dir = Path::new(&args[2]);
        if let Err(error) = create_web_project(dir) {
            eprintln!("Zepa new error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
        println!("Created Zepa Web project: {}", dir.display());
        return;
    }
    if args.len() == 3 && args[1] == "web" && args[2] == "check" {
        match validate_web_command(Path::new(".")) {
            Ok(info) => println!("{info}"),
            Err(error) => {
                eprintln!("Zepa Web check error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 4 && args[1] == "web" && args[2] == "check" {
        match validate_web_command(Path::new(&args[3])) {
            Ok(info) => println!("{info}"),
            Err(error) => {
                eprintln!("Zepa Web check error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() >= 3 && args[1] == "explain" && args[2] == "route" {
        let (dir, path, json_output) = match parse_web_explain_args(args) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("Zepa Web route explanation usage error: {error}");
                process::exit(EXIT_USAGE_ERROR);
            }
        };
        print_web_route_explanation(&dir, &path, json_output);
        return;
    }
    if args.len() >= 3 && args[1] == "web" && args[2] == "routes" {
        let (dir, json_output) = match parse_web_routes_args(args) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("Zepa Web routes usage error: {error}");
                process::exit(EXIT_USAGE_ERROR);
            }
        };
        print_web_routes(&dir, json_output);
        return;
    }
    if args.len() >= 3
        && args[1] == "db"
        && matches!(args[2].as_str(), "inspect" | "plan" | "migrate")
    {
        let (dir, json_output, dry_run, check_only) = match parse_database_command(args) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("Zepa DB usage error: {error}");
                process::exit(EXIT_USAGE_ERROR);
            }
        };
        if args[2] == "inspect" {
            if dry_run || check_only {
                eprintln!("Zepa DB usage error: `db inspect` accepts only `--json`");
                process::exit(EXIT_USAGE_ERROR);
            }
            print_database_inspect(&dir, json_output);
        } else if args[2] == "plan" {
            if dry_run || check_only {
                eprintln!("Zepa DB usage error: `db plan` accepts only `--json`");
                process::exit(EXIT_USAGE_ERROR);
            }
            print_database_plan(&dir, json_output);
        } else {
            run_database_migrate(&dir, json_output, dry_run, check_only);
        }
        return;
    }
    if args.len() == 3 && args[1] == "db" && args[2] == "check" {
        match validate_migration_layout(Path::new(".")) {
            Ok(info) => println!("{info}"),
            Err(error) => {
                eprintln!("Zepa DB check error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 4 && args[1] == "db" && args[2] == "check" {
        match validate_migration_layout(Path::new(&args[3])) {
            Ok(info) => println!("{info}"),
            Err(error) => {
                eprintln!("Zepa DB check error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 3 && args[1] == "init" {
        let dir = Path::new(&args[2]);
        if dir.exists() {
            eprintln!("cannot initialize existing path: {}", dir.display());
            process::exit(EXIT_PROGRAM_FAILURE);
        }
        fs::create_dir_all(dir).unwrap_or_else(|e| {
            eprintln!("cannot create {}: {e}", dir.display());
            process::exit(EXIT_PROGRAM_FAILURE);
        });
        fs::write(
            dir.join("zepa.toml"),
            "[package]\nname = \"hello-zepa\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
        )
        .unwrap_or_else(|e| {
            eprintln!("cannot write manifest: {e}");
            process::exit(EXIT_PROGRAM_FAILURE);
        });
        fs::write(
            dir.join("main.zp"),
            "fn main():\n    say \"Hello from Zepa\"\n\nmain()\n",
        )
        .unwrap_or_else(|e| {
            eprintln!("cannot write entry file: {e}");
            process::exit(EXIT_PROGRAM_FAILURE);
        });
        fs::create_dir_all(dir.join("tests")).unwrap_or_else(|e| {
            eprintln!("cannot create test directory: {e}");
            process::exit(EXIT_PROGRAM_FAILURE);
        });
        fs::write(dir.join("tests").join("smoke_test.zp"),"let total = 2 + 3\nassert(total == 5, \"basic arithmetic failed\")\nsay \"smoke test passed\"\n").unwrap_or_else(|e|{eprintln!("cannot write starter test: {e}");process::exit(EXIT_PROGRAM_FAILURE);});
        println!("Created Zepa project: {}", dir.display());
        return;
    }
    if args.len() >= 2 && args[1] == "check" {
        // --json may appear before or after the path; at most one path.
        let mut json_output = false;
        let mut path: Option<&String> = None;
        let mut usage_error: Option<String> = None;
        for arg in &args[2..] {
            match arg.as_str() {
                "--json" => json_output = true,
                flag if flag.starts_with('-') => {
                    usage_error = Some(format!("unknown check option: {flag}"));
                }
                _ if path.is_some() => {
                    usage_error = Some("check accepts at most one directory or file".into());
                }
                _ => path = Some(arg),
            }
        }
        let dir = path.map_or(Path::new("."), |value| Path::new(value));
        if let Some(error) = usage_error {
            if json_output {
                let escaped = json_escape(&error);
                println!(
                    "{{\"ok\":false,\"schema\":\"zepa.check\",\"schema_version\":1,\"diagnostics\":[{{\"code\":\"ZEPA-USAGE-001\",\"kind\":\"UsageError\",\"severity\":\"error\",\"file\":\"\",\"line\":0,\"column\":0,\"message\":\"{escaped}\",\"notes\":[],\"help\":\"Usage: zepa check [--json] [dir|file.zp]\",\"error\":\"UsageError: {escaped}\"}}],\"code\":\"ZEPA-USAGE-001\",\"kind\":\"UsageError\",\"severity\":\"error\",\"file\":\"\",\"line\":0,\"column\":0,\"message\":\"{escaped}\",\"notes\":[],\"help\":\"Usage: zepa check [--json] [dir|file.zp]\",\"error\":\"UsageError: {escaped}\"}}"
                );
            } else {
                eprintln!("Zepa check usage error: {error}");
            }
            process::exit(EXIT_USAGE_ERROR);
        }
        if json_output {
            print_project_json(dir);
            return;
        }
        // A file path validates that source file, matching the
        // documented `check [--json] [dir|file.zp]` and the --json
        // form; only a directory is treated as a project.
        let checked = if dir.is_file() {
            validate_source_file(dir).map(|info| format!("source: {info}"))
        } else {
            validate_project(dir).map(|info| format!("project: {info}"))
        };
        match checked {
            Ok(info) => println!("valid Zepa {info}"),
            Err(e) => {
                eprintln!("Zepa check error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() >= 2 && args[1] == "test" {
        run_test_command(args);
        return;
    }
    if args.len() == 2 && args[1] == "lock" {
        match write_lockfile(Path::new(".")) {
            Ok(info) => println!("{info}"),
            Err(e) => {
                eprintln!("Zepa lock error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 3 && args[1] == "lock" {
        match write_lockfile(Path::new(&args[2])) {
            Ok(info) => println!("{info}"),
            Err(e) => {
                eprintln!("Zepa lock error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 2 && args[1] == "lock-migrate" {
        match migrate_lockfile(Path::new(".")) {
            Ok(info) => println!("{info}"),
            Err(e) => {
                eprintln!("Zepa lock migration error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 3 && args[1] == "lock-migrate" {
        match migrate_lockfile(Path::new(&args[2])) {
            Ok(info) => println!("{info}"),
            Err(e) => {
                eprintln!("Zepa lock migration error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if (args.len() == 4 || args.len() == 5) && args[1] == "add" {
        let dir = if args.len() == 5 {
            Path::new(&args[4])
        } else {
            Path::new(".")
        };
        match add_dependency(dir, &args[2], &args[3]) {
            Ok(info) => println!("{info}"),
            Err(e) => {
                eprintln!("Zepa add error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 2 && args[1] == "install" {
        match install_dependencies(Path::new(".")) {
            Ok(info) => println!("{info}"),
            Err(e) => {
                eprintln!("Zepa install error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 3 && args[1] == "install" && args[2] == "--locked" {
        match install_dependencies(Path::new(".")) {
            Ok(info) => println!("{info}"),
            Err(e) => {
                eprintln!("Zepa install error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 4 && args[1] == "install" && args[2] == "--locked" {
        match install_dependencies(Path::new(&args[3])) {
            Ok(info) => println!("{info}"),
            Err(e) => {
                eprintln!("Zepa install error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 3 && args[1] == "install" {
        match install_dependencies(Path::new(&args[2])) {
            Ok(info) => println!("{info}"),
            Err(e) => {
                eprintln!("Zepa install error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 2 && args[1] == "update" {
        match update_dependencies(Path::new(".")) {
            Ok(info) => println!("{info}"),
            Err(e) => {
                eprintln!("Zepa update error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 3 && args[1] == "update" {
        match update_dependencies(Path::new(&args[2])) {
            Ok(info) => println!("{info}"),
            Err(e) => {
                eprintln!("Zepa update error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() >= 4 && args.len() <= 5 && args[1] == "registry" && args[2] == "trust" {
        let action = args[3].as_str();
        let mut policy = match crate::registry::load_trusted_registry_policy() {
            Ok(policy) => policy,
            Err(error) => {
                eprintln!("Zepa registry trust error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        };
        match action {
            "list" if args.len() == 4 => {
                for origin in policy.origins() {
                    println!("{}", origin.as_url());
                }
            }
            "add" | "remove" if args.len() == 5 => {
                let changed = if action == "add" {
                    policy.add(&args[4])
                } else {
                    policy.remove(&args[4])
                };
                let changed = match changed {
                    Ok(changed) => changed,
                    Err(error) => {
                        eprintln!("Zepa registry trust error: {error}");
                        process::exit(EXIT_USAGE_ERROR);
                    }
                };
                if let Err(error) = crate::registry::save_trusted_registry_policy(&policy) {
                    eprintln!("Zepa registry trust error: {error}");
                    process::exit(EXIT_PROGRAM_FAILURE);
                }
                let verb = if action == "add" {
                    "trusted"
                } else {
                    "removed"
                };
                let suffix = if changed { "" } else { " (unchanged)" };
                println!("{verb} registry origin: {}{suffix}", args[4]);
            }
            _ => {
                eprintln!("Zepa registry trust usage: list | add <url> | remove <url>");
                process::exit(EXIT_USAGE_ERROR);
            }
        }
        return;
    }
    if args[1..].starts_with(&["registry".to_string(), "credential".to_string()]) {
        let action = args.get(3).map(String::as_str).unwrap_or_default();
        let mut credentials = match crate::registry::load_registry_credentials() {
            Ok(credentials) => credentials,
            Err(error) => {
                eprintln!("Zepa registry credential error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        };
        match action {
            "list" if args.len() == 4 => {
                for origin in credentials.origins() {
                    println!("{}", origin.as_url());
                }
            }
            "set" if args.len() == 7 && args[5] == "--token-env" => {
                let token = match crate::env_compat::env_var(&args[6]) {
                    Ok(token) => token,
                    Err(_) => {
                        eprintln!("Zepa registry credential error: environment variable is missing or invalid");
                        process::exit(EXIT_USAGE_ERROR);
                    }
                };
                if let Err(error) = credentials.insert(&args[4], &token) {
                    eprintln!("Zepa registry credential error: {error}");
                    process::exit(EXIT_USAGE_ERROR);
                }
                if let Err(error) = crate::registry::save_registry_credentials(&credentials) {
                    eprintln!("Zepa registry credential error: {error}");
                    process::exit(EXIT_PROGRAM_FAILURE);
                }
                println!("configured registry credential: {}", args[4]);
            }
            "remove" if args.len() == 5 => {
                let changed = match credentials.remove(&args[4]) {
                    Ok(changed) => changed,
                    Err(error) => {
                        eprintln!("Zepa registry credential error: {error}");
                        process::exit(EXIT_USAGE_ERROR);
                    }
                };
                if let Err(error) = crate::registry::save_registry_credentials(&credentials) {
                    eprintln!("Zepa registry credential error: {error}");
                    process::exit(EXIT_PROGRAM_FAILURE);
                }
                let suffix = if changed { "" } else { " (unchanged)" };
                println!("removed registry credential: {}{suffix}", args[4]);
            }
            _ => {
                eprintln!("Zepa registry credential usage: list | set <url> --token-env <name> | remove <url>");
                process::exit(EXIT_USAGE_ERROR);
            }
        }
        return;
    }
    if args.len() == 4 && args[1] == "registry" && args[2] == "check" {
        match crate::registry::read_index(Path::new(&args[3])) {
            Ok(packages) => println!("valid registry index: {} packages", packages.len()),
            Err(error) => {
                eprintln!("Zepa registry error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 4 && args[1] == "registry" && args[2] == "fetch" {
        let policy = match crate::registry::load_effective_trusted_registry_policy() {
            Ok(policy) => policy,
            Err(error) => {
                eprintln!("Zepa registry error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        };
        if let Err(error) = policy.require_trusted(&args[3]) {
            eprintln!("Zepa registry error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
        match crate::registry::read_index_source(&args[3]) {
            Ok(packages) => println!("valid remote registry index: {} packages", packages.len()),
            Err(error) => {
                eprintln!("Zepa registry error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() >= 3 && args.len() <= 5 && args[1] == "registry" && args[2] == "gc" {
        let mut dry_run = false;
        let mut dir = PathBuf::from(".");
        for argument in &args[3..] {
            if argument == "--dry-run" {
                if dry_run {
                    eprintln!("Zepa registry error: duplicate --dry-run");
                    process::exit(EXIT_USAGE_ERROR);
                }
                dry_run = true;
            } else if dir != Path::new(".") {
                eprintln!("Zepa registry error: gc accepts one project directory");
                process::exit(EXIT_USAGE_ERROR);
            } else {
                dir = PathBuf::from(argument);
            }
        }
        let cache = project_cache_root(&dir);
        let referenced = match registry_packages_from_lockfile(&dir) {
            Ok(packages) => packages,
            Err(error) => {
                eprintln!("Zepa registry error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        };
        match crate::registry::gc_cache(&cache, &referenced, dry_run) {
            Ok(report) => {
                let action = if report.dry_run {
                    "would remove"
                } else {
                    "removed"
                };
                println!(
                    "registry cache gc: {} candidate(s)",
                    report.candidates.len()
                );
                for path in report.candidates {
                    let portable_path = path.to_string_lossy().replace('\\', "/");
                    println!("{action}: {portable_path}");
                }
            }
            Err(error) => {
                eprintln!("Zepa registry error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if (args.len() == 7 || args.len() == 8) && args[1] == "registry" && args[2] == "cache" {
        let index = match crate::registry::read_index(Path::new(&args[3])) {
            Ok(index) => index,
            Err(error) => {
                eprintln!("Zepa registry error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        };
        let package = match crate::registry::find_package(&index, &args[5], &args[6]) {
            Ok(package) => package,
            Err(error) => {
                eprintln!("Zepa registry error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        };
        let cache = args
            .get(7)
            .map(PathBuf::from)
            .unwrap_or_else(|| project_cache_root(Path::new(".")));
        let policy = match crate::registry::load_effective_trusted_registry_policy() {
            Ok(policy) => policy,
            Err(error) => {
                eprintln!("Zepa registry error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        };
        if let Err(error) = policy.require_trusted(&args[4]) {
            eprintln!("Zepa registry error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
        match crate::registry::cache_package_source(&args[4], &cache, &package) {
            Ok(path) => println!("cached package: {}", path.display()),
            Err(error) => {
                eprintln!("Zepa registry error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if (args.len() == 4 || args.len() == 5) && args[1] == "registry" && args[2] == "serve" {
        let root = PathBuf::from(&args[3]);
        let bind = args.get(4).map(String::as_str).unwrap_or("127.0.0.1:8080");
        let token = match crate::env_compat::env_var("ZEPA_REGISTRY_TOKEN") {
            Ok(value) if !value.trim().is_empty() => value,
            _ => {
                eprintln!("Zepa registry service error: ZEPA_REGISTRY_TOKEN is required");
                process::exit(EXIT_USAGE_ERROR);
            }
        };
        let signing_secret = match crate::env_compat::env_var("ZEPA_REGISTRY_SIGNING_SECRET") {
            Ok(value) if !value.is_empty() => value.into_bytes(),
            _ => {
                eprintln!("Zepa registry service error: ZEPA_REGISTRY_SIGNING_SECRET is required");
                process::exit(EXIT_USAGE_ERROR);
            }
        };
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        println!("serving registry at http://{bind}");
        if let Err(error) = crate::registry::serve_registry(bind, root, token, signing_secret, stop)
        {
            eprintln!("Zepa registry service error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
        return;
    }
    if args.len() == 8 && args[1] == "registry" && args[2] == "publish" {
        let package = crate::registry::RegistryPackage {
            name: args[5].clone(),
            version: args[6].clone(),
            source: args[4].clone(),
            checksum: args[7].to_ascii_lowercase(),
            yanked: false,
            dependencies: std::collections::BTreeMap::new(),
        };
        let policy = match crate::registry::load_effective_trusted_registry_policy() {
            Ok(policy) => policy,
            Err(error) => {
                eprintln!("Zepa registry publish error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        };
        if let Err(error) = policy.require_trusted(&args[3]) {
            eprintln!("Zepa registry publish error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
        let token = crate::env_compat::env_var("ZEPA_REGISTRY_TOKEN").ok();
        match crate::registry::publish_package(
            &args[3],
            Path::new(&args[4]),
            &package,
            token.as_deref(),
        ) {
            Ok(()) => println!("published package: {} {}", package.name, package.version),
            Err(error) => {
                eprintln!("Zepa registry publish error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 3 && args[1] == "bootstrap" && args[2] == "vm-demo" {
        let program = crate::bytecode::Program::new(vec![
            crate::bytecode::Instruction::Const(Value::Number(2)),
            crate::bytecode::Instruction::Const(Value::Number(3)),
            crate::bytecode::Instruction::Multiply,
            crate::bytecode::Instruction::Halt,
        ]);
        match crate::bytecode::run(&program).and_then(|value| {
            crate::value_to_json(&value).map(|value| {
                serde_json::json!({
                    "kind": "zepa.bytecode_result",
                    "schema_version": crate::bytecode::BYTECODE_SCHEMA_VERSION,
                    "value": value,
                })
                .to_string()
            })
        }) {
            Ok(result) => println!("{result}"),
            Err(error) => {
                eprintln!("Zepa bootstrap VM error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 3 && args[1] == "bootstrap" && args[2] == "status" {
        println!("{}", crate::bootstrap::status_json());
        return;
    }
    if args.len() == 4 && args[1] == "bootstrap" {
        let path = Path::new(&args[3]);
        match args[2].as_str() {
            "tokens" => match crate::bootstrap::tokens_json(path) {
                Ok(artifact) => println!("{artifact}"),
                Err(error) => {
                    eprintln!("Zepa bootstrap token error: {error}");
                    process::exit(EXIT_PROGRAM_FAILURE);
                }
            },
            "ast" => match crate::bootstrap::ast_json(path) {
                Ok(artifact) => println!("{artifact}"),
                Err(error) => {
                    eprintln!("Zepa bootstrap AST error: {error}");
                    process::exit(EXIT_PROGRAM_FAILURE);
                }
            },
            "typed-ir" => match crate::bootstrap::typed_ir_json(path) {
                Ok(artifact) => println!("{artifact}"),
                Err(error) => {
                    eprintln!("Zepa bootstrap typed IR error: {error}");
                    process::exit(EXIT_PROGRAM_FAILURE);
                }
            },
            "diagnostics" => println!("{}", crate::bootstrap::diagnostics_json(path)),
            _ => {
                eprintln!("Zepa bootstrap usage error: expected status, tokens, ast, typed-ir, or diagnostics");
                process::exit(EXIT_USAGE_ERROR);
            }
        }
        return;
    }
    if args.len() == 2 && args[1] == "lsp" {
        match crate::lsp::run_stdio() {
            Ok(0) => {}
            Ok(code) => process::exit(code),
            Err(error) => {
                eprintln!("Zepa LSP error: {error}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 2 && args[1] == "async-check" {
        let mut runtime = crate::async_runtime::AsyncRuntime::new();
        runtime.spawn(async {});
        runtime.run_until_idle();
        println!("async runtime foundation ready");
        return;
    }
    if args.len() == 3 && args[1] == "driver" && args[2] == "status" {
        println!("{}", crate::bootstrap::driver_status_json());
        return;
    }
    if args.len() == 4
        && args[1] == "driver"
        && matches!(args[2].as_str(), "check" | "build" | "run" | "test")
    {
        run_driver_command(&args[2], Path::new(&args[3]));
        return;
    }
    if args.len() >= 2 && args[1] == "driver" {
        let requested = if args.len() > 2 {
            args[2..].join(" ")
        } else {
            "<missing-command>".to_string()
        };
        eprintln!("ZEPA-DRIVER-002: command `{requested}` is blocked; only `zepa driver status` is available until a verified Zepa seed and complete Zepa ownership are installed");
        process::exit(EXIT_USAGE_ERROR);
    }
    if args.len() >= 2 && args[1] == "conformance" {
        let dir = if args.len() == 3 {
            Path::new(&args[2])
        } else {
            Path::new(".")
        };
        if let Err(error) = run_conformance(dir) {
            eprintln!("Zepa conformance error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
        return;
    }
    if args.len() == 4 && args[1] == "inspect" && args[2] == "--bytecode" {
        if let Err(error) = inspect_bytecode_file(Path::new(&args[3])) {
            eprintln!("Zepa inspect error: {error}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
        return;
    }
    if args.len() == 2 && args[1] == "build" {
        match validate_project(Path::new(".")) {
            Ok(info) => println!("built Zepa project: {info}"),
            Err(e) => {
                eprintln!("Zepa build error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 3 && args[1] == "build" && args[2] == "--locked" {
        match validate_project_locked(Path::new(".")) {
            Ok(info) => println!("built Zepa project: {info}"),
            Err(e) => {
                eprintln!("Zepa build error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 4 && args[1] == "build" && args[2] == "--locked" {
        let dir = Path::new(&args[3]);
        match validate_project_locked(dir) {
            Ok(info) => println!("built Zepa project: {info}"),
            Err(e) => {
                eprintln!("Zepa build error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 3 && args[1] == "build" {
        let dir = Path::new(&args[2]);
        match validate_project(dir) {
            Ok(info) => println!("built Zepa project: {info}"),
            Err(e) => {
                eprintln!("Zepa build error: {e}");
                process::exit(EXIT_PROGRAM_FAILURE);
            }
        }
        return;
    }
    if args.len() == 2 && args[1] == "dev" {
        run_dev_command(Path::new("."));
        return;
    }
    if args.len() == 3 && args[1] == "dev" {
        run_dev_command(Path::new(&args[2]));
        return;
    }
    if args.len() == 3 && args[1] == "run" {
        let source = read_limited_text(Path::new(&args[2]), "source read").unwrap_or_else(|e| {
            eprintln!("{e}");
            process::exit(EXIT_PROGRAM_FAILURE);
        });
        let base = Path::new(&args[2])
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        if let Err(e) = run_checked(&source, base) {
            eprintln!("Zepa error: {e}");
            process::exit(EXIT_PROGRAM_FAILURE);
        }
        return;
    }
    if args.len() >= 2 && args[1] == "lint" {
        run_lint_command(args);
        return;
    }
    if args.len() >= 2 && args[1] == "fmt" {
        run_fmt_command(args);
        return;
    }
    if args.len() >= 2 && args[1] == "doctor" {
        run_doctor_command(args);
        return;
    }
    if args.len() != 2 {
        eprintln!("{CLI_HELP}");
        process::exit(EXIT_USAGE_ERROR);
    }
    let source_path = Path::new(&args[1]);
    if !source_path.exists() && source_path.extension().is_none() {
        eprintln!("{CLI_HELP}");
        process::exit(EXIT_USAGE_ERROR);
    }
    let source = read_limited_text(source_path, "source read").unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(EXIT_PROGRAM_FAILURE);
    });
    let base = Path::new(&args[1])
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if let Err(e) = run_checked(&source, base) {
        eprintln!("Zepa error: {e}");
        process::exit(EXIT_PROGRAM_FAILURE);
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_tool_args, parse_web_explain_args, CLI_HELP};

    #[test]
    fn web_route_explanation_arguments_are_bounded() {
        let args = vec![
            "zepa".into(),
            "explain".into(),
            "route".into(),
            "/users/42?view=full".into(),
            "./shop".into(),
            "--json".into(),
        ];
        let (dir, path, json_output) = parse_web_explain_args(&args).unwrap();
        assert_eq!(dir, std::path::PathBuf::from("./shop"));
        assert_eq!(path, "/users/42");
        assert!(json_output);

        for path in ["users/42", "/users/../admin", "/users//42"] {
            let args = vec!["zepa".into(), "explain".into(), "route".into(), path.into()];
            assert!(
                parse_web_explain_args(&args).is_err(),
                "unsafe path accepted: {path}"
            );
        }
    }

    #[test]
    fn tool_args_accept_flags_in_any_order() {
        let args: Vec<String> = ["zepa", "fmt", "--check", "main.zp", "--json"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (json, check, path) = parse_tool_args(&args, true).unwrap();
        assert!(json && check);
        assert_eq!(path, std::path::PathBuf::from("main.zp"));
        // --check is fmt-only; unknown flags and extra paths are usage errors.
        let lint: Vec<String> = ["zepa", "lint", "--check", "main.zp"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(parse_tool_args(&lint, false).is_err());
        let extra: Vec<String> = ["zepa", "lint", "a.zp", "b.zp"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(parse_tool_args(&extra, false).is_err());
        let missing: Vec<String> = ["zepa", "lint", "--json"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(parse_tool_args(&missing, false).is_err());
    }

    #[test]
    fn canonical_help_lists_supported_commands() {
        for command in [
            "zepa run",
            "zepa fmt",
            "zepa lint",
            "zepa doctor",
            "zepa check",
            "zepa test",
            "zepa lock",
            "zepa lock-migrate",
            "zepa add",
            "zepa install",
            "zepa update",
            "zepa registry serve",
            "zepa build",
            "zepa new",
            "zepa web check",
            "zepa web routes",
            "zepa explain route",
            "zepa db check",
            "zepa db plan",
            "zepa db inspect",
            "zepa db migrate",
            "zepa init",
            "zepa lsp",
            "zepa async-check",
            "zepa driver status",
            "zepa driver check",
            "zepa driver build",
            "zepa driver run",
            "zepa driver test",
            "zepa bootstrap status",
            "zepa bootstrap vm-demo",
            "zepa bootstrap tokens",
            "zepa bootstrap ast",
            "zepa bootstrap typed-ir",
            "zepa bootstrap diagnostics",
            "zepa conformance",
            "zepa --version",
            "zepa --help",
        ] {
            assert!(CLI_HELP.contains(command), "missing help entry: {command}");
        }
        assert!(!CLI_HELP.contains("\\n"));
    }
}
