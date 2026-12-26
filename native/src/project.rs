use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::ast::{parse_program, Stmt};
use crate::database::validate_database_manifest;
use crate::registry::{
    cache_package, cache_package_source_with_credentials, load_registry_credentials,
    package_cache_path, read_index, read_index_source_with_credentials, resolve_dependency_graph,
    verify_cached_package, version_satisfies_requirement, RegistryPackage,
};
use crate::value::{Param, StaticSignature};

use super::{
    manifest_value, parse_diagnostic, read_limited_text, run, validate_function_calls,
    validate_function_returns, validate_function_signatures,
};

/// Resolve the project manifest: `zepa.toml` is primary; a legacy
/// `zap.toml` is read as a fallback (with a one-time warning) when the
/// primary file is absent. When both exist, `zepa.toml` wins and the
/// stale legacy file is warned about, never silently merged.
pub(crate) fn manifest_path(dir: &Path) -> PathBuf {
    config_file_path(dir, "zepa.toml", "zap.toml")
}

/// Resolve the project lockfile: `zepa.lock` is primary, with the same
/// legacy `zap.lock` read fallback as [`manifest_path`]. Writers always
/// write `zepa.lock`; the legacy file is left in place for the user.
pub(crate) fn lockfile_path(dir: &Path) -> PathBuf {
    config_file_path(dir, "zepa.lock", "zap.lock")
}

fn config_file_path(dir: &Path, primary: &str, legacy: &str) -> PathBuf {
    let primary_path = dir.join(primary);
    let legacy_path = dir.join(legacy);
    if primary_path.is_file() {
        if legacy_path.is_file() {
            warn_legacy_config_once(&format!(
                "warning: both {primary} and legacy {legacy} exist in {}; using {primary} - please remove {legacy}",
                dir.display()
            ));
        }
        primary_path
    } else if legacy_path.is_file() {
        warn_legacy_config_once(&format!(
            "warning: using legacy {legacy} in {}; rename it to {primary}",
            dir.display()
        ));
        legacy_path
    } else {
        primary_path
    }
}

fn warn_legacy_config_once(message: &str) {
    use std::sync::{Mutex, OnceLock};
    static WARNED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let warned = WARNED.get_or_init(|| Mutex::new(HashSet::new()));
    if let Ok(mut warned) = warned.lock() {
        if warned.insert(message.to_string()) {
            eprintln!("{message}");
        }
    }
}

/// Registry cache root for a project: `ZEPA_CACHE_DIR` (legacy
/// `ZAP_CACHE_DIR` fallback) wins; otherwise `.zepa/cache`, falling back
/// to an existing legacy `.zap/cache` so offline locked packages keep
/// working after the rename.
pub(crate) fn project_cache_root(dir: &Path) -> PathBuf {
    if let Some(path) = crate::env_compat::env_var_os("ZEPA_CACHE_DIR") {
        return PathBuf::from(path);
    }
    let primary = dir.join(".zepa/cache");
    let legacy = dir.join(".zap/cache");
    if !primary.is_dir() && legacy.is_dir() {
        warn_legacy_config_once(&format!(
            "warning: using legacy .zap/cache in {}; new caches use .zepa/cache",
            dir.display()
        ));
        return legacy;
    }
    primary
}

/// Security validation for path operations to prevent directory traversal attacks
#[allow(dead_code)]
pub(crate) fn validate_path_security(path: &Path, project_root: &Path) -> Result<(), String> {
    // Reject absolute paths
    if path.is_absolute() {
        return Err(format!(
            "security: absolute path not allowed: {}",
            path.display()
        ));
    }

    // Normalize the path and check for traversal components
    let normalized = path.canonicalize().map_err(|e| {
        format!(
            "security: cannot canonicalize path {}: {}",
            path.display(),
            e
        )
    })?;

    // Check if the normalized path is within project root
    let canonical_root = project_root.canonicalize().map_err(|e| {
        format!(
            "security: cannot canonicalize project root {}: {}",
            project_root.display(),
            e
        )
    })?;

    if !normalized.starts_with(&canonical_root) {
        return Err(format!(
            "security: path {} escapes project root {}",
            normalized.display(),
            canonical_root.display()
        ));
    }

    // Check for symlink components that could escape project boundary
    check_symlink_security(&normalized, &canonical_root)?;

    Ok(())
}

/// Check that symlinks don't escape the project boundary
#[allow(dead_code)]
fn check_symlink_security(path: &Path, project_root: &Path) -> Result<(), String> {
    let mut current = path;

    while let Some(parent) = current.parent() {
        if parent == project_root {
            break;
        }

        if let Ok(metadata) = fs::symlink_metadata(current) {
            if metadata.is_symlink() {
                let target = fs::read_link(current).map_err(|e| {
                    format!("security: cannot read symlink {}: {}", current.display(), e)
                })?;

                // Check if symlink target is absolute and outside project
                if Path::new(&target).is_absolute() {
                    let canonical_target = Path::new(&target).canonicalize().map_err(|e| {
                        format!(
                            "security: cannot canonicalize symlink target {}: {}",
                            target.display(),
                            e
                        )
                    })?;

                    if !canonical_target.starts_with(project_root) {
                        return Err(format!(
                            "security: symlink {} points outside project root to {}",
                            current.display(),
                            canonical_target.display()
                        ));
                    }
                }
            }
        }

        current = parent;
    }

    Ok(())
}

/// Validate module path security to prevent escaping module boundaries
#[allow(dead_code)]
pub(crate) fn validate_module_path_security(
    module_path: &Path,
    project_root: &Path,
) -> Result<(), String> {
    validate_path_security(module_path, project_root)?;

    // Additional module-specific checks
    if module_path.components().any(|c| c.as_os_str() == "..") {
        return Err(format!(
            "security: module path contains parent directory component: {}",
            module_path.display()
        ));
    }

    Ok(())
}

/// Check for directory traversal attempts in path strings
#[allow(dead_code)]
pub(crate) fn detect_path_traversal(path: &str) -> bool {
    path.contains("..") || path.starts_with('/') || path.starts_with('\\')
}

/// Sanitize a path string to prevent traversal attacks
#[allow(dead_code)]
pub(crate) fn sanitize_path(path: &str) -> Result<String, String> {
    if detect_path_traversal(path) {
        return Err(format!("security: path traversal detected in: {path}"));
    }

    // Remove any suspicious patterns
    let normalized = path.replace("\\", "/").replace("//", "/");
    let sanitized = normalized.trim_matches('/');

    Ok(sanitized.to_string())
}

pub(crate) fn validate_project(dir: &Path) -> Result<String, String> {
    validate_project_with_lock_mode(dir, false)
}

pub(crate) fn validate_project_locked(dir: &Path) -> Result<String, String> {
    validate_project_with_lock_mode(dir, true)
}

fn validate_project_with_lock_mode(dir: &Path, require_lockfile: bool) -> Result<String, String> {
    let manifest = manifest_path(dir);
    let text = read_limited_text(&manifest, "manifest read")?;
    validate_manifest_syntax(&text)?;
    manifest_permissions(&text)?;
    validate_database_manifest(&text)?;
    let name =
        manifest_value(&text, "name").ok_or("zepa.toml: missing package name".to_string())?;
    let version =
        manifest_value(&text, "version").ok_or("zepa.toml: missing package version".to_string())?;
    validate_package_metadata(&text, "zepa.toml")?;
    validate_web_manifest(dir, &text)?;
    validate_frontend_manifest(dir, &text)?;
    validate_module_manifest(dir, &text)?;
    let main = manifest_value(&text, "main").unwrap_or_else(|| "main.zp".into());
    let main_path = dir.join(&main);
    if !main_path.is_file() {
        return Err(format!(
            "zepa.toml: main file not found: {}",
            main_path.display()
        ));
    }
    validate_lockfile(dir, &text, require_lockfile)?;
    let source = read_limited_text(&main_path, "source read")?;
    validate_explicit_imports(dir, &text, &source, &main_path)?;
    validate_function_signatures(&source, &main_path)?;
    validate_function_returns(&source, &main_path)?;
    let imported_signatures = collect_imported_signatures(dir, &text, &main_path, &source)?;
    validate_function_calls(&source, &main_path, &imported_signatures)?;
    // `zepa check` must reject a main source the parser rejects (e.g. a
    // missing block colon); the line-based validators above never parse
    // it, so syntax errors used to pass as a valid project. Parse last
    // so signature/call TypeErrors keep their existing kind and line.
    parse_program(&source).map_err(|error| parse_diagnostic(&main_path, &error))?;
    Ok(format!("{name} {version} (main: {main})"))
}

fn collect_imported_signatures(
    dir: &Path,
    manifest: &str,
    source_path: &Path,
    source: &str,
) -> Result<HashMap<String, StaticSignature>, String> {
    let has_import = source.lines().any(|line| {
        let line = line.trim_start();
        line == "import" || line.starts_with("import ")
    });
    if !has_import {
        return Ok(HashMap::new());
    }
    let root_dir = dir.join(module_root(manifest));
    let mut visited = HashSet::new();
    let mut signatures = HashMap::new();
    collect_module_signatures(
        &root_dir,
        source_path,
        source,
        &mut visited,
        &mut signatures,
    )?;
    Ok(signatures)
}

fn collect_module_signatures(
    root_dir: &Path,
    source_path: &Path,
    source: &str,
    visited: &mut HashSet<PathBuf>,
    signatures: &mut HashMap<String, StaticSignature>,
) -> Result<(), String> {
    if !visited.insert(source_path.to_path_buf()) {
        return Ok(());
    }
    let program = parse_program(source).map_err(|error| parse_diagnostic(source_path, &error))?;
    for statement in program.statements {
        match statement.node {
            Stmt::Function {
                name,
                type_params,
                params,
                return_type,
                exported: true,
                ..
            } => {
                signatures.insert(
                    name,
                    StaticSignature {
                        params: params
                            .into_iter()
                            .map(|(name, annotation, default)| Param {
                                name,
                                annotation,
                                default,
                            })
                            .collect(),
                        type_params,
                        return_annotation: return_type,
                    },
                );
            }
            Stmt::Import {
                path,
                explicit: true,
                ..
            } => {
                let target = resolve_import_target(root_dir, source_path, &path)
                    .map_err(|error| format!("{}: {error}", source_path.display()))?;
                let target_source = read_limited_text(&target, "module source read")?;
                collect_module_signatures(root_dir, &target, &target_source, visited, signatures)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn validate_explicit_imports(
    dir: &Path,
    manifest: &str,
    source: &str,
    source_path: &Path,
) -> Result<(), String> {
    let has_explicit_syntax = source.lines().any(|line| {
        let line = line.trim_start();
        line == "module"
            || line.starts_with("module ")
            || line == "import"
            || line.starts_with("import ")
    });
    if !has_explicit_syntax {
        return Ok(());
    }
    let root_dir = dir.join(module_root(manifest));
    let mut states = BTreeMap::new();
    let mut stack = Vec::new();
    validate_module_graph(&root_dir, source_path, source, &mut states, &mut stack)
}

fn validate_module_graph(
    root_dir: &Path,
    source_path: &Path,
    source: &str,
    states: &mut BTreeMap<PathBuf, u8>,
    stack: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let key = source_path.to_path_buf();
    match states.get(&key).copied() {
        Some(2) => return Ok(()),
        Some(1) => {
            let start = stack.iter().position(|path| path == &key).unwrap_or(0);
            let mut cycle = stack[start..]
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>();
            cycle.push(key.display().to_string());
            return Err(format!(
                "circular module dependency: {}",
                cycle.join(" -> ")
            ));
        }
        _ => {}
    }
    states.insert(key.clone(), 1);
    stack.push(key.clone());

    let result = (|| {
        let program =
            parse_program(source).map_err(|error| parse_diagnostic(source_path, &error))?;
        let mut module_name = None;
        for statement in &program.statements {
            match &statement.node {
                Stmt::Module { name } => {
                    if module_name.replace(name.clone()).is_some() {
                        return Err(format!(
                            "{}: duplicate module declaration",
                            source_path.display()
                        ));
                    }
                }
                Stmt::Import {
                    path,
                    explicit: true,
                    ..
                } => {
                    let target = resolve_import_target(root_dir, source_path, path)
                        .map_err(|error| format!("{}: {error}", source_path.display()))?;
                    let target_source = read_limited_text(&target, "module source read")?;
                    let target_has_explicit_syntax = target_source.lines().any(|line| {
                        let line = line.trim_start();
                        line == "module"
                            || line.starts_with("module ")
                            || line == "import"
                            || line.starts_with("import ")
                    });
                    if target_has_explicit_syntax {
                        validate_module_graph(root_dir, &target, &target_source, states, stack)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    })();

    stack.pop();
    if result.is_ok() {
        states.insert(key, 2);
    }
    result
}

fn module_root(manifest: &str) -> PathBuf {
    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if let Some(value) = line.strip_prefix("root =") {
            let value = value.trim().trim_matches('"');
            if !value.is_empty() {
                return PathBuf::from(value);
            }
        }
    }
    PathBuf::from(".")
}

fn import_target_path(path: &str) -> Result<PathBuf, String> {
    let normalized = path.trim().trim_matches('"');
    if normalized.is_empty() || normalized.starts_with('/') || normalized.contains('\\') {
        return Err(format!("invalid explicit import path `{path}`"));
    }
    let mut relative = PathBuf::new();
    for component in normalized.split('.') {
        if component.is_empty() || component == ".." || component == "." {
            return Err(format!("invalid explicit import path `{path}`"));
        }
        relative.push(component);
    }
    if relative.extension().is_none() {
        relative.set_extension("zp");
    }
    if relative
        .components()
        .any(|component| component == std::path::Component::ParentDir)
    {
        return Err(format!("invalid explicit import path `{path}`"));
    }
    Ok(relative)
}

#[allow(dead_code)]
pub(crate) fn resolve_relative_path(
    base_path: &Path,
    relative_spec: &str,
) -> Result<PathBuf, String> {
    let normalized = relative_spec.trim().trim_matches('"');
    if normalized.is_empty() {
        return Ok(base_path.to_path_buf());
    }

    let base_parent = base_path.parent().unwrap_or_else(|| Path::new("."));
    let mut result = base_parent.to_path_buf();

    for _component in normalized.split("..") {
        if !result.pop() {
            return Err(format!(
                "relative path goes beyond project root: {relative_spec}"
            ));
        }
    }

    let remaining = normalized.split("..").last().unwrap_or("");
    if !remaining.is_empty() {
        for component in remaining.split('.') {
            if component.is_empty() || component == "." {
                continue;
            }
            result.push(component);
        }
    }

    Ok(result)
}

pub(crate) fn validate_package_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("package name cannot be empty".to_string());
    }

    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    {
        return Err(format!(
            "package name can only contain alphanumeric characters, underscores, and hyphens: {name}"
        ));
    }

    if name
        .chars()
        .next()
        .map(|c| c.is_ascii_digit())
        .unwrap_or(false)
    {
        return Err("package name cannot start with a digit".to_string());
    }

    Ok(())
}

#[allow(dead_code)]
pub(crate) fn standard_module_resolution(
    module_name: &str,
    current_path: &Path,
    root_dir: &Path,
) -> Result<PathBuf, String> {
    validate_package_name(module_name)?;

    // Try standard directories
    let standard_dirs = ["modules", "lib", "src"];

    for dir in &standard_dirs {
        let candidate = root_dir.join(dir).join(format!("{module_name}.zp"));
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    // Try relative to current file
    let current_dir = current_path.parent().unwrap_or_else(|| Path::new("."));
    let relative_candidate = current_dir.join(format!("{module_name}.zp"));
    if relative_candidate.is_file() {
        return Ok(relative_candidate);
    }

    Err(format!("module not found: {module_name}"))
}

fn validate_module_manifest(dir: &Path, manifest: &str) -> Result<(), String> {
    let mut in_module = false;
    let mut root = None;
    let mut entries = None;
    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_module = line == "[module]";
            continue;
        }
        if !in_module {
            continue;
        }
        let Some((key, raw_value)) = line.split_once('=') else {
            return Err(format!("zepa.toml: invalid module entry `{line}`"));
        };
        let key = key.trim();
        let value = raw_value.trim();
        match key {
            "root" => {
                let value = value.trim_matches('"');
                if value.is_empty() || value.contains(['\n', '\r']) {
                    return Err("zepa.toml: module root must be a non-empty path".into());
                }
                root = Some(value.to_string());
            }
            "entries" => {
                let body = value
                    .strip_prefix('[')
                    .and_then(|value| value.strip_suffix(']'))
                    .ok_or("zepa.toml: module entries must be an array".to_string())?;
                let mut parsed = Vec::new();
                for item in body.split(',') {
                    let item = item.trim();
                    if item.is_empty() {
                        continue;
                    }
                    let path = item.trim_matches('"');
                    if path.is_empty() {
                        return Err("zepa.toml: module entries cannot contain empty paths".into());
                    }
                    parsed.push(path.to_string());
                }
                entries = Some(parsed);
            }
            _ => return Err(format!("zepa.toml: unknown module field `{key}`")),
        }
    }
    let Some(root) = root else {
        return Ok(());
    };
    let root_path = Path::new(&root);
    if root_path.is_absolute()
        || root_path
            .components()
            .any(|component| component == std::path::Component::ParentDir)
    {
        return Err("zepa.toml: module root must be a relative path without `..`".into());
    }
    let root_dir = dir.join(root_path);
    if !root_dir.is_dir() {
        return Err(format!(
            "zepa.toml: module root not found: {}",
            root_dir.display()
        ));
    }
    let mut seen = HashSet::new();
    for entry in entries.unwrap_or_default() {
        let entry_path = Path::new(&entry);
        if entry_path.is_absolute()
            || entry_path
                .components()
                .any(|component| component == std::path::Component::ParentDir)
            || entry_path.extension().and_then(|value| value.to_str()) != Some("zp")
        {
            return Err(format!("zepa.toml: invalid module entry `{entry}`"));
        }
        if !seen.insert(entry.clone()) {
            return Err(format!("zepa.toml: duplicate module entry `{entry}`"));
        }
        let path = root_dir.join(entry_path);
        if !path.is_file() {
            return Err(format!(
                "zepa.toml: module entry not found: {}",
                path.display()
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LockedRegistryPackage {
    name: String,
    version: String,
    source: String,
    checksum: String,
}

impl LockedRegistryPackage {
    fn from_registry(package: &RegistryPackage) -> Self {
        Self {
            name: package.name.clone(),
            version: package.version.clone(),
            source: package.source.clone(),
            checksum: package.checksum.clone(),
        }
    }

    fn into_registry(self) -> RegistryPackage {
        RegistryPackage {
            name: self.name,
            version: self.version,
            source: self.source,
            checksum: self.checksum,
            yanked: false,
            dependencies: BTreeMap::new(),
            // Lockfiles pin identity only; index metadata is not
            // persisted there and defaults on reconstruction.
            description: None,
            license: None,
            repository: None,
            keywords: Vec::new(),
            permissions: Vec::new(),
            official: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum DependencySpec {
    Requirement(String),
    LocalPath(String),
}

impl DependencySpec {
    fn lock_value(&self) -> String {
        match self {
            Self::Requirement(value) => format!("\"{value}\""),
            Self::LocalPath(path) => format!("{{ path = \"{path}\" }}"),
        }
    }
}

fn parse_dependencies(manifest: &str) -> Result<BTreeMap<String, DependencySpec>, String> {
    let mut dependencies = BTreeMap::new();
    let mut in_dependencies = false;
    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_dependencies = line == "[dependencies]";
            continue;
        }
        if !in_dependencies {
            continue;
        }
        let (name, value) = line
            .split_once('=')
            .ok_or_else(|| format!("zepa.toml: invalid dependency entry `{line}`"))?;
        let name = name.trim();
        let raw_value = value.trim();
        if name.is_empty() || raw_value.is_empty() || name.contains(char::is_whitespace) {
            return Err(format!("zepa.toml: invalid dependency entry `{line}`"));
        }
        validate_package_name(name).map_err(|error| format!("zepa.toml: {error}"))?;
        let spec = if raw_value.starts_with('{') {
            let path = raw_value
                .strip_prefix('{')
                .and_then(|value| value.strip_suffix('}'))
                .and_then(|value| value.split_once("path"))
                .and_then(|(_, value)| value.split_once('='))
                .map(|(_, value)| value.trim().trim_matches('"').to_string())
                .filter(|path| !path.is_empty())
                .ok_or_else(|| format!("zepa.toml: invalid local path dependency `{line}`"))?;
            DependencySpec::LocalPath(path)
        } else {
            let requirement = raw_value.trim_matches('"').to_string();
            if requirement.contains('\n') || requirement.is_empty() {
                return Err(format!("zepa.toml: invalid dependency entry `{line}`"));
            }
            DependencySpec::Requirement(requirement)
        };
        if dependencies.insert(name.to_string(), spec).is_some() {
            return Err(format!("zepa.toml: duplicate dependency `{name}`"));
        }
    }
    Ok(dependencies)
}

fn validate_web_manifest(dir: &Path, manifest: &str) -> Result<(), String> {
    let known = [
        "routes",
        "models",
        "middleware",
        "migrations",
        "admin",
        "server",
        "assets",
        "serialization",
    ];
    let mut in_web = false;
    let mut saw_web = false;
    let mut values = BTreeMap::new();
    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_web = line == "[web]";
            saw_web |= in_web;
            continue;
        }
        if !in_web {
            continue;
        }
        let Some((key, raw_value)) = line.split_once('=') else {
            return Err(format!("zepa.toml: invalid Web entry `{line}`"));
        };
        let key = key.trim();
        let value = raw_value.trim();
        if !known.contains(&key) {
            return Err(format!("zepa.toml: unknown Web field `{key}`"));
        }
        if values.insert(key.to_string(), value.to_string()).is_some() {
            return Err(format!("zepa.toml: duplicate Web field `{key}`"));
        }
        if value.len() < 2 || !value.starts_with('"') || !value.ends_with('"') {
            return Err(format!(
                "zepa.toml: Web field `{key}` must be a quoted string"
            ));
        }
        if key != "serialization" {
            let path = value.trim_matches('"');
            let candidate = Path::new(path);
            if path.is_empty()
                || candidate.is_absolute()
                || candidate
                    .components()
                    .any(|component| component == std::path::Component::ParentDir)
            {
                return Err(format!(
                    "zepa.toml: Web field `{key}` must be a safe relative path"
                ));
            }
        } else if value.trim_matches('"') != "json-by-default" {
            return Err(
                "zepa.toml: Web serialization must be `json-by-default` for the first Web profile"
                    .into(),
            );
        }
    }
    if !saw_web {
        return Ok(());
    }
    for key in [
        "routes",
        "models",
        "middleware",
        "migrations",
        "admin",
        "server",
        "assets",
    ] {
        let Some(raw_value) = values.get(key) else {
            return Err(format!("zepa.toml: Web field `{key}` is required"));
        };
        let path = dir.join(raw_value.trim_matches('"'));
        let valid = if key == "models" || key == "migrations" || key == "assets" {
            path.is_dir()
        } else {
            path.is_file()
        };
        if !valid {
            return Err(format!(
                "zepa.toml: Web {key} path not found: {}",
                path.display()
            ));
        }
    }
    Ok(())
}

fn validate_frontend_manifest(dir: &Path, manifest: &str) -> Result<(), String> {
    let mut in_frontend = false;
    let mut saw_frontend = false;
    let mut values = BTreeMap::new();
    let allowed = ["framework", "output", "spa_fallback"];
    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_frontend = line == "[frontend]";
            saw_frontend |= in_frontend;
            continue;
        }
        if !in_frontend {
            continue;
        }
        let Some((key, raw_value)) = line.split_once('=') else {
            return Err(format!("zepa.toml: invalid Frontend entry `{line}`"));
        };
        let key = key.trim();
        let value = raw_value.trim();
        if !allowed.contains(&key) {
            return Err(format!("zepa.toml: unknown Frontend field `{key}`"));
        }
        if values.insert(key.to_string(), value.to_string()).is_some() {
            return Err(format!("zepa.toml: duplicate Frontend field `{key}`"));
        }
        if value.len() < 2 || !value.starts_with('"') || !value.ends_with('"') {
            return Err(format!(
                "zepa.toml: Frontend field `{key}` must be a quoted string"
            ));
        }
        if key != "framework" {
            let path = value.trim_matches('"');
            let candidate = Path::new(path);
            if path.is_empty()
                || candidate.is_absolute()
                || candidate
                    .components()
                    .any(|component| component == std::path::Component::ParentDir)
            {
                return Err(format!(
                    "zepa.toml: Frontend field `{key}` must be a safe relative path"
                ));
            }
        }
    }
    if !saw_frontend {
        return Ok(());
    }
    if !manifest.lines().any(|line| line.trim() == "[web]") {
        return Err("zepa.toml: [frontend] requires a [web] section".into());
    }
    let framework = values
        .get("framework")
        .ok_or("zepa.toml: Frontend field `framework` is required".to_string())?
        .trim_matches('"');
    if !matches!(framework, "plain" | "react" | "vue" | "svelte" | "other") {
        return Err(
            "zepa.toml: Frontend framework must be plain, react, vue, svelte, or other".into(),
        );
    }
    let output = values
        .get("output")
        .ok_or("zepa.toml: Frontend field `output` is required".to_string())?
        .trim_matches('"');
    let output_path = dir.join(output);
    if !output_path.is_dir() {
        return Err(format!(
            "zepa.toml: Frontend output directory not found: {}",
            output_path.display()
        ));
    }
    let fallback = values
        .get("spa_fallback")
        .ok_or("zepa.toml: Frontend field `spa_fallback` is required".to_string())?
        .trim_matches('"');
    if !output_path.join(fallback).is_file() {
        return Err(format!(
            "zepa.toml: Frontend SPA fallback not found: {}",
            output_path.join(fallback).display()
        ));
    }
    Ok(())
}
fn validate_manifest_syntax(manifest: &str) -> Result<(), String> {
    let allowed_sections = [
        "package",
        "dependencies",
        "module",
        "web",
        "frontend",
        "database",
        "permissions",
    ];
    let mut section = "package";
    let mut keys = HashSet::new();
    for (index, raw_line) in manifest.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            if !line.ends_with(']') {
                return Err(format!(
                    "zepa.toml: unterminated section at line {line_number}"
                ));
            }
            section = line.trim_start_matches('[').trim_end_matches(']');
            if !allowed_sections.contains(&section) {
                return Err(format!("zepa.toml: unknown section `[{section}]`"));
            }
            keys.clear();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("zepa.toml: invalid entry at line {line_number}"));
        };
        let key = key.trim();
        let value = value.trim();
        if key.is_empty() {
            return Err(format!("zepa.toml: invalid entry at line {line_number}"));
        }
        if !keys.insert(key.to_string()) {
            return Err(format!("zepa.toml: duplicate key `{key}` in [{section}]"));
        }
        let quote_count = value.chars().filter(|character| *character == '"').count();
        if quote_count % 2 != 0 {
            return Err(format!(
                "zepa.toml: unterminated quote at line {line_number}"
            ));
        }
    }
    Ok(())
}

fn validate_package_metadata(manifest: &str, context: &str) -> Result<(), String> {
    let known = [
        "description",
        "authors",
        "license",
        "repository",
        "checksum",
    ];
    let mut in_package = false;
    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        let Some((key, raw_value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if !known.contains(&key) {
            continue;
        }
        let value = raw_value.trim();
        if value.is_empty() || value.contains(['\n', '\r']) {
            return Err(format!(
                "{context}: metadata field `{key}` must not be empty"
            ));
        }
        if key == "authors" {
            let valid_array = value.starts_with('[') && value.ends_with(']') && value.len() > 2;
            let valid_string = value.starts_with('"') && value.ends_with('"') && value.len() > 2;
            if !valid_array && !valid_string {
                return Err(format!(
                    "{context}: metadata field `authors` must be a non-empty string or array"
                ));
            }
        } else {
            let quoted = value.starts_with('"') && value.ends_with('"') && value.len() > 2;
            if !quoted {
                return Err(format!(
                    "{context}: metadata field `{key}` must be a non-empty string"
                ));
            }
        }
        if key == "checksum" {
            let checksum = value.trim_matches('"');
            if checksum.len() != 64 || !checksum.chars().all(|ch| ch.is_ascii_hexdigit()) {
                return Err(format!("{context}: metadata field `checksum` must be a 64-character hexadecimal SHA-256 value"));
            }
        }
    }
    Ok(())
}

fn toml_escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn canonical_lockfile(
    name: &str,
    version: &str,
    dependencies: &BTreeMap<String, DependencySpec>,
    resolved: &[LockedRegistryPackage],
) -> String {
    let lockfile_version = if resolved.is_empty() { 1 } else { 2 };
    let mut output = format!(
        "# This file is generated by Zepa. Do not edit manually.\nlockfile_version = {lockfile_version}\n\n[package]\n"
    );
    output.push_str(&format!(
        "name = \"{}\"\nversion = \"{}\"\n\n[dependencies]\n",
        toml_escape(name),
        toml_escape(version)
    ));
    for (dependency, requirement) in dependencies {
        output.push_str(&format!("{dependency} = {}\n", requirement.lock_value()));
    }
    if !resolved.is_empty() {
        output.push_str("\n[resolved]\n");
        for package in resolved {
            output.push_str(&format!(
                "{}.version = \"{}\"\n{}.source = \"{}\"\n{}.checksum = \"{}\"\n",
                package.name,
                toml_escape(&package.version),
                package.name,
                toml_escape(&package.source),
                package.name,
                toml_escape(&package.checksum)
            ));
        }
    }
    output
}

fn parse_lockfile_quoted(value: &str, context: &str) -> Result<String, String> {
    let value = value.trim();
    if !value.starts_with('"') || !value.ends_with('"') || value.len() < 2 {
        return Err(format!("zepa.lock: {context} must be a quoted string"));
    }
    let body = &value[1..value.len() - 1];
    let mut output = String::new();
    let mut escaped = false;
    for character in body.chars() {
        if escaped {
            match character {
                'n' => output.push('\n'),
                'r' => output.push('\r'),
                '"' => output.push('"'),
                '\\' => output.push('\\'),
                _ => return Err(format!("zepa.lock: invalid escape in {context}")),
            }
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else {
            output.push(character);
        }
    }
    if escaped {
        return Err(format!("zepa.lock: invalid escape in {context}"));
    }
    Ok(output)
}

#[allow(private_interfaces)]
pub fn parse_resolved_lockfile(text: &str) -> Result<Vec<LockedRegistryPackage>, String> {
    let version = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("lockfile_version = "))
        .ok_or("zepa.lock: missing lockfile_version".to_string())?
        .parse::<u32>()
        .map_err(|_| "zepa.lock: invalid lockfile_version".to_string())?;
    if version == 1 {
        return Ok(Vec::new());
    }
    if version != 2 {
        return Err(format!("zepa.lock: unsupported lockfile_version {version}"));
    }

    let mut in_resolved = false;
    let mut entries: BTreeMap<String, [Option<String>; 3]> = BTreeMap::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_resolved = line == "[resolved]";
            continue;
        }
        if !in_resolved {
            continue;
        }
        let (key, raw_value) = line
            .split_once('=')
            .ok_or_else(|| format!("zepa.lock: invalid resolved entry `{line}`"))?;
        let (name, field) = key
            .trim()
            .split_once('.')
            .ok_or_else(|| format!("zepa.lock: invalid resolved key `{}`", key.trim()))?;
        validate_package_name(name).map_err(|error| format!("zepa.lock: {error}"))?;
        let index = match field.trim() {
            "version" => 0,
            "source" => 1,
            "checksum" => 2,
            other => return Err(format!("zepa.lock: unknown resolved field `{other}`")),
        };
        let value = parse_lockfile_quoted(raw_value, &format!("{name}.{field}"))?;
        let entry = entries
            .entry(name.to_string())
            .or_insert([None, None, None]);
        if entry[index].replace(value).is_some() {
            return Err(format!(
                "zepa.lock: duplicate resolved field `{name}.{field}`"
            ));
        }
    }

    let mut resolved = Vec::new();
    for (name, fields) in entries {
        let version = fields[0]
            .clone()
            .ok_or_else(|| format!("zepa.lock: resolved package `{name}` is missing version"))?;
        let source = fields[1]
            .clone()
            .ok_or_else(|| format!("zepa.lock: resolved package `{name}` is missing source"))?;
        let checksum = fields[2]
            .clone()
            .ok_or_else(|| format!("zepa.lock: resolved package `{name}` is missing checksum"))?;
        if source.is_empty() {
            return Err(format!(
                "zepa.lock: resolved package `{name}` has empty source"
            ));
        }
        if checksum.len() != 64
            || !checksum
                .chars()
                .all(|character| character.is_ascii_hexdigit())
        {
            return Err(format!(
                "zepa.lock: resolved package `{name}` has invalid checksum"
            ));
        }
        resolved.push(LockedRegistryPackage {
            name,
            version,
            source,
            checksum,
        });
    }
    if resolved.is_empty() {
        return Err("zepa.lock: version 2 requires a resolved package section".into());
    }
    Ok(resolved)
}

fn validate_lockfile(
    dir: &Path,
    manifest: &str,
    require_lockfile: bool,
) -> Result<Vec<LockedRegistryPackage>, String> {
    let dependencies = parse_dependencies(manifest)?;
    validate_dependency_graph(dir, &dependencies)?;
    let lock_path = lockfile_path(dir);
    if dependencies.is_empty() && !lock_path.exists() {
        if require_lockfile {
            return Err("zepa.lock: missing lockfile; run `zepa lock` to generate it".into());
        }
        return Ok(Vec::new());
    }
    let name = manifest_value(manifest, "name").unwrap_or_default();
    let version = manifest_value(manifest, "version").unwrap_or_default();
    let actual = fs::read_to_string(&lock_path)
        .map_err(|_| "zepa.lock: missing lockfile; run `zepa lock` to generate it".to_string())?;
    let resolved = parse_resolved_lockfile(&actual).map_err(|_| {
        "zepa.lock: out of date or non-canonical; run `zepa lock` to regenerate it".to_string()
    })?;
    let expected = canonical_lockfile(&name, &version, &dependencies, &resolved);
    // Dual-read: lockfiles generated before the rename carry the legacy
    // "generated by Zap" header; accept that exact variant too.
    let legacy_expected = expected.replacen(
        "# This file is generated by Zepa.",
        "# This file is generated by Zap.",
        1,
    );
    if actual != expected && actual != legacy_expected {
        return Err(
            "zepa.lock: out of date or non-canonical; run `zepa lock` to regenerate it".into(),
        );
    }
    Ok(resolved)
}

pub(crate) fn registry_packages_from_lockfile(dir: &Path) -> Result<Vec<RegistryPackage>, String> {
    let manifest = fs::read_to_string(manifest_path(dir))
        .map_err(|_| "zepa.toml: missing manifest".to_string())?;
    validate_lockfile(dir, &manifest, false).map(|packages| {
        packages
            .into_iter()
            .map(LockedRegistryPackage::into_registry)
            .collect()
    })
}

pub(crate) fn add_dependency(dir: &Path, name: &str, requirement: &str) -> Result<String, String> {
    validate_package_name(name).map_err(|_| format!("invalid dependency name `{name}`"))?;
    if requirement.is_empty() || requirement.contains('"') || requirement.contains('\n') {
        return Err("dependency requirement must be a non-empty single-line value".to_string());
    }
    let manifest_path = manifest_path(dir);
    let manifest = read_limited_text(&manifest_path, "manifest read")?;
    let mut lines: Vec<String> = manifest.lines().map(str::to_string).collect();
    let mut section_start = None;
    let mut section_end = lines.len();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed == "[dependencies]" {
            section_start = Some(index);
            continue;
        }
        if section_start.is_some() && trimmed.starts_with('[') {
            section_end = index;
            break;
        }
    }
    let entry = format!("{name} = \"{requirement}\"");
    match section_start {
        Some(start) => {
            let end = section_end;
            let mut dependencies = parse_dependencies(&manifest)?;
            if dependencies.contains_key(name) {
                return Err(format!("dependency already exists: `{name}`"));
            }
            dependencies.insert(
                name.to_string(),
                DependencySpec::Requirement(requirement.to_string()),
            );
            let mut replacement = vec!["[dependencies]".to_string()];
            for (dependency, value) in dependencies {
                replacement.push(format!("{dependency} = {}", value.lock_value()));
            }
            lines.splice(start..end, replacement);
        }
        None => {
            if !lines.is_empty() && lines.last().is_some_and(|line| !line.is_empty()) {
                lines.push(String::new());
            }
            lines.push("[dependencies]".to_string());
            lines.push(entry);
        }
    }
    let mut updated = lines.join("\n");
    updated.push('\n');
    fs::write(&manifest_path, updated)
        .map_err(|e| format!("zepa.toml: cannot write manifest: {e}"))?;
    for lock_name in ["zepa.lock", "zap.lock"] {
        let lock_path = dir.join(lock_name);
        if lock_path.exists() {
            fs::remove_file(lock_path)
                .map_err(|e| format!("zepa.lock: cannot invalidate lockfile: {e}"))?;
        }
    }
    Ok(format!("added dependency `{name}` = \"{requirement}\""))
}

fn validate_dependency_graph(
    root: &Path,
    dependencies: &BTreeMap<String, DependencySpec>,
) -> Result<(), String> {
    let mut active = Vec::new();
    let mut completed = HashSet::new();
    for (name, spec) in dependencies {
        visit_dependency(root, name, spec, &mut active, &mut completed)?;
    }
    Ok(())
}

fn visit_dependency(
    parent: &Path,
    name: &str,
    spec: &DependencySpec,
    active: &mut Vec<(String, PathBuf)>,
    completed: &mut HashSet<PathBuf>,
) -> Result<(), String> {
    let DependencySpec::LocalPath(raw_path) = spec else {
        return Ok(());
    };
    let dependency_dir = parent.join(raw_path);
    if !dependency_dir.is_dir() {
        return Err(format!(
            "dependency `{name}`: local path does not exist: {}",
            dependency_dir.display()
        ));
    }
    let identity = fs::canonicalize(&dependency_dir).map_err(|e| {
        format!(
            "dependency `{name}`: cannot canonicalize local path {}: {e}",
            dependency_dir.display()
        )
    })?;
    if let Some(position) = active.iter().position(|(_, path)| path == &identity) {
        let mut cycle = active[position..]
            .iter()
            .map(|(package, _)| package.clone())
            .collect::<Vec<_>>();
        cycle.push(name.to_string());
        return Err(format!("dependency cycle detected: {}", cycle.join(" -> ")));
    }
    if completed.contains(&identity) {
        return Ok(());
    }
    let manifest_path = manifest_path(&dependency_dir);
    if !manifest_path.is_file() {
        return Err(format!(
            "dependency `{name}`: missing zepa.toml at {}",
            dependency_dir.display()
        ));
    }
    let text = read_limited_text(&manifest_path, "local dependency manifest read")?;
    validate_package_metadata(&text, &format!("dependency `{name}`"))?;
    let package_name = manifest_value(&text, "name")
        .ok_or_else(|| format!("dependency `{name}`: local zepa.toml is missing package name"))?;
    manifest_value(&text, "version").ok_or_else(|| {
        format!("dependency `{name}`: local zepa.toml is missing package version")
    })?;
    let nested = parse_dependencies(&text)?;
    active.push((package_name, identity.clone()));
    for (nested_name, nested_spec) in &nested {
        visit_dependency(&dependency_dir, nested_name, nested_spec, active, completed)?;
    }
    active.pop();
    completed.insert(identity);
    Ok(())
}

pub(crate) fn write_lockfile(dir: &Path) -> Result<String, String> {
    let manifest_path = manifest_path(dir);
    let manifest = read_limited_text(&manifest_path, "manifest read")?;
    validate_package_metadata(&manifest, "zepa.toml")?;
    let name =
        manifest_value(&manifest, "name").ok_or("zepa.toml: missing package name".to_string())?;
    let version = manifest_value(&manifest, "version")
        .ok_or("zepa.toml: missing package version".to_string())?;
    let dependencies = parse_dependencies(&manifest)?;
    validate_dependency_graph(dir, &dependencies)?;
    let resolved = resolve_registry_dependencies(dir, &dependencies, true, None)?;
    let content = canonical_lockfile(&name, &version, &dependencies, &resolved);
    fs::write(dir.join("zepa.lock"), content)
        .map_err(|e| format!("zepa.lock: cannot write lockfile: {e}"))?;
    Ok(format!(
        "wrote zepa.lock with {} dependencies",
        dependencies.len()
    ))
}

pub(crate) fn migrate_lockfile(dir: &Path) -> Result<String, String> {
    let manifest_path = manifest_path(dir);
    let manifest = read_limited_text(&manifest_path, "manifest read")?;
    validate_package_metadata(&manifest, "zepa.toml")?;
    let name =
        manifest_value(&manifest, "name").ok_or("zepa.toml: missing package name".to_string())?;
    let version = manifest_value(&manifest, "version")
        .ok_or("zepa.toml: missing package version".to_string())?;
    let dependencies = parse_dependencies(&manifest)?;
    validate_dependency_graph(dir, &dependencies)?;
    let lock_path = lockfile_path(dir);
    let existing = fs::read_to_string(&lock_path)
        .map_err(|_| "zepa.lock: missing lockfile; run `zepa lock` first".to_string())?;
    let lockfile_version = existing
        .lines()
        .find_map(|line| line.trim().strip_prefix("lockfile_version = "))
        .and_then(|value| value.trim().parse::<u32>().ok())
        .ok_or_else(|| "zepa.lock: missing or invalid lockfile_version".to_string())?;
    if lockfile_version >= 2 {
        return Ok("zepa.lock is already at lockfile version 2".to_string());
    }
    if lockfile_version != 1 {
        return Err(format!(
            "zepa.lock: unsupported lockfile version {lockfile_version}; upgrade Zepa"
        ));
    }
    let has_registry_dependencies = dependencies
        .values()
        .any(|dependency| matches!(dependency, DependencySpec::Requirement(_)));
    if !has_registry_dependencies {
        return Ok("zepa.lock does not require migration; it has no registry dependencies".into());
    }
    if crate::env_compat::env_var_os("ZEPA_REGISTRY_INDEX").is_none() {
        return Err(
            "zepa.lock: legacy registry lockfile requires migration; set ZEPA_REGISTRY_INDEX and run `zepa lock-migrate`".into(),
        );
    }
    let resolved = resolve_registry_dependencies(dir, &dependencies, true, None)?;
    let content = canonical_lockfile(&name, &version, &dependencies, &resolved);
    // Always write the primary name; a legacy zap.lock is left in place.
    fs::write(dir.join("zepa.lock"), content)
        .map_err(|e| format!("zepa.lock: cannot write migrated lockfile: {e}"))?;
    Ok(format!(
        "migrated zepa.lock from version 1 to version 2 with {} resolved registry packages",
        resolved.len()
    ))
}

pub(crate) fn install_dependencies(dir: &Path) -> Result<String, String> {
    let manifest_path = manifest_path(dir);
    let manifest = read_limited_text(&manifest_path, "manifest read")?;
    manifest_value(&manifest, "name").ok_or("zepa.toml: missing package name".to_string())?;
    manifest_value(&manifest, "version").ok_or("zepa.toml: missing package version".to_string())?;
    manifest_permissions(&manifest)?;
    let dependencies = parse_dependencies(&manifest)?;
    let locked = validate_lockfile(dir, &manifest, false)?;
    // Resolving verifies every locked package already in the cache (or
    // downloads and checksum-verifies it into the cache). Extraction
    // below re-verifies the SHA-256 against the lockfile pin before
    // writing anything, so a cache entry tampered with between the two
    // steps still cannot reach `.zepa/packages/`.
    let resolved = resolve_registry_dependencies(dir, &dependencies, false, Some(&locked))?;
    let cache_root = project_cache_root(dir);
    for package in &resolved {
        let cached = package_cache_path(&cache_root, &package.clone().into_registry());
        let metadata = fs::metadata(&cached).map_err(|error| {
            format!(
                "package {} {} is resolved but not in the cache ({}): {error}",
                package.name,
                package.version,
                cached.display()
            )
        })?;
        if metadata.len() > MAX_PACKAGE_ARCHIVE_BYTES as u64 {
            return Err(format!(
                "package {} {} archive exceeds the {MAX_PACKAGE_ARCHIVE_BYTES} byte limit",
                package.name, package.version
            ));
        }
        let archive = fs::read(&cached).map_err(|error| {
            format!(
                "package {} {} cache read failed ({}): {error}",
                package.name,
                package.version,
                cached.display()
            )
        })?;
        extract_package_archive(
            dir,
            &package.name,
            &package.version,
            &package.checksum,
            &archive,
        )?;
    }
    Ok(format_install_report(&resolved, dependencies.len()))
}

fn format_install_report(packages: &[LockedRegistryPackage], fallback_count: usize) -> String {
    let labels = packages
        .iter()
        .map(|package| format!("{}@{}", package.name, package.version))
        .collect::<Vec<_>>();
    if labels.is_empty() {
        return format!("installed {fallback_count} locked dependencies");
    }
    format!(
        "installed {} locked dependencies: {}",
        labels.len(),
        labels.join(", ")
    )
}

pub(crate) fn update_dependencies(dir: &Path) -> Result<String, String> {
    let manifest_path = manifest_path(dir);
    let manifest = read_limited_text(&manifest_path, "manifest read")?;
    validate_package_metadata(&manifest, "zepa.toml")?;
    let name =
        manifest_value(&manifest, "name").ok_or("zepa.toml: missing package name".to_string())?;
    let version = manifest_value(&manifest, "version")
        .ok_or("zepa.toml: missing package version".to_string())?;
    let dependencies = parse_dependencies(&manifest)?;
    validate_dependency_graph(dir, &dependencies)?;
    let resolved = resolve_registry_dependencies(dir, &dependencies, true, None)?;
    let content = canonical_lockfile(&name, &version, &dependencies, &resolved);
    fs::write(dir.join("zepa.lock"), content)
        .map_err(|e| format!("zepa.lock: cannot write lockfile: {e}"))?;
    Ok(format!(
        "updated zepa.lock with {} dependencies",
        dependencies.len()
    ))
}

fn validate_locked_registry_set(
    dependencies: &BTreeMap<String, DependencySpec>,
    locked: &[LockedRegistryPackage],
) -> Result<(), String> {
    let roots = dependencies
        .iter()
        .filter_map(|(name, spec)| match spec {
            DependencySpec::Requirement(requirement) => Some((name, requirement)),
            DependencySpec::LocalPath(_) => None,
        })
        .collect::<BTreeMap<_, _>>();
    if roots.is_empty() {
        if locked.is_empty() {
            return Ok(());
        }
        return Err(
            "zepa.lock: resolved registry packages exist but manifest has no registry dependencies"
                .into(),
        );
    }
    for (name, requirement) in roots {
        let package = locked
            .iter()
            .find(|package| package.name == *name)
            .ok_or_else(|| format!("zepa.lock: locked package `{name}` is missing"))?;
        if !version_satisfies_requirement(&package.version, requirement)? {
            return Err(format!(
                "zepa.lock: locked package `{name}` version {} does not satisfy `{requirement}`",
                package.version
            ));
        }
    }
    Ok(())
}

fn validate_locked_cache(
    cache_root: &Path,
    locked: &[LockedRegistryPackage],
) -> Result<bool, String> {
    for package in locked {
        let registry_package = package.clone().into_registry();
        let cached = package_cache_path(cache_root, &registry_package);
        if !cached.is_file() {
            return Ok(false);
        }
        verify_cached_package(&cached, &registry_package)?;
    }
    Ok(true)
}

/// Parse `ZEPA_OFFLINE` (legacy `ZAP_OFFLINE` fallback via env_compat).
///
/// `1`/`true`/`yes`/`on` enable cache-only offline mode;
/// `0`/`false`/`no`/`off` (and unset/empty) mean online. Any other
/// value is a deterministic error instead of silently meaning offline,
/// which is what the old presence check did to `ZEPA_OFFLINE=0`.
fn offline_mode() -> Result<bool, String> {
    let Ok(value) = crate::env_compat::env_var("ZEPA_OFFLINE") else {
        return Ok(false);
    };
    parse_offline_value(&value)
}

fn parse_offline_value(value: &str) -> Result<bool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "false" | "no" | "off" => Ok(false),
        "1" | "true" | "yes" | "on" => Ok(true),
        _ => Err(format!(
            "ZEPA_OFFLINE: invalid boolean value `{value}`; use 1/true/yes/on or 0/false/no/off"
        )),
    }
}

fn resolve_registry_dependencies(
    project_dir: &Path,
    dependencies: &BTreeMap<String, DependencySpec>,
    update: bool,
    locked: Option<&[LockedRegistryPackage]>,
) -> Result<Vec<LockedRegistryPackage>, String> {
    let cache_root = project_cache_root(project_dir);
    let Some(index_path) = crate::env_compat::env_var_os("ZEPA_REGISTRY_INDEX") else {
        let locked = locked.unwrap_or_default();
        if !update && !locked.is_empty() {
            validate_locked_registry_set(dependencies, locked)?;
            if !validate_locked_cache(&cache_root, locked)? {
                return Err("registry package is not cached without a registry index".into());
            }
        }
        // A version-1 lockfile records dependency requirements but has no
        // resolved package section. Preserve that legacy offline behavior;
        // version-2 lockfiles are rejected earlier when their resolved section
        // is absent or incomplete.
        return Ok(locked.to_vec());
    };
    if !update {
        let locked = locked.unwrap_or_default();
        if !locked.is_empty() {
            validate_locked_registry_set(dependencies, locked)?;
            if validate_locked_cache(&cache_root, locked)? {
                return Ok(locked.to_vec());
            }
        }
    }
    let index_source = index_path.to_string_lossy().into_owned();
    let credentials = load_registry_credentials()?;
    let index = if Path::new(&index_source).is_file() {
        read_index(Path::new(&index_source))?
    } else {
        read_index_source_with_credentials(&index_source, &credentials)?
    };
    let index_path = PathBuf::from(&index_source);
    let offline = offline_mode()?;
    let trusted_policy = crate::registry::load_effective_trusted_registry_policy()?;
    let roots = dependencies
        .iter()
        .filter_map(|(name, spec)| match spec {
            DependencySpec::Requirement(requirement) => Some((name.clone(), requirement.clone())),
            DependencySpec::LocalPath(_) => None,
        })
        .collect::<BTreeMap<_, _>>();
    let resolved = resolve_dependency_graph(&index, &roots)?;
    let resolved_locked = resolved
        .iter()
        .map(LockedRegistryPackage::from_registry)
        .collect::<Vec<_>>();
    if !update {
        let locked = locked.unwrap_or_default();
        if roots.is_empty() {
            if !locked.is_empty() {
                return Err("zepa.lock: resolved registry packages exist but manifest has no registry dependencies".into());
            }
        } else if !locked.is_empty() && locked != resolved_locked {
            return Err(
                "zepa.lock: registry resolution differs from the lockfile; run `zepa update`"
                    .into(),
            );
        }
    }
    for package in resolved {
        let cached = package_cache_path(&cache_root, &package);
        if cached.is_file() {
            verify_cached_package(&cached, &package)?;
            continue;
        }
        if offline {
            return Err(format!(
                "registry package is not cached in offline mode: {} {}",
                package.name, package.version
            ));
        }
        if package.source.starts_with("http://") || package.source.starts_with("https://") {
            trusted_policy.require_trusted(&package.source)?;
            cache_package_source_with_credentials(
                &package.source,
                &cache_root,
                &package,
                &credentials,
            )?;
        } else {
            let source = package
                .source
                .strip_prefix("file://")
                .unwrap_or(&package.source);
            let source_path = Path::new(source);
            let source_path = if source_path.is_absolute() {
                source_path.to_path_buf()
            } else {
                index_path
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join(source_path)
            };
            cache_package(&source_path, &cache_root, &package)?;
        }
        if update && !cached.is_file() {
            verify_cached_package(&cached, &package)?;
        }
    }
    Ok(resolved_locked)
}
fn qualified_project_root(base: &Path, raw: &str) -> Option<PathBuf> {
    if !raw.starts_with("bootstrap/") {
        return None;
    }
    let mut current = base;
    loop {
        if current.join("bootstrap").is_dir() {
            return Some(current.to_path_buf());
        }
        current = current.parent()?;
    }
}

pub(crate) fn resolve_module(base: &Path, raw: &str) -> Option<PathBuf> {
    // Import names are never filesystem paths out of the project:
    // absolute paths, drive prefixes, backslashes, and `..` components
    // are rejected outright instead of being joined onto `base`.
    if !is_safe_import_name(raw) {
        return None;
    }
    let candidate = if Path::new(raw).extension().is_some() {
        raw.to_string()
    } else {
        format!("{raw}.zp")
    };
    let mut candidates = vec![
        base.join(&candidate),
        base.join("modules").join(&candidate),
        base.join("lib").join(&candidate),
    ];
    if let Some(root) = qualified_project_root(base, raw) {
        candidates.push(root.join(&candidate));
        candidates.push(root.join("modules").join(&candidate));
        candidates.push(root.join("lib").join(&candidate));
    }
    // Project-local modules take precedence over installed packages.
    if let Some(found) = candidates.into_iter().find(|p| p.is_file()) {
        return Some(found);
    }
    resolve_installed_package_module(base, raw)
}

fn is_safe_import_name(raw: &str) -> bool {
    !raw.is_empty()
        && !raw.contains('\\')
        && !raw.starts_with('/')
        && !is_drive_prefixed(raw)
        && raw
            .split('/')
            .all(|component| !component.is_empty() && component != "..")
}

fn is_drive_prefixed(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// Resolve an explicit import for `zepa check`: the same
/// [`resolve_module`] the runtime uses (project-local first, then
/// installed packages under `.zepa/packages/`), then the legacy
/// dotted-path form (`import foo.bar` -> `<root>/foo/bar.zp`) that
/// `resolve_module` does not understand.
fn resolve_import_target(
    root_dir: &Path,
    source_path: &Path,
    path: &str,
) -> Result<PathBuf, String> {
    if let Some(target) = resolve_module(root_dir, path) {
        return Ok(target);
    }
    // A module inside an installed package (or a project subdirectory)
    // may import a sibling by bare name.
    if let Some(parent) = source_path.parent() {
        if parent != root_dir {
            if let Some(target) = resolve_module(parent, path) {
                return Ok(target);
            }
        }
    }
    let relative = import_target_path(path)?;
    let target = root_dir.join(relative);
    if target.is_file() {
        Ok(target)
    } else {
        Err(format!("imported module not found: {}", target.display()))
    }
}

/// Installed-package import resolution: `import "json"` resolves to
/// `.zepa/packages/json-<version>/src/main.zp` and
/// `import "json/extra"` to `.../src/extra.zp`. The version pinned in
/// `zepa.lock` wins; without a parseable lock entry the package must
/// have exactly one installed version, otherwise the import is
/// ambiguous and does not resolve.
fn resolve_installed_package_module(base: &Path, raw: &str) -> Option<PathBuf> {
    let (package_name, module_relative) = parse_package_import(raw)?;
    let mut current = Some(base);
    while let Some(dir) = current {
        let packages_dir = dir.join(".zepa").join("packages");
        if is_real_directory(&packages_dir) {
            if let Some(found) =
                resolve_in_packages_dir(dir, &packages_dir, &package_name, &module_relative)
            {
                return Some(found);
            }
        }
        // Do not cross into a parent project once a manifest marks the
        // project boundary.
        if dir.join("zepa.toml").is_file() || dir.join("zap.toml").is_file() {
            break;
        }
        current = dir.parent();
    }
    None
}

fn parse_package_import(raw: &str) -> Option<(String, PathBuf)> {
    let mut parts = raw.split('/');
    let first = parts.next()?;
    let rest: Vec<&str> = parts.collect();
    let package_name = match first.strip_suffix(".zp") {
        Some(stem) if rest.is_empty() => stem,
        Some(_) => return None,
        None => first,
    };
    if package_name.contains('.') || validate_package_name(package_name).is_err() {
        return None;
    }
    let mut relative = PathBuf::from("src");
    if rest.is_empty() {
        relative.push("main.zp");
        return Some((package_name.to_string(), relative));
    }
    for (index, component) in rest.iter().enumerate() {
        let last = index + 1 == rest.len();
        let stem = if last {
            component.strip_suffix(".zp").unwrap_or(component)
        } else {
            component
        };
        if stem.is_empty()
            || stem.contains('.')
            || stem.contains(':')
            || !stem
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return None;
        }
        if last {
            relative.push(format!("{stem}.zp"));
        } else {
            relative.push(stem);
        }
    }
    Some((package_name.to_string(), relative))
}

fn resolve_in_packages_dir(
    project_dir: &Path,
    packages_dir: &Path,
    package_name: &str,
    module_relative: &Path,
) -> Option<PathBuf> {
    // The lockfile pin is authoritative: a different installed version
    // is never substituted for the locked one.
    let lock_path = if project_dir.join("zepa.lock").is_file() {
        project_dir.join("zepa.lock")
    } else {
        project_dir.join("zap.lock")
    };
    if let Ok(text) = fs::read_to_string(&lock_path) {
        if let Ok(locked) = parse_resolved_lockfile(&text) {
            if let Some(package) = locked.iter().find(|package| package.name == package_name) {
                validate_package_version_component(&package.version).ok()?;
                let package_dir =
                    packages_dir.join(format!("{}-{}", package_name, package.version));
                return real_file_under(&package_dir, module_relative);
            }
        }
    }
    let prefix = format!("{package_name}-");
    let mut installed = Vec::new();
    for entry in fs::read_dir(packages_dir).ok()? {
        let entry = entry.ok()?;
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if let Some(version) = file_name.strip_prefix(&prefix) {
            if validate_package_version_component(version).is_ok()
                && is_real_directory(&entry.path())
            {
                installed.push(entry.path());
            }
        }
    }
    if installed.len() != 1 {
        return None;
    }
    real_file_under(&installed[0], module_relative)
}

fn is_real_directory(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|metadata| metadata.file_type().is_dir())
        .unwrap_or(false)
}

/// `root.join(relative)` only when every component is a real directory
/// (never a symlink) and the final component is a real file, so a
/// planted symlink inside `.zepa/packages/` cannot redirect an import
/// outside the installed package.
fn real_file_under(root: &Path, relative: &Path) -> Option<PathBuf> {
    if !is_real_directory(root) {
        return None;
    }
    let components: Vec<_> = relative.components().collect();
    let mut current = root.to_path_buf();
    for (index, component) in components.iter().enumerate() {
        current.push(component.as_os_str());
        let metadata = fs::symlink_metadata(&current).ok()?;
        if index + 1 == components.len() {
            if !metadata.file_type().is_file() {
                return None;
            }
        } else if !metadata.file_type().is_dir() {
            return None;
        }
    }
    Some(current)
}

fn validate_package_version_component(version: &str) -> Result<(), String> {
    let valid = version
        .chars()
        .next()
        .map(|c| c.is_ascii_alphanumeric())
        .unwrap_or(false)
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'));
    if valid {
        Ok(())
    } else {
        Err(format!("invalid package version `{version}`"))
    }
}

// ---------------------------------------------------------------------------
// [permissions] manifest section
// ---------------------------------------------------------------------------

/// Filesystem capability declared in `[permissions]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilesystemPermission {
    #[default]
    None,
    Read,
    Write,
}

/// Capabilities a package declares in its manifest `[permissions]`
/// table (see SECURITY_VERSIONING.md). The default is no permissions:
/// `network = false`, `filesystem = "none"`, `process = false`,
/// `env = []`. Packages never escalate beyond the project's own
/// permission set; the declaration exists so `zepa add` can surface it
/// and publish can scan builtin usage against it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManifestPermissions {
    pub network: bool,
    pub filesystem: FilesystemPermission,
    pub process: bool,
    /// Named environment variables the package may read. The names stay
    /// in the manifest; the index only records the `env` capability.
    pub env: Vec<String>,
}

impl ManifestPermissions {
    /// Index/metadata string form. The closed set is exactly `env`,
    /// `network`, `filesystem:read`, `filesystem:write`, `process`
    /// (sub-batch A); zero permissions convert to `[]`, matching the
    /// official packages in the static registry index. Used by the
    /// `zepa add` permission prompt and publish metadata.
    pub fn to_index_permissions(&self) -> Vec<String> {
        let mut permissions = Vec::new();
        if !self.env.is_empty() {
            permissions.push("env".to_string());
        }
        if self.network {
            permissions.push("network".to_string());
        }
        match self.filesystem {
            FilesystemPermission::None => {}
            FilesystemPermission::Read => permissions.push("filesystem:read".to_string()),
            FilesystemPermission::Write => permissions.push("filesystem:write".to_string()),
        }
        if self.process {
            permissions.push("process".to_string());
        }
        permissions
    }

    pub fn is_empty(&self) -> bool {
        self.to_index_permissions().is_empty()
    }
}

/// Parse and validate the `[permissions]` table of a manifest. A
/// manifest without the section declares no permissions. Unknown keys
/// and unknown values are rejected with the known set named, so a typo
/// can never silently widen or drop a declared capability.
pub fn manifest_permissions(manifest: &str) -> Result<ManifestPermissions, String> {
    let mut permissions = ManifestPermissions::default();
    let mut in_permissions = false;
    let mut seen: HashSet<&str> = HashSet::new();
    for (index, raw_line) in manifest.lines().enumerate() {
        let line_number = index + 1;
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            if !line.ends_with(']') {
                return Err(format!(
                    "zepa.toml: unterminated section at line {line_number}"
                ));
            }
            in_permissions = line == "[permissions]";
            continue;
        }
        if !in_permissions {
            continue;
        }
        let Some((key, raw_value)) = line.split_once('=') else {
            return Err(format!(
                "zepa.toml: invalid permissions entry at line {line_number}"
            ));
        };
        let key = key.trim();
        let value = raw_value.trim();
        if !seen.insert(key) {
            return Err(format!(
                "zepa.toml: duplicate permissions key `{key}` at line {line_number}"
            ));
        }
        match key {
            "network" => {
                permissions.network = parse_permission_bool(key, value, line_number)?;
            }
            "process" => {
                permissions.process = parse_permission_bool(key, value, line_number)?;
            }
            "filesystem" => {
                permissions.filesystem = match parse_permission_string(key, value, line_number)? {
                    "none" => FilesystemPermission::None,
                    "read" => FilesystemPermission::Read,
                    "write" => FilesystemPermission::Write,
                    other => {
                        return Err(format!(
                            "zepa.toml: permissions filesystem must be \"none\", \"read\", or \"write\", got \"{other}\" at line {line_number}"
                        ));
                    }
                };
            }
            "env" => {
                permissions.env = parse_permission_env(value, line_number)?;
            }
            _ => {
                return Err(format!(
                    "zepa.toml: unknown permissions key `{key}` at line {line_number}; known keys are network, filesystem, process, env"
                ));
            }
        }
    }
    Ok(permissions)
}

fn parse_permission_bool(key: &str, value: &str, line_number: usize) -> Result<bool, String> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!(
            "zepa.toml: permissions {key} must be true or false, got `{value}` at line {line_number}"
        )),
    }
}

fn parse_permission_string<'a>(
    key: &str,
    value: &'a str,
    line_number: usize,
) -> Result<&'a str, String> {
    value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .ok_or_else(|| {
            format!(
                "zepa.toml: permissions {key} must be a quoted string, got `{value}` at line {line_number}"
            )
        })
}

fn parse_permission_env(value: &str, line_number: usize) -> Result<Vec<String>, String> {
    let body = value
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .ok_or_else(|| {
            format!(
                "zepa.toml: permissions env must be an array of variable names, got `{value}` at line {line_number}"
            )
        })?;
    let mut names = Vec::new();
    for item in body.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let name = parse_permission_string("env", item, line_number)?;
        let valid = name
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err(format!(
                "zepa.toml: permissions env entry `{name}` is not a valid environment variable name at line {line_number}"
            ));
        }
        if names.iter().any(|existing: &String| existing == name) {
            return Err(format!(
                "zepa.toml: duplicate permissions env entry `{name}` at line {line_number}"
            ));
        }
        names.push(name.to_string());
    }
    Ok(names)
}

/// Strip a `#` comment that is outside a quoted string, so the
/// documented form `network = true  # http builtins` parses.
fn strip_toml_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (index, character) in line.char_indices() {
        match character {
            '\\' if in_quotes && !escaped => escaped = true,
            '"' if !escaped => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..index],
            _ => escaped = false,
        }
    }
    line
}

// ---------------------------------------------------------------------------
// .pkg extraction (ustar, source only, no install scripts ever)
// ---------------------------------------------------------------------------

/// A `.pkg` is an uncompressed ustar archive (see the registry
/// `tools/pack.py`): entries sorted, mode 0644, every entry under one
/// top folder `<name>-<version>/`. Extraction verifies the SHA-256
/// against the lockfile/index checksum before parsing, validates the
/// whole archive in memory, and only then installs it atomically to
/// `.zepa/packages/<name>-<version>/` with the top folder stripped.
const MAX_PACKAGE_ARCHIVE_BYTES: usize = 16 * 1024 * 1024;
const MAX_PACKAGE_ENTRIES: usize = 1024;
const MAX_PACKAGE_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_PACKAGE_TOTAL_BYTES: u64 = 16 * 1024 * 1024;
const USTAR_BLOCK_BYTES: usize = 512;

pub(crate) fn extract_package_archive(
    project_dir: &Path,
    name: &str,
    version: &str,
    expected_checksum: &str,
    archive: &[u8],
) -> Result<PathBuf, String> {
    validate_package_name(name)?;
    validate_package_version_component(version)?;
    if expected_checksum.len() != 64
        || !expected_checksum
            .chars()
            .all(|character| character.is_ascii_hexdigit())
    {
        return Err(format!(
            "package {name} {version}: expected checksum is not a SHA-256 value"
        ));
    }
    if archive.len() > MAX_PACKAGE_ARCHIVE_BYTES {
        return Err(format!(
            "package {name} {version}: archive exceeds the {MAX_PACKAGE_ARCHIVE_BYTES} byte limit"
        ));
    }
    // Integrity first: nothing is parsed or written until the archive
    // bytes match the pinned checksum.
    let actual = sha256_hex(archive);
    if !actual.eq_ignore_ascii_case(expected_checksum) {
        return Err(format!(
            "package checksum mismatch for {name} {version}: expected {}, got {actual}",
            expected_checksum.to_ascii_lowercase()
        ));
    }
    let entries = parse_ustar_package(archive, name, version)?;
    install_extracted_package(project_dir, name, version, &entries)
}

/// One validated archive entry: path relative to the installed package
/// directory, and file bytes (`None` for a directory entry).
type PackageEntry = (PathBuf, Option<Vec<u8>>);

fn parse_ustar_package(
    archive: &[u8],
    name: &str,
    version: &str,
) -> Result<Vec<PackageEntry>, String> {
    let top = format!("{name}-{version}");
    if archive.is_empty() || archive.len() % USTAR_BLOCK_BYTES != 0 {
        return Err(format!(
            "package {name} {version}: archive is not a ustar file ({} bytes)",
            archive.len()
        ));
    }
    let mut entries: Vec<PackageEntry> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut file_paths: HashSet<PathBuf> = HashSet::new();
    let mut total_bytes: u64 = 0;
    let mut offset = 0usize;
    let mut saw_end = false;
    while offset + USTAR_BLOCK_BYTES <= archive.len() {
        let header = &archive[offset..offset + USTAR_BLOCK_BYTES];
        if header.iter().all(|byte| *byte == 0) {
            if archive[offset..].iter().any(|byte| *byte != 0) {
                return Err(format!(
                    "package {name} {version}: trailing data after the ustar end blocks"
                ));
            }
            saw_end = true;
            break;
        }
        if entries.len() >= MAX_PACKAGE_ENTRIES {
            return Err(format!(
                "package {name} {version}: archive has more than {MAX_PACKAGE_ENTRIES} entries"
            ));
        }
        verify_ustar_header_checksum(header, name, version)?;
        if &header[257..262] != b"ustar" {
            return Err(format!(
                "package {name} {version}: archive entry is not ustar format"
            ));
        }
        let entry_name = ustar_entry_name(header, name, version)?;
        let size = parse_ustar_octal(&header[124..136], name, version, "size")?;
        let mode = parse_ustar_octal(&header[100..108], name, version, "mode")?;
        if mode & 0o7000 != 0 {
            return Err(format!(
                "package {name} {version}: entry `{entry_name}` has setuid/setgid/sticky mode bits"
            ));
        }
        let is_dir = match header[156] {
            b'0' | 0 => false,
            b'5' => true,
            other => {
                return Err(format!(
                    "package {name} {version}: entry `{entry_name}` has unsupported type `{}`; only regular files and directories are allowed (no links, devices, or fifos)",
                    (other as char).escape_default()
                ));
            }
        };
        if !ustar_field_str(&header[157..257], name, version)?.is_empty() {
            return Err(format!(
                "package {name} {version}: entry `{entry_name}` carries a link target; links are not allowed"
            ));
        }
        if is_dir && size != 0 {
            return Err(format!(
                "package {name} {version}: directory entry `{entry_name}` has a non-zero size"
            ));
        }
        if size > MAX_PACKAGE_FILE_BYTES {
            return Err(format!(
                "package {name} {version}: entry `{entry_name}` exceeds the {MAX_PACKAGE_FILE_BYTES} byte per-file limit"
            ));
        }
        total_bytes = total_bytes
            .checked_add(size)
            .ok_or_else(|| format!("package {name} {version}: archive size overflow"))?;
        if total_bytes > MAX_PACKAGE_TOTAL_BYTES {
            return Err(format!(
                "package {name} {version}: archive exceeds the {MAX_PACKAGE_TOTAL_BYTES} byte total extracted limit"
            ));
        }
        let relative = package_entry_relative_path(&entry_name, &top, name, version)?;
        let data_start = offset + USTAR_BLOCK_BYTES;
        let padded = size
            .checked_add((USTAR_BLOCK_BYTES - 1) as u64)
            .map(|value| value / USTAR_BLOCK_BYTES as u64 * USTAR_BLOCK_BYTES as u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| format!("package {name} {version}: archive size overflow"))?;
        let data_end = data_start
            .checked_add(size as usize)
            .filter(|end| *end <= archive.len())
            .ok_or_else(|| {
                format!("package {name} {version}: archive is truncated at entry `{entry_name}`")
            })?;
        let next_offset = data_start
            .checked_add(padded)
            .filter(|end| *end <= archive.len())
            .ok_or_else(|| {
                format!("package {name} {version}: archive is truncated at entry `{entry_name}`")
            })?;
        match relative {
            // The top folder itself; only valid as a directory entry.
            None => {
                if !is_dir {
                    return Err(format!(
                        "package {name} {version}: entry `{entry_name}` is the top folder but not a directory"
                    ));
                }
            }
            Some(relative) => {
                if seen.contains(&relative) {
                    return Err(format!(
                        "package {name} {version}: duplicate entry `{entry_name}`"
                    ));
                }
                if relative
                    .ancestors()
                    .skip(1)
                    .any(|ancestor| file_paths.contains(ancestor))
                    || (!is_dir && seen.iter().any(|path| path.starts_with(&relative)))
                {
                    return Err(format!(
                        "package {name} {version}: entry `{entry_name}` conflicts with another entry as both file and directory"
                    ));
                }
                seen.insert(relative.clone());
                if is_dir {
                    entries.push((relative, None));
                } else {
                    file_paths.insert(relative.clone());
                    entries.push((relative, Some(archive[data_start..data_end].to_vec())));
                }
            }
        }
        offset = next_offset;
    }
    if !saw_end {
        return Err(format!(
            "package {name} {version}: archive is truncated (missing ustar end blocks)"
        ));
    }
    if entries.iter().all(|(_, data)| data.is_none()) {
        return Err(format!(
            "package {name} {version}: archive contains no files"
        ));
    }
    Ok(entries)
}

/// Validate one entry name and strip the required `<name>-<version>/`
/// top folder. Returns `None` for the top folder entry itself.
fn package_entry_relative_path(
    entry_name: &str,
    top: &str,
    name: &str,
    version: &str,
) -> Result<Option<PathBuf>, String> {
    if entry_name.is_empty()
        || entry_name.contains('\\')
        || entry_name.starts_with('/')
        || is_drive_prefixed(entry_name)
    {
        return Err(format!(
            "package {name} {version}: entry `{entry_name}` is not a safe relative path"
        ));
    }
    let trimmed = entry_name.strip_suffix('/').unwrap_or(entry_name);
    let mut components = trimmed.split('/');
    if components.next() != Some(top) {
        return Err(format!(
            "package {name} {version}: entry `{entry_name}` is outside the required top folder `{top}/`"
        ));
    }
    let mut relative = PathBuf::new();
    for component in components {
        if component.is_empty() || component == "." || component == ".." || component.contains(':')
        {
            return Err(format!(
                "package {name} {version}: entry `{entry_name}` contains an unsafe path component"
            ));
        }
        relative.push(component);
    }
    if relative.as_os_str().is_empty() {
        Ok(None)
    } else {
        Ok(Some(relative))
    }
}

fn ustar_entry_name(header: &[u8], name: &str, version: &str) -> Result<String, String> {
    let entry = ustar_field_str(&header[0..100], name, version)?;
    if entry.is_empty() {
        return Err(format!(
            "package {name} {version}: archive entry has an empty name"
        ));
    }
    let prefix = ustar_field_str(&header[345..500], name, version)?;
    if prefix.is_empty() {
        Ok(entry.to_string())
    } else {
        Ok(format!("{prefix}/{entry}"))
    }
}

fn ustar_field_str<'a>(field: &'a [u8], name: &str, version: &str) -> Result<&'a str, String> {
    let end = field
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(field.len());
    std::str::from_utf8(&field[..end])
        .map_err(|_| format!("package {name} {version}: archive entry name is not valid UTF-8"))
}

fn parse_ustar_octal(field: &[u8], name: &str, version: &str, what: &str) -> Result<u64, String> {
    if field.first().map(|byte| byte & 0x80 != 0).unwrap_or(false) {
        return Err(format!(
            "package {name} {version}: archive entry {what} uses base-256 encoding, which is not supported"
        ));
    }
    let mut value: u64 = 0;
    let mut saw_digit = false;
    for byte in field {
        match byte {
            0 | b' ' => {
                if saw_digit {
                    break;
                }
            }
            b'0'..=b'7' => {
                saw_digit = true;
                value = value
                    .checked_mul(8)
                    .and_then(|value| value.checked_add(u64::from(byte - b'0')))
                    .ok_or_else(|| {
                        format!("package {name} {version}: archive entry {what} overflows")
                    })?;
            }
            _ => {
                return Err(format!(
                    "package {name} {version}: archive entry {what} is not octal"
                ));
            }
        }
    }
    Ok(value)
}

fn verify_ustar_header_checksum(header: &[u8], name: &str, version: &str) -> Result<(), String> {
    let stored = parse_ustar_octal(&header[148..156], name, version, "checksum")?;
    let computed: u64 = header
        .iter()
        .enumerate()
        .map(|(index, byte)| {
            if (148..156).contains(&index) {
                u64::from(b' ')
            } else {
                u64::from(*byte)
            }
        })
        .sum();
    if stored != computed {
        return Err(format!(
            "package {name} {version}: archive entry header checksum mismatch"
        ));
    }
    Ok(())
}

/// Write validated entries to a temporary sibling directory and rename
/// it over `.zepa/packages/<name>-<version>/`, replacing any previous
/// install of that version. A failure leaves the previous install (or
/// its absence) untouched.
fn install_extracted_package(
    project_dir: &Path,
    name: &str,
    version: &str,
    entries: &[PackageEntry],
) -> Result<PathBuf, String> {
    let zepa_dir = project_dir.join(".zepa");
    ensure_real_directory(&zepa_dir)?;
    let packages_dir = zepa_dir.join("packages");
    ensure_real_directory(&packages_dir)?;
    let destination = packages_dir.join(format!("{name}-{version}"));
    let unique = unique_install_suffix();
    let temporary = packages_dir.join(format!(".tmp-{name}-{version}-{unique}"));
    let backup = packages_dir.join(format!(".old-{name}-{version}-{unique}"));
    let result = (|| {
        fs::create_dir(&temporary).map_err(|error| {
            format!("package {name} {version}: cannot create install directory: {error}")
        })?;
        for (relative, data) in entries {
            let target = temporary.join(relative);
            match data {
                None => fs::create_dir_all(&target).map_err(|error| {
                    format!(
                        "package {name} {version}: cannot create directory {}: {error}",
                        relative.display()
                    )
                })?,
                Some(bytes) => {
                    if let Some(parent) = target.parent() {
                        fs::create_dir_all(parent).map_err(|error| {
                            format!(
                                "package {name} {version}: cannot create directory {}: {error}",
                                relative.display()
                            )
                        })?;
                    }
                    // Mode bits from the archive are never applied:
                    // package sources are plain files, not executables.
                    fs::write(&target, bytes).map_err(|error| {
                        format!(
                            "package {name} {version}: cannot write {}: {error}",
                            relative.display()
                        )
                    })?;
                }
            }
        }
        let had_destination = fs::symlink_metadata(&destination).is_ok();
        if had_destination {
            fs::rename(&destination, &backup).map_err(|error| {
                format!("package {name} {version}: cannot replace previous install: {error}")
            })?;
        }
        match fs::rename(&temporary, &destination) {
            Ok(()) => {
                if had_destination {
                    remove_path_if_exists(&backup)?;
                }
                Ok(destination.clone())
            }
            Err(error) => {
                if had_destination {
                    let _ = fs::rename(&backup, &destination);
                }
                Err(format!(
                    "package {name} {version}: cannot commit install: {error}"
                ))
            }
        }
    })();
    if result.is_err() {
        let _ = remove_path_if_exists(&temporary);
    }
    result
}

/// Create `path` if absent; refuse to follow a symlink or use a
/// non-directory, so extraction cannot be redirected out of the
/// project through a planted `.zepa` link.
fn ensure_real_directory(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_dir() {
                Ok(())
            } else {
                Err(format!(
                    "package install path {} exists and is not a real directory",
                    path.display()
                ))
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => fs::create_dir(path)
            .map_err(|error| format!("cannot create {}: {error}", path.display())),
        Err(error) => Err(format!("cannot inspect {}: {error}", path.display())),
    }
}

fn remove_path_if_exists(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            let result = if metadata.file_type().is_dir() {
                fs::remove_dir_all(path)
            } else {
                fs::remove_file(path)
            };
            result.map_err(|error| format!("cannot remove {}: {error}", path.display()))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("cannot inspect {}: {error}", path.display())),
    }
}

fn unique_install_suffix() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

pub(crate) fn collect_test_files(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut visited = HashSet::new();
    collect_test_files_inner(dir, files, &mut visited)
}

fn collect_test_files_inner(
    dir: &Path,
    files: &mut Vec<PathBuf>,
    visited: &mut HashSet<PathBuf>,
) -> Result<(), String> {
    let canonical_dir = fs::canonicalize(dir)
        .map_err(|e| format!("cannot resolve test directory {}: {e}", dir.display()))?;
    if !visited.insert(canonical_dir) {
        return Ok(());
    }
    for entry in fs::read_dir(dir)
        .map_err(|e| format!("cannot read test directory {}: {e}", dir.display()))?
    {
        let path = entry
            .map_err(|e| format!("cannot inspect test directory {}: {e}", dir.display()))?
            .path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|e| format!("cannot inspect test path {}: {e}", path.display()))?;
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            collect_test_files_inner(&path, files, visited)?;
        } else if file_type.is_file()
            && path.extension().and_then(|x| x.to_str()) == Some("zp")
            && path
                .file_stem()
                .and_then(|x| x.to_str())
                .map(|x| x.ends_with("_test"))
                .unwrap_or(false)
        {
            files.push(path);
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TestOptions {
    pub(crate) filter: Option<String>,
    pub(crate) fail_fast: bool,
    pub(crate) json: bool,
}

struct TestResult {
    path: PathBuf,
    passed: bool,
    error: Option<String>,
}

fn json_escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn print_test_report(results: &[TestResult], skipped: usize, json: bool) {
    let passed = results.iter().filter(|result| result.passed).count();
    let failed = results.len() - passed;
    if json {
        let cases = results
            .iter()
            .map(|result| {
                let error = result
                    .error
                    .as_deref()
                    .map(|value| format!("\"{}\"", json_escape(value)))
                    .unwrap_or_else(|| "null".to_string());
                format!(
                    "{{\"path\":\"{}\",\"passed\":{},\"error\":{}}}",
                    json_escape(&result.path.display().to_string()),
                    result.passed,
                    error
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "{{\"passed\":{passed},\"failed\":{failed},\"skipped\":{skipped},\"tests\":[{cases}]}}"
        );
    } else {
        println!("test result: {passed} passed; {failed} failed; {skipped} skipped");
    }
}

fn test_module_base(path: &Path) -> PathBuf {
    let starting = path.parent().unwrap_or(Path::new("."));
    let mut current = if starting.as_os_str().is_empty() {
        Path::new(".")
    } else {
        starting
    };
    loop {
        if manifest_path(current).is_file() {
            return current.to_path_buf();
        }
        match current.parent() {
            Some(parent) if parent != current && !parent.as_os_str().is_empty() => current = parent,
            _ => return Path::new(".").to_path_buf(),
        }
    }
}

pub(crate) fn run_zepa_tests(dir: &Path, options: &TestOptions) -> Result<usize, String> {
    let mut files = Vec::new();
    collect_test_files(dir, &mut files)?;
    files.sort();
    let selected = files
        .into_iter()
        .filter(|path| {
            options
                .filter
                .as_deref()
                .map(|filter| path.display().to_string().contains(filter))
                .unwrap_or(true)
        })
        .collect::<Vec<_>>();
    if selected.is_empty() {
        return Err(match &options.filter {
            Some(filter) => format!(
                "no test files matched filter `{filter}` in {}",
                dir.display()
            ),
            None => format!("no *_test.zp files found in {}", dir.display()),
        });
    }

    let selected_count = selected.len();
    let mut results = Vec::new();
    for path in selected {
        let base = test_module_base(&path);
        let outcome = read_limited_text(&path, "test read").and_then(|source| run(&source, &base));
        match outcome {
            Ok(()) => {
                if !options.json {
                    println!("ok   {}", path.display());
                }
                results.push(TestResult {
                    path,
                    passed: true,
                    error: None,
                });
            }
            Err(error) => {
                if !options.json {
                    eprintln!("FAIL {}: {}", path.display(), error);
                }
                results.push(TestResult {
                    path,
                    passed: false,
                    error: Some(error),
                });
                if options.fail_fast {
                    break;
                }
            }
        }
    }

    let skipped = selected_count.saturating_sub(results.len());
    print_test_report(&results, skipped, options.json);
    let passed = results.iter().filter(|result| result.passed).count();
    if results.iter().any(|result| !result.passed) {
        Err(format!("{} test file(s) failed", results.len() - passed))
    } else {
        Ok(passed)
    }
}

pub(crate) fn run_conformance(dir: &Path) -> Result<(), String> {
    let manifest = dir.join("conformance/p0-01/matrix.tsv");
    if !manifest.exists() {
        return Err(format!(
            "conformance manifest not found: {}",
            manifest.display()
        ));
    }

    // Find native binary
    let native_bin = find_native_binary(dir)?;

    // Find legacy Python
    let legacy_python = find_legacy_python()?;

    let legacy_zepa = dir.join("legacy/zap.py");
    if !legacy_zepa.exists() {
        return Err(format!("legacy Zepa not found: {}", legacy_zepa.display()));
    }

    // Parse manifest
    let cases = parse_manifest(&manifest)?;

    let work_dir = std::env::temp_dir().join(format!("zepa-conformance-{}", std::process::id()));
    std::fs::create_dir_all(&work_dir).map_err(|e| format!("create work dir: {e}"))?;

    let mut failures = 0;

    for (case_id, policy, fixture) in cases {
        let source = dir.join("conformance/p0-01").join(&fixture);
        if !source.exists() {
            return Err(format!("missing fixture: {}", source.display()));
        }

        let native_out = work_dir.join(format!("{case_id}.native.out"));
        let native_err = work_dir.join(format!("{case_id}.native.err"));
        let legacy_out = work_dir.join(format!("{case_id}.legacy.out"));
        let legacy_err = work_dir.join(format!("{case_id}.legacy.err"));

        // Run native
        let native_status = run_engine(&native_bin, &source, &native_out, &native_err)?;
        // Run legacy
        let legacy_status = run_engine_python(
            &legacy_python,
            &legacy_zepa,
            &source,
            &legacy_out,
            &legacy_err,
        )?;

        let native_digest = normalize_and_hash(&native_out)?;
        let legacy_digest = normalize_and_hash(&legacy_out)?;

        let decision = match policy.as_str() {
            "common" => {
                if native_status == 0 && legacy_status == 0 && native_digest == legacy_digest {
                    "PASS"
                } else {
                    "FAIL"
                }
            }
            "native-only" => {
                if native_status == 0 && legacy_status != 0 {
                    "PASS"
                } else {
                    "FAIL"
                }
            }
            "rejected" => {
                if native_status != 0 && legacy_status != 0 {
                    "PASS"
                } else {
                    "FAIL"
                }
            }
            _ => {
                return Err(format!("unknown policy `{policy}` for {case_id}"));
            }
        };

        println!(
            "p0-01: {case_id} ({policy}) native={native_status} legacy={legacy_status} decision={decision}"
        );

        if decision != "PASS" {
            failures += 1;
            eprintln!("conformance: output drift or policy violation in {case_id}");
        }
    }

    let _ = std::fs::remove_dir_all(&work_dir);

    if failures > 0 {
        Err(format!("p0-01 conformance failed: {failures} case(s)"))
    } else {
        println!("p0-01 conformance passed");
        Ok(())
    }
}

fn find_native_binary(dir: &Path) -> Result<PathBuf, String> {
    let candidates = [
        dir.join("native/target/release/zepa"),
        dir.join("native/target/release/zepa.exe"),
        dir.join("native/target/debug/zepa"),
        dir.join("native/target/debug/zepa.exe"),
        dir.join("bin/zepa"),
        dir.join("bin/zepa.exe"),
        // Legacy pre-rename binary names, accepted as a fallback.
        dir.join("native/target/release/zap"),
        dir.join("native/target/release/zap.exe"),
        dir.join("native/target/debug/zap"),
        dir.join("native/target/debug/zap.exe"),
        dir.join("bin/zap"),
        dir.join("bin/zap.exe"),
    ];
    for candidate in &candidates {
        if candidate.exists() {
            return Ok(candidate.clone());
        }
    }
    Err("native binary not found; build native/Cargo.toml or set ZEPA_BIN (legacy ZAP_BIN is also read)".into())
}

fn find_legacy_python() -> Result<String, String> {
    if let Ok(python) = crate::env_compat::env_var("ZEPA_LEGACY_PYTHON") {
        if which(&python) {
            return Ok(python);
        }
    }
    for python in ["python3", "python"] {
        if which(python) {
            return Ok(python.into());
        }
    }
    Err("legacy Python interpreter not found (tried python3, python)".into())
}

fn which(cmd: &str) -> bool {
    let (cmd_name, args) = if cfg!(windows) {
        ("where", vec![cmd])
    } else {
        ("which", vec![cmd])
    };
    Command::new(cmd_name)
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn parse_manifest(manifest: &Path) -> Result<Vec<(String, String, String)>, String> {
    let content = std::fs::read_to_string(manifest).map_err(|e| format!("read manifest: {e}"))?;
    let mut cases = Vec::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() != 3 {
            return Err(format!("invalid manifest line: {line}"));
        }
        cases.push((parts[0].into(), parts[1].into(), parts[2].into()));
    }
    Ok(cases)
}

fn run_engine(native_bin: &Path, source: &Path, out: &Path, err: &Path) -> Result<i32, String> {
    let mut cmd = Command::new(native_bin);
    cmd.arg("run").arg(source);
    let output = cmd
        .stdout(std::fs::File::create(out).map_err(|e| format!("create out: {e}"))?)
        .stderr(std::fs::File::create(err).map_err(|e| format!("create err: {e}"))?)
        .status()
        .map_err(|e| format!("run native: {e}"))?;
    Ok(output.code().unwrap_or(-1))
}

fn run_engine_python(
    python: &str,
    zepa: &Path,
    source: &Path,
    out: &Path,
    err: &Path,
) -> Result<i32, String> {
    let mut cmd = Command::new(python);
    cmd.arg(zepa).arg("run").arg(source);
    let output = cmd
        .stdout(std::fs::File::create(out).map_err(|e| format!("create out: {e}"))?)
        .stderr(std::fs::File::create(err).map_err(|e| format!("create err: {e}"))?)
        .status()
        .map_err(|e| format!("run legacy: {e}"))?;
    Ok(output.code().unwrap_or(-1))
}

fn normalize_and_hash(path: &Path) -> Result<String, String> {
    let content = std::fs::read_to_string(path).map_err(|e| format!("read: {e}"))?;
    let normalized: String = content
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let hash = sha256_hex(normalized.as_bytes());
    Ok(hash)
}

fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

// ---------------------------------------------------------------------------
// Community package commands (step 3, sub-batch C): add / remove / clean /
// publish --dry-run. These build on sub-batch A (registry metadata:
// `crate::registry::DEFAULT_REGISTRY_INDEX` plus `description` /
// `permissions` / `official` on `RegistryPackage` (`description` is
// `Option<String>`), with the default origin
// trusted) and sub-batch B (`.pkg` extraction inside `install_dependencies`
// and the `[permissions]` manifest section). Apply A, then B, then C.
// ---------------------------------------------------------------------------

/// Structured error for package commands so the CLI can emit a JSON
/// envelope carrying near-match suggestions / declared permissions.
#[derive(Debug)]
pub(crate) struct PackageCommandError {
    pub message: String,
    pub suggestions: Vec<String>,
    pub permissions: Vec<String>,
}

impl PackageCommandError {
    fn message(message: String) -> Self {
        Self {
            message,
            suggestions: Vec::new(),
            permissions: Vec::new(),
        }
    }
}

impl From<String> for PackageCommandError {
    fn from(message: String) -> Self {
        Self::message(message)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ResolvedPackageSummary {
    pub name: String,
    pub version: String,
    pub checksum: String,
    pub description: String,
    pub official: bool,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct AddResolution {
    pub name: String,
    pub requirement: String,
    pub version: String,
    pub checksum: String,
    pub description: String,
    pub official: bool,
    /// Permissions declared by the added package itself.
    pub package_permissions: Vec<String>,
    /// Union of permissions across the whole resolved graph (the added
    /// package plus its transitive dependencies). This is what the
    /// confirmation prompt gates on.
    pub permissions: Vec<String>,
    pub resolved: Vec<ResolvedPackageSummary>,
    pub index_source: String,
}

#[derive(Debug)]
pub(crate) struct AddOutcome {
    pub resolution: AddResolution,
    pub installed: bool,
    pub install_message: Option<String>,
}

#[derive(Debug)]
pub(crate) struct RemoveOutcome {
    pub name: String,
    pub pruned_cache: usize,
    pub removed_extracted: bool,
    pub remaining: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct CleanOutcome {
    pub removed: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct PublishFile {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug)]
pub(crate) struct PublishOutcome {
    pub name: String,
    pub version: String,
    pub description: String,
    pub license: String,
    pub repository: String,
    pub keywords: Vec<String>,
    pub dependencies: BTreeMap<String, String>,
    pub permissions: Vec<String>,
    pub checksum: String,
    pub artifact: String,
    pub artifact_path: PathBuf,
    pub source: String,
    pub zepa: String,
    pub files: Vec<PublishFile>,
    pub index_checked: bool,
    pub index_source: String,
}

/// Registry index source for community commands, delegating to
/// sub-batch A: explicit `--registry` wins, then `ZEPA_REGISTRY_INDEX`,
/// then `DEFAULT_REGISTRY_INDEX`. Note the existing lock/install path
/// (`resolve_registry_dependencies`) still reads only
/// `ZEPA_REGISTRY_INDEX`, so `add`/`remove` export the chosen source
/// into that variable for this process before re-locking/installing.
pub(crate) fn registry_index_source(registry: Option<&str>) -> String {
    crate::registry::registry_index_source(registry)
}

/// Fetch and parse a registry index from a local file path, `file://`
/// URL, or HTTP(S) URL. Remote indexes must come from a trusted origin
/// (sub-batch A trusts the default registry origin).
pub(crate) fn fetch_registry_index(source: &str) -> Result<Vec<RegistryPackage>, String> {
    if Path::new(source).is_file() {
        return read_index(Path::new(source));
    }
    if source.starts_with("http://") || source.starts_with("https://") {
        crate::registry::load_effective_trusted_registry_policy()?.require_trusted(source)?;
    }
    let credentials = load_registry_credentials()?;
    read_index_source_with_credentials(source, &credentials)
}

/// Levenshtein edit distance over chars (pure; used for near matches).
pub(crate) fn edit_distance(left: &str, right: &str) -> usize {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    let mut current = vec![0usize; right.len() + 1];
    for (i, left_char) in left.iter().enumerate() {
        current[0] = i + 1;
        for (j, right_char) in right.iter().enumerate() {
            let substitution = previous[j] + usize::from(left_char != right_char);
            current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[right.len()]
}

/// Near-match package names from the index for an unknown name: edit
/// distance within a length-scaled threshold, or a prefix/substring
/// relation. Sorted by (distance, name), capped at five.
pub(crate) fn near_match_suggestions(name: &str, index: &[RegistryPackage]) -> Vec<String> {
    let threshold = (name.chars().count() / 3).max(2);
    let mut names: Vec<&str> = index.iter().map(|package| package.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    let mut scored: Vec<(usize, &str)> = names
        .into_iter()
        .filter_map(|candidate| {
            let distance = edit_distance(name, candidate);
            let related = candidate.starts_with(name)
                || name.starts_with(candidate)
                || candidate.contains(name);
            if distance <= threshold || related {
                Some((distance, candidate))
            } else {
                None
            }
        })
        .collect();
    scored.sort();
    scored
        .into_iter()
        .take(5)
        .map(|(_, candidate)| candidate.to_string())
        .collect()
}

fn version_sort_key(version: &str) -> (u64, u64, u64, String) {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut parts = core.split('.').map(|part| part.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        version.to_string(),
    )
}

/// Highest non-yanked version of `name` in the index, if any.
pub(crate) fn latest_registry_version(index: &[RegistryPackage], name: &str) -> Option<String> {
    index
        .iter()
        .filter(|package| package.name == name && !package.yanked)
        .max_by_key(|package| version_sort_key(&package.version))
        .map(|package| package.version.clone())
}

/// Resolve `zepa add <name>[@<req>]` against the default/env registry
/// index without writing anything. The default requirement is
/// `^<latest>`; `@latest` means the same. Fails before any manifest
/// edit when the dependency already exists, the name is unknown (with
/// near-match suggestions), or the requirement cannot be satisfied.
pub(crate) fn resolve_add_package(
    dir: &Path,
    name: &str,
    requested: Option<&str>,
    registry: Option<&str>,
) -> Result<AddResolution, PackageCommandError> {
    validate_package_name(name)
        .map_err(|_| PackageCommandError::message(format!("invalid dependency name `{name}`")))?;
    let manifest = read_limited_text(&manifest_path(dir), "manifest read")
        .map_err(PackageCommandError::message)?;
    if parse_dependencies(&manifest)
        .map_err(PackageCommandError::message)?
        .contains_key(name)
    {
        return Err(PackageCommandError::message(format!(
            "dependency already exists: `{name}`"
        )));
    }
    let index_source = registry_index_source(registry);
    let index = fetch_registry_index(&index_source).map_err(|error| {
        PackageCommandError::message(format!(
            "cannot read registry index {index_source}: {error}"
        ))
    })?;
    if !index.iter().any(|package| package.name == name) {
        let suggestions = near_match_suggestions(name, &index);
        let hint = if suggestions.is_empty() {
            String::new()
        } else {
            format!("; did you mean: {}?", suggestions.join(", "))
        };
        return Err(PackageCommandError {
            message: format!("package not found in registry index: `{name}`{hint}"),
            suggestions,
            permissions: Vec::new(),
        });
    }
    let requirement = match requested {
        Some(req) if !req.trim().is_empty() && req.trim() != "latest" => req.trim().to_string(),
        _ => {
            let latest = latest_registry_version(&index, name).ok_or_else(|| {
                PackageCommandError::message(format!(
                    "all registry releases of `{name}` are yanked"
                ))
            })?;
            format!("^{latest}")
        }
    };
    if requirement.contains('"') || requirement.contains('\n') {
        return Err(PackageCommandError::message(
            "dependency requirement must be a non-empty single-line value".to_string(),
        ));
    }
    let mut roots = BTreeMap::new();
    roots.insert(name.to_string(), requirement.clone());
    let resolved = resolve_dependency_graph(&index, &roots).map_err(|error| {
        let mut versions: Vec<&str> = index
            .iter()
            .filter(|package| package.name == name && !package.yanked)
            .map(|package| package.version.as_str())
            .collect();
        versions.sort_unstable();
        versions.dedup();
        PackageCommandError::message(format!(
            "{error} (available versions of `{name}`: {})",
            versions.join(", ")
        ))
    })?;
    let candidate = resolved
        .iter()
        .find(|package| package.name == name)
        .ok_or_else(|| {
            PackageCommandError::message(format!("registry resolution did not include `{name}`"))
        })?;
    let mut permission_set = std::collections::BTreeSet::new();
    for package in &resolved {
        permission_set.extend(package.permissions.iter().cloned());
    }
    Ok(AddResolution {
        name: name.to_string(),
        requirement,
        version: candidate.version.clone(),
        checksum: candidate.checksum.clone(),
        description: candidate.description.clone().unwrap_or_default(),
        official: candidate.official,
        package_permissions: candidate.permissions.clone(),
        permissions: permission_set.into_iter().collect(),
        resolved: resolved
            .iter()
            .map(|package| ResolvedPackageSummary {
                name: package.name.clone(),
                version: package.version.clone(),
                checksum: package.checksum.clone(),
                description: package.description.clone().unwrap_or_default(),
                official: package.official,
                permissions: package.permissions.clone(),
            })
            .collect(),
        index_source,
    })
}

struct FileSnapshot {
    path: PathBuf,
    content: Option<Vec<u8>>,
}

fn snapshot_project_files(dir: &Path) -> Vec<FileSnapshot> {
    [
        manifest_path(dir),
        dir.join("zepa.lock"),
        dir.join("zap.lock"),
    ]
    .into_iter()
    .map(|path| {
        let content = fs::read(&path).ok();
        FileSnapshot { path, content }
    })
    .collect()
}

fn restore_project_files(snapshots: &[FileSnapshot]) {
    for snapshot in snapshots {
        match &snapshot.content {
            Some(content) => {
                let _ = fs::write(&snapshot.path, content);
            }
            None => {
                let _ = fs::remove_file(&snapshot.path);
            }
        }
    }
}

/// Write the manifest entry for a resolved `add`, then (unless
/// `no_install`) re-lock and install in the same step so the package is
/// actually fetched and extracted. The lock/install steps resolve
/// against the same index the candidate came from: it is exported as
/// `ZEPA_REGISTRY_INDEX` for this process when it came from the default
/// registry, because `write_lockfile` otherwise pins nothing without an
/// index. On any failure the manifest and lockfile are restored.
pub(crate) fn add_resolved_package(
    dir: &Path,
    resolution: AddResolution,
    no_install: bool,
) -> Result<AddOutcome, String> {
    let snapshots = snapshot_project_files(dir);
    let attempt = (|| -> Result<Option<String>, String> {
        add_dependency(dir, &resolution.name, &resolution.requirement)?;
        if no_install {
            return Ok(None);
        }
        std::env::set_var("ZEPA_REGISTRY_INDEX", &resolution.index_source);
        write_lockfile(dir)?;
        Ok(Some(install_dependencies(dir)?))
    })();
    match attempt {
        Ok(install_message) => Ok(AddOutcome {
            installed: !no_install,
            install_message,
            resolution,
        }),
        Err(error) => {
            restore_project_files(&snapshots);
            Err(error)
        }
    }
}

/// Pure manifest edit for `zepa remove`: drop the `name` entry from
/// `[dependencies]`, preserving every other line. Errors when the
/// section or the entry is absent.
pub(crate) fn remove_dependency_from_manifest(
    manifest: &str,
    name: &str,
) -> Result<String, String> {
    let mut in_dependencies = false;
    let mut removed = false;
    let mut kept: Vec<&str> = Vec::new();
    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') {
            in_dependencies = line == "[dependencies]";
            kept.push(raw_line);
            continue;
        }
        if in_dependencies && !line.is_empty() && !line.starts_with('#') {
            if let Some((key, _)) = line.split_once('=') {
                if key.trim() == name {
                    removed = true;
                    continue;
                }
            }
        }
        kept.push(raw_line);
    }
    if !removed {
        return Err(format!("dependency not found in manifest: `{name}`"));
    }
    let mut updated = kept.join("\n");
    updated.push('\n');
    Ok(updated)
}

/// `zepa remove <name>`: remove from the manifest, re-lock (against the
/// default/env index when registry dependencies remain), then prune
/// cache entries and the extracted package directory that are no
/// longer referenced. Manifest/lockfile are restored if re-locking
/// fails; pruning happens only after a successful re-lock.
pub(crate) fn remove_dependency(
    dir: &Path,
    name: &str,
    registry: Option<&str>,
) -> Result<RemoveOutcome, String> {
    validate_package_name(name).map_err(|_| format!("invalid dependency name `{name}`"))?;
    let path = manifest_path(dir);
    let manifest = read_limited_text(&path, "manifest read")?;
    let updated = remove_dependency_from_manifest(&manifest, name)?;
    let remaining_dependencies = parse_dependencies(&updated)?;
    let remaining: Vec<String> = remaining_dependencies.keys().cloned().collect();
    let has_registry_dependencies = remaining_dependencies
        .values()
        .any(|spec| matches!(spec, DependencySpec::Requirement(_)));
    // Sub-batch B extracts to `.zepa/packages/<name>-<version>/`; remember
    // the locked version so the extracted tree can be removed below.
    let previously_locked_version = registry_packages_from_lockfile(dir)
        .unwrap_or_default()
        .into_iter()
        .find(|package| package.name == name)
        .map(|package| package.version);
    let snapshots = snapshot_project_files(dir);
    let relock = (|| -> Result<(), String> {
        fs::write(&path, &updated).map_err(|e| format!("zepa.toml: cannot write manifest: {e}"))?;
        if has_registry_dependencies {
            std::env::set_var("ZEPA_REGISTRY_INDEX", registry_index_source(registry));
        }
        write_lockfile(dir)?;
        Ok(())
    })();
    if let Err(error) = relock {
        restore_project_files(&snapshots);
        return Err(error);
    }
    let referenced = registry_packages_from_lockfile(dir)?;
    let pruned_cache = crate::registry::prune_cache(&project_cache_root(dir), &referenced)
        .map_err(|error| {
            format!("removed `{name}` and re-locked, but cache pruning failed: {error}")
        })?;
    let mut removed_extracted = false;
    if !referenced.iter().any(|package| package.name == name) {
        let mut extracted_names = vec![name.to_string()];
        if let Some(version) = &previously_locked_version {
            extracted_names.push(format!("{name}-{version}"));
        }
        for base in [".zepa/packages", ".zap/packages"] {
            if fs::symlink_metadata(dir.join(base.split('/').next().unwrap_or(base)))
                .map(|metadata| metadata.file_type().is_symlink())
                .unwrap_or(false)
            {
                continue;
            }
            for extracted_name in &extracted_names {
                let target = dir.join(base).join(extracted_name);
                match fs::symlink_metadata(&target) {
                    Ok(metadata) if metadata.file_type().is_symlink() => {
                        fs::remove_file(&target)
                            .map_err(|e| format!("cannot remove {}: {e}", target.display()))?;
                        removed_extracted = true;
                    }
                    Ok(metadata) if metadata.is_dir() => {
                        fs::remove_dir_all(&target)
                            .map_err(|e| format!("cannot remove {}: {e}", target.display()))?;
                        removed_extracted = true;
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(RemoveOutcome {
        name: name.to_string(),
        pruned_cache,
        removed_extracted,
        remaining,
    })
}

/// Pure guard for `zepa clean`: refuse the filesystem root and the
/// user's home directory. Inputs are canonicalized paths.
pub(crate) fn validate_clean_target(
    canonical_dir: &Path,
    canonical_home: Option<&Path>,
) -> Result<(), String> {
    if canonical_dir.parent().is_none() {
        return Err(format!(
            "refusing to clean the filesystem root: {}",
            canonical_dir.display()
        ));
    }
    if let Some(home) = canonical_home {
        if canonical_dir == home {
            return Err(format!(
                "refusing to clean the home directory: {}",
                canonical_dir.display()
            ));
        }
    }
    Ok(())
}

/// `zepa clean`: remove extracted packages and cache/build state
/// (`.zepa/packages`, `.zepa/cache`, `.zepa/build`, `.zepa/tmp` and the
/// legacy `.zap/...` equivalents) inside the project only. Requires a
/// manifest, refuses root/home, refuses a symlinked `.zepa`/`.zap`
/// parent (which would escape the project), and never touches an
/// external `ZEPA_CACHE_DIR`.
pub(crate) fn clean_project(dir: &Path) -> Result<CleanOutcome, String> {
    let canonical = fs::canonicalize(dir)
        .map_err(|e| format!("cannot resolve project directory {}: {e}", dir.display()))?;
    if !canonical.is_dir() {
        return Err(format!("not a directory: {}", dir.display()));
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .and_then(|home| fs::canonicalize(home).ok());
    validate_clean_target(&canonical, home.as_deref())?;
    if !manifest_path(&canonical).is_file() {
        return Err(format!(
            "not a Zepa project (no zepa.toml): {}",
            canonical.display()
        ));
    }
    // Preflight: a symlinked state parent would let removal escape the
    // project, so refuse before deleting anything.
    for parent_name in [".zepa", ".zap"] {
        let parent = canonical.join(parent_name);
        if let Ok(metadata) = fs::symlink_metadata(&parent) {
            if metadata.file_type().is_symlink() {
                return Err(format!(
                    "refusing to clean through symlinked {}: {}",
                    parent_name,
                    parent.display()
                ));
            }
        }
    }
    let mut removed = Vec::new();
    for relative in [
        ".zepa/packages",
        ".zepa/cache",
        ".zepa/build",
        ".zepa/tmp",
        ".zap/packages",
        ".zap/cache",
        ".zap/build",
        ".zap/tmp",
    ] {
        let target = canonical.join(relative);
        match fs::symlink_metadata(&target) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                fs::remove_file(&target)
                    .map_err(|e| format!("cannot remove {}: {e}", target.display()))?;
                removed.push(relative.to_string());
            }
            Ok(_) => {
                fs::remove_dir_all(&target)
                    .map_err(|e| format!("cannot remove {}: {e}", target.display()))?;
                removed.push(relative.to_string());
            }
            Err(_) => {}
        }
    }
    for parent_name in [".zepa", ".zap"] {
        let parent = canonical.join(parent_name);
        if parent.is_dir()
            && fs::read_dir(&parent)
                .map(|mut entries| entries.next().is_none())
                .unwrap_or(false)
            && fs::remove_dir(&parent).is_ok()
        {
            removed.push(parent_name.to_string());
        }
    }
    Ok(CleanOutcome { removed })
}

fn section_field(manifest: &str, section: &str, key: &str) -> Option<String> {
    let mut in_section = false;
    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') {
            in_section = line == format!("[{section}]");
            continue;
        }
        if !in_section || line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((candidate, value)) = line.split_once('=') {
            if candidate.trim() == key {
                let value = value.trim();
                let unquoted = value
                    .strip_prefix('"')
                    .and_then(|rest| rest.strip_suffix('"'))
                    .unwrap_or(value);
                return Some(unquoted.to_string());
            }
        }
    }
    None
}

fn parse_string_array(value: &str, context: &str) -> Result<Vec<String>, String> {
    let body = value
        .trim()
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .ok_or_else(|| format!("{context} must be an array of strings"))?;
    let mut items = Vec::new();
    for item in body.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let unquoted = item
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .ok_or_else(|| format!("{context} entries must be quoted strings"))?;
        items.push(unquoted.to_string());
    }
    Ok(items)
}

/// Parse the `[permissions]` manifest table (sub-batch B format:
/// `network` bool, `filesystem` `"none"|"read"|"write"`, `process`
/// bool, `env = ["NAME", ...]`) into index permission strings:
/// `network`, `filesystem:read`, `filesystem:write`, `process`, and
/// `env` (the index permission set is closed; the declared variable
/// names stay in the manifest). The section must be present for
/// publishing; an empty
/// section declares zero permissions.
pub(crate) fn parse_permissions_section(manifest: &str) -> Result<Vec<String>, String> {
    if !manifest.lines().any(|line| line.trim() == "[permissions]") {
        return Err(
            "zepa.toml: missing [permissions] section; declare permissions explicitly (an empty [permissions] section means none)"
                .to_string(),
        );
    }
    // Sub-batch B owns the table grammar and the conversion to the
    // closed index permission set.
    Ok(manifest_permissions(manifest)?.to_index_permissions())
}

/// Publish name policy (stricter than the registry's identity check):
/// lowercase ASCII, starts with a letter, then letters/digits/`-`/`_`,
/// no trailing separator, at most 64 chars, not a reserved name.
pub(crate) fn validate_publish_name(name: &str) -> Result<(), String> {
    const RESERVED: [&str; 5] = ["zepa", "zap", "std", "core", "registry"];
    if RESERVED.contains(&name) {
        return Err(format!("package name `{name}` is reserved"));
    }
    let mut chars = name.chars();
    let valid = name.len() >= 2
        && name.len() <= 64
        && chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && !name.ends_with(['-', '_']);
    if !valid {
        return Err(format!(
            "invalid package name `{name}`: publish names are 2-64 chars, lowercase ASCII letters/digits/-/_ , starting with a letter and not ending with a separator"
        ));
    }
    Ok(())
}

/// Strict semver for publishing: `MAJOR.MINOR.PATCH` with no leading
/// zeros, plus optional `-prerelease` / `+build` identifiers.
pub(crate) fn validate_publish_version(version: &str) -> Result<(), String> {
    let invalid = || {
        format!(
            "invalid version `{version}`: publish versions must be strict semver MAJOR.MINOR.PATCH"
        )
    };
    if version.len() > 64 || version.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(invalid());
    }
    let (core, suffix) = match version.split_once(['-', '+']) {
        Some((core, suffix)) => (core, Some(suffix)),
        None => (version, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty()
                || !part.bytes().all(|byte| byte.is_ascii_digit())
                || (part.len() > 1 && part.starts_with('0'))
        })
    {
        return Err(invalid());
    }
    if let Some(suffix) = suffix {
        // Re-join a possible `+build` after `-prerelease` for checking.
        let identifiers: Vec<&str> = suffix.split(['.', '+']).collect();
        if identifiers.iter().any(|identifier| {
            identifier.is_empty()
                || !identifier
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
        }) {
            return Err(invalid());
        }
    }
    Ok(())
}

/// License must be a recognised SPDX identifier (the registry records
/// it verbatim and consumers gate on it).
pub(crate) fn validate_publish_license(license: &str) -> Result<(), String> {
    const ALLOWED: [&str; 20] = [
        "MIT",
        "MIT-0",
        "Apache-2.0",
        "BSD-2-Clause",
        "BSD-3-Clause",
        "ISC",
        "MPL-2.0",
        "GPL-2.0-only",
        "GPL-3.0-only",
        "LGPL-2.1-only",
        "LGPL-3.0-only",
        "AGPL-3.0-only",
        "Unlicense",
        "CC0-1.0",
        "Zlib",
        "BSL-1.0",
        "EPL-2.0",
        "EUPL-1.2",
        "Artistic-2.0",
        "0BSD",
    ];
    if ALLOWED.contains(&license) {
        Ok(())
    } else {
        Err(format!(
            "unsupported license `{license}`: use an SPDX identifier such as MIT or Apache-2.0"
        ))
    }
}

/// Fixed publish file set, mirroring `tools/pack.py` in the registry
/// repo. Present files are packed; `zepa.toml`, `src/main.zp`, and
/// `LICENSE` are required.
pub(crate) const PUBLISH_FILES: [&str; 6] = [
    "LICENSE",
    "README.md",
    "README_MM.md",
    "src/main.zp",
    "tests/main_test.zp",
    "zepa.toml",
];

fn ustar_header(name: &str, size: usize) -> Result<[u8; 512], String> {
    if name.len() > 100 {
        return Err(format!(
            "package entry path exceeds the ustar 100-byte name limit: {name}"
        ));
    }
    let mut header = [0u8; 512];
    header[..name.len()].copy_from_slice(name.as_bytes());
    let write_octal = |header: &mut [u8; 512], offset: usize, width: usize, value: u64| {
        // Python tarfile numeric fields: zero-padded octal, NUL-ended.
        let text = format!("{:0width$o}", value, width = width - 1);
        header[offset..offset + width - 1].copy_from_slice(text.as_bytes());
        header[offset + width - 1] = 0;
    };
    write_octal(&mut header, 100, 8, 0o644); // mode
    write_octal(&mut header, 108, 8, 0); // uid
    write_octal(&mut header, 116, 8, 0); // gid
    write_octal(&mut header, 124, 12, size as u64);
    write_octal(&mut header, 136, 12, 0); // mtime
    header[148..156].copy_from_slice(b"        ");
    header[156] = b'0'; // regular file
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    // uname/gname/devmajor/devminor/prefix stay zeroed, as in pack.py.
    let checksum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
    let text = format!("{checksum:06o}");
    header[148..154].copy_from_slice(text.as_bytes());
    header[154] = 0;
    header[155] = b' ';
    Ok(header)
}

/// Deterministic `.pkg` bytes: uncompressed ustar, entries sorted by
/// path, all under `<name>-<version>/`, mtime/uid/gid zero, uname/gname
/// empty, mode 0644, padded to a 10240-byte record exactly like Python
/// `tarfile` (USTAR_FORMAT) in `tools/pack.py`, so the SHA-256 matches
/// pack.py for the same inputs.
pub(crate) fn build_pkg(
    name: &str,
    version: &str,
    files: &[(String, Vec<u8>)],
) -> Result<Vec<u8>, String> {
    let mut sorted: Vec<&(String, Vec<u8>)> = files.iter().collect();
    sorted.sort_by(|left, right| left.0.cmp(&right.0));
    let mut output = Vec::new();
    for (relative, data) in sorted {
        let entry = format!("{name}-{version}/{relative}");
        output.extend_from_slice(&ustar_header(&entry, data.len())?);
        output.extend_from_slice(data);
        let padding = (512 - data.len() % 512) % 512;
        output.resize(output.len() + padding, 0);
    }
    // Two zero blocks end the archive; tarfile then pads to its
    // 10240-byte record size.
    output.resize(output.len() + 1024, 0);
    let record_padding = (10240 - output.len() % 10240) % 10240;
    output.resize(output.len() + record_padding, 0);
    Ok(output)
}

/// `zepa publish --dry-run`: validate the manifest (completeness,
/// semver, name policy, license, `[permissions]` present), pack the
/// deterministic `.pkg` next to the manifest, refuse a version already
/// in the registry index when the index is reachable, and return the
/// metadata for the registry PR payload. Nothing is uploaded.
pub(crate) fn publish_dry_run(
    dir: &Path,
    registry: Option<&str>,
) -> Result<PublishOutcome, String> {
    let manifest_file = dir.join("zepa.toml");
    if !manifest_file.is_file() {
        return Err(format!(
            "publish requires zepa.toml in {} (rename a legacy zap.toml first)",
            dir.display()
        ));
    }
    let manifest = read_limited_text(&manifest_file, "manifest read")?;
    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            let section = line.trim_start_matches('[').trim_end_matches(']');
            match section {
                "package" | "dependencies" | "permissions" | "module" => {}
                "web" | "frontend" | "database" => {
                    return Err(format!(
                        "publish supports library packages only; [{section}] projects cannot be published as .pkg"
                    ));
                }
                other => return Err(format!("zepa.toml: unknown section `[{other}]`")),
            }
        }
    }
    let required = |key: &str| -> Result<String, String> {
        section_field(&manifest, "package", key)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| format!("zepa.toml: [package] `{key}` is required for publishing"))
    };
    let name = required("name")?;
    validate_publish_name(&name)?;
    let version = required("version")?;
    validate_publish_version(&version)?;
    let description = required("description")?;
    if description.len() > 512 {
        return Err("zepa.toml: [package] `description` exceeds 512 characters".to_string());
    }
    let license = required("license")?;
    validate_publish_license(&license)?;
    let repository = required("repository")?;
    if !(repository.starts_with("https://") || repository.starts_with("http://"))
        || repository.chars().any(char::is_whitespace)
    {
        return Err("zepa.toml: [package] `repository` must be an http(s) URL".to_string());
    }
    if let Some(main) = section_field(&manifest, "package", "main") {
        if main != "src/main.zp" {
            return Err(format!(
                "zepa.toml: [package] `main` must be \"src/main.zp\" for publishing, found \"{main}\""
            ));
        }
    }
    let keywords = match section_field(&manifest, "package", "keywords") {
        Some(raw) => parse_string_array(&raw, "zepa.toml: [package] `keywords`")?,
        None => Vec::new(),
    };
    let zepa = section_field(&manifest, "package", "zepa")
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| ">=2.12.0".to_string());
    let permissions = parse_permissions_section(&manifest)?;
    let mut dependencies = BTreeMap::new();
    for (dependency, spec) in parse_dependencies(&manifest)? {
        match spec {
            DependencySpec::Requirement(requirement) => {
                dependencies.insert(dependency, requirement);
            }
            DependencySpec::LocalPath(_) => {
                return Err(format!(
                    "cannot publish with local path dependency `{dependency}`; publish it and depend on the registry version"
                ));
            }
        }
    }
    let mut packed: Vec<(String, Vec<u8>)> = Vec::new();
    let mut files = Vec::new();
    let mut total_bytes: u64 = 0;
    for relative in PUBLISH_FILES {
        let path = dir.join(relative);
        let required_file = matches!(relative, "zepa.toml" | "src/main.zp" | "LICENSE");
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(format!(
                    "publish file must not be a symlink: {}",
                    path.display()
                ));
            }
            Ok(metadata) if metadata.is_file() => {
                if metadata.len() > crate::MAX_FILE_BYTES {
                    return Err(format!(
                        "publish file exceeds the {} byte limit: {}",
                        crate::MAX_FILE_BYTES,
                        path.display()
                    ));
                }
                total_bytes += metadata.len();
                if total_bytes > 16 * 1024 * 1024 {
                    return Err("publish package exceeds the 16 MiB total size limit".to_string());
                }
                let data =
                    fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
                files.push(PublishFile {
                    path: relative.to_string(),
                    sha256: sha256_hex(&data),
                    size: data.len() as u64,
                });
                packed.push((relative.to_string(), data));
            }
            _ if required_file => {
                return Err(format!("publish requires {relative} in {}", dir.display()));
            }
            _ => {}
        }
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    let pkg = build_pkg(&name, &version, &packed)?;
    let checksum = sha256_hex(&pkg);
    let index_source = registry_index_source(registry);
    let (index_checked, already_published) = match fetch_registry_index(&index_source) {
        Ok(index) => (
            true,
            index
                .iter()
                .any(|package| package.name == name && package.version == version),
        ),
        Err(_) => (false, false),
    };
    if already_published {
        return Err(format!(
            "version already in registry index: {name} {version} (versions are immutable; bump the version)"
        ));
    }
    let artifact = format!("{name}-{version}.pkg");
    let artifact_path = dir.join(&artifact);
    fs::write(&artifact_path, &pkg)
        .map_err(|e| format!("cannot write {}: {e}", artifact_path.display()))?;
    let registry_base = crate::registry::DEFAULT_REGISTRY_INDEX
        .strip_suffix("index.json")
        .unwrap_or(crate::registry::DEFAULT_REGISTRY_INDEX)
        .trim_end_matches('/');
    Ok(PublishOutcome {
        source: format!("{registry_base}/packages/{name}/{version}/{artifact}"),
        name,
        version,
        description,
        license,
        repository,
        keywords,
        dependencies,
        permissions,
        checksum,
        artifact,
        artifact_path,
        zepa,
        files,
        index_checked,
        index_source,
    })
}

#[cfg(test)]
mod package_command_tests {
    use super::{
        build_pkg, edit_distance, parse_permissions_section, remove_dependency_from_manifest,
        sha256_hex, validate_clean_target, validate_publish_license, validate_publish_name,
        validate_publish_version,
    };
    use std::path::Path;

    #[test]
    fn edit_distance_and_near_matches_are_deterministic() {
        assert_eq!(edit_distance("json", "json"), 0);
        assert_eq!(edit_distance("jsn", "json"), 1);
        assert_eq!(edit_distance("logg", "log"), 1);
        assert_eq!(edit_distance("", "abc"), 3);
        assert_eq!(edit_distance("kitten", "sitting"), 3);
    }

    #[test]
    fn remove_dependency_from_manifest_preserves_other_lines() {
        let manifest = "[package]\nname = \"app\"\n\n[dependencies]\njson = \"^0.1.0\"\n# keep me\nlog = \"^0.1.0\"\n\n[permissions]\nnetwork = false\n";
        let updated = remove_dependency_from_manifest(manifest, "json").unwrap();
        assert!(!updated.contains("json ="));
        assert!(updated.contains("# keep me"));
        assert!(updated.contains("log = \"^0.1.0\""));
        assert!(updated.contains("[permissions]"));
        assert!(remove_dependency_from_manifest(manifest, "missing").is_err());
        assert!(remove_dependency_from_manifest("[package]\nname = \"app\"\n", "json").is_err());
    }

    #[test]
    fn clean_guard_refuses_root_and_home() {
        assert!(validate_clean_target(Path::new("/"), Some(Path::new("/home/user"))).is_err());
        assert!(
            validate_clean_target(Path::new("/home/user"), Some(Path::new("/home/user"))).is_err()
        );
        assert!(validate_clean_target(
            Path::new("/home/user/project"),
            Some(Path::new("/home/user"))
        )
        .is_ok());
        assert!(validate_clean_target(Path::new("/srv/project"), None).is_ok());
    }

    #[test]
    fn pack_is_deterministic_and_matches_pack_py() {
        // Fixture bytes and expected SHA-256 generated with the
        // registry repo's tools/pack.py logic (Python tarfile,
        // USTAR_FORMAT, sorted entries, zeroed metadata).
        let files = vec![
            ("zepa.toml".to_string(), b"[package]\n".to_vec()),
            ("LICENSE".to_string(), b"MIT\n".to_vec()),
            ("src/main.zp".to_string(), b"say 1\n".to_vec()),
        ];
        let first = build_pkg("demo", "0.1.0", &files).unwrap();
        let second = build_pkg("demo", "0.1.0", &files).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.len(), 10240);
        assert_eq!(
            sha256_hex(&first),
            "84ed73588c29a0efc03d68165fe5ff858625fa6b6fd088619a412239f370a4a9"
        );
        // First entry is LICENSE (sorted), mode 0644, mtime/uid/gid 0.
        assert!(first.starts_with(b"demo-0.1.0/LICENSE\0"));
        assert_eq!(&first[100..108], b"0000644\0");
        assert_eq!(&first[108..116], b"0000000\0");
        assert_eq!(&first[136..148], b"00000000000\0");
        assert_eq!(&first[257..265], &[117, 115, 116, 97, 114, 0, 48, 48]);
    }

    #[test]
    fn permissions_section_converts_to_index_strings() {
        let manifest = "[package]\nname = \"demo\"\n\n[permissions]\nnetwork = true\nfilesystem = \"read\"\nprocess = false\nenv = [\"HOME\", \"API_KEY\"]\n";
        assert_eq!(
            parse_permissions_section(manifest).unwrap(),
            vec!["env", "network", "filesystem:read"]
        );
        assert_eq!(
            parse_permissions_section("[permissions]\n").unwrap(),
            Vec::<String>::new()
        );
        assert!(parse_permissions_section("[package]\n").is_err());
        assert!(parse_permissions_section("[permissions]\nfilesystem = \"all\"\n").is_err());
        assert!(parse_permissions_section("[permissions]\nnetwork = \"yes\"\n").is_err());
        assert!(parse_permissions_section("[permissions]\nshell = true\n").is_err());
        assert!(parse_permissions_section("[permissions]\nenv = [\"9HOME\"]\n").is_err());
    }

    #[test]
    fn publish_name_version_license_policy() {
        assert!(validate_publish_name("json").is_ok());
        assert!(validate_publish_name("my-lib_2").is_ok());
        for bad in ["Json", "1json", "j", "json-", "zepa", "has space", ""] {
            assert!(validate_publish_name(bad).is_err(), "accepted {bad:?}");
        }
        assert!(validate_publish_version("0.1.0").is_ok());
        assert!(validate_publish_version("1.2.3-beta.1+build.5").is_ok());
        for bad in ["0.1", "01.2.3", "v1.2.3", "1.2.3-", ""] {
            assert!(validate_publish_version(bad).is_err(), "accepted {bad:?}");
        }
        assert!(validate_publish_license("MIT").is_ok());
        assert!(validate_publish_license("Apache-2.0").is_ok());
        assert!(validate_publish_license("Proprietary").is_err());
    }
}

#[cfg(test)]
mod lockfile_security_tests {
    use super::{
        package_cache_path, parse_lockfile_quoted, parse_resolved_lockfile, resolve_module,
        validate_locked_cache, validate_locked_registry_set, validate_project,
        validate_project_locked, DependencySpec, LockedRegistryPackage,
    };
    use crate::registry::sha256_hex;
    use std::{collections::BTreeMap, fs};

    #[test]
    fn offline_value_parsing_treats_zero_as_online() {
        for value in ["", "0", "false", "FALSE", "no", "off", " 0 "] {
            assert_eq!(super::parse_offline_value(value), Ok(false), "{value:?}");
        }
        for value in ["1", "true", "TRUE", "yes", "on", " 1 "] {
            assert_eq!(super::parse_offline_value(value), Ok(true), "{value:?}");
        }
        let error = super::parse_offline_value("maybe").unwrap_err();
        assert!(
            error.contains("ZEPA_OFFLINE: invalid boolean value `maybe`"),
            "{error}"
        );
    }

    #[test]
    fn qualified_bootstrap_imports_resolve_from_nested_modules() {
        let root = std::env::temp_dir().join(format!("zepa-resolve-module-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("bootstrap/b1")).expect("create parser directory");
        fs::create_dir_all(root.join("bootstrap/b2")).expect("create checker directory");
        let parser = root.join("bootstrap/b1/parser.zp");
        fs::write(&parser, "export fn parse():\n    return none\n").expect("write parser fixture");
        let nested = root.join("bootstrap/b2");
        assert_eq!(
            resolve_module(&nested, "bootstrap/b1/parser.zp"),
            Some(parser.clone())
        );
        assert_eq!(resolve_module(&nested, "bootstrap/b1/parser"), Some(parser));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn malformed_lockfile_corpus_is_deterministic_and_panic_free() {
        let corpus = [
            "",
            "lockfile_version = nope",
            "lockfile_version = 3",
            "lockfile_version = 2\n[resolved]\nfoo.version = \"1.0.0\"",
            "lockfile_version = 2\n[resolved]\nfoo.unknown = \"x\"",
            "lockfile_version = 2\n[resolved]\nfoo.version = \"1.0.0\"\nfoo.version = \"2.0.0\"",
            "lockfile_version = 2\n[resolved]\nfoo.version = \"unterminated",
            "lockfile_version = 2\n[resolved]\n../escape.version = \"1.0.0\"",
            "lockfile_version = 2\n[resolved]\nfoo.version = \"1.0.0\\q\"",
        ];
        for input in corpus {
            let first = std::panic::catch_unwind(|| parse_resolved_lockfile(input));
            let second = std::panic::catch_unwind(|| parse_resolved_lockfile(input));
            assert!(first.is_ok(), "lockfile parser panicked for {input:?}");
            assert_eq!(
                first
                    .as_ref()
                    .ok()
                    .and_then(|result| result.as_ref().ok())
                    .map(Vec::len),
                second
                    .as_ref()
                    .ok()
                    .and_then(|result| result.as_ref().ok())
                    .map(Vec::len)
            );
        }
    }

    #[test]
    fn locked_cache_is_authoritative_for_yanked_release_but_not_tampering() {
        let test_name = std::thread::current()
            .name()
            .unwrap_or("test")
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                    character
                } else {
                    '_'
                }
            })
            .collect::<String>();
        let root = std::env::temp_dir().join(format!(
            "zepa-locked-cache-e2e-{}-{}",
            std::process::id(),
            test_name
        ));
        let _ = fs::remove_dir_all(&root);
        let cache = root.join("cache");
        let bytes = b"cached yanked release";
        let checksum = sha256_hex(bytes);
        let locked = [LockedRegistryPackage {
            name: "demo".into(),
            version: "1.2.3".into(),
            source: "file://demo.pkg".into(),
            checksum: checksum.clone(),
        }];
        let mut dependencies = BTreeMap::new();
        dependencies.insert("demo".into(), DependencySpec::Requirement("1.2.3".into()));
        validate_locked_registry_set(&dependencies, &locked).expect("locked requirement matches");
        let cache_path = package_cache_path(&cache, &locked[0].clone().into_registry());
        fs::create_dir_all(cache_path.parent().expect("cache parent")).unwrap();
        fs::write(&cache_path, bytes).unwrap();
        assert!(validate_locked_cache(&cache, &locked).expect("valid cached release"));
        fs::write(&cache_path, b"tampered release").unwrap();
        assert!(validate_locked_cache(&cache, &locked).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn lockfile_quoted_values_accept_only_supported_escapes() {
        assert_eq!(
            parse_lockfile_quoted("\"line\\nvalue\\\\ok\"", "test").expect("valid escapes"),
            "line\nvalue\\ok"
        );
        for raw in ["value", "\"unterminated", "\"bad\\q\"", "\"dangling\\\""] {
            assert!(
                parse_lockfile_quoted(raw, "test").is_err(),
                "accepted {raw:?}"
            );
        }
    }

    #[test]
    fn strict_project_validation_requires_a_lockfile() {
        let root = std::env::temp_dir().join(format!("zepa-strict-build-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("temporary project directory");
        fs::write(
            root.join("zepa.toml"),
            "[package]\nname = \"strict-build\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
        )
        .expect("manifest");
        fs::write(root.join("main.zp"), "say 1\n").expect("main source");
        assert!(validate_project(&root).is_ok());
        let error =
            validate_project_locked(&root).expect_err("locked validation must require zepa.lock");
        assert!(error.contains("zepa.lock: missing lockfile"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn project_validation_rejects_syntax_errors_in_main_source() {
        let root = std::env::temp_dir().join(format!("zepa-check-syntax-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("temporary project directory");
        fs::write(
            root.join("zepa.toml"),
            "[package]\nname = \"check-syntax\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
        )
        .expect("manifest");
        // Missing block colon must not pass as a valid project.
        fs::write(root.join("main.zp"), "if true\n    say \"x\"\n").expect("main source");
        let error = validate_project(&root).expect_err("missing block colon must fail validation");
        assert!(error.starts_with("SyntaxError at "), "{error}");
        // The same program with the colon validates.
        fs::write(root.join("main.zp"), "if true:\n    say \"x\"\n").expect("main source");
        assert!(validate_project(&root).is_ok());
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn test_discovery_skips_symlink_directory_cycles() {
        use super::collect_test_files;
        use std::os::unix::fs::symlink;
        use std::path::Path;

        let root = std::env::temp_dir().join(format!("zepa-test-discovery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let tests = root.join("tests");
        let nested = tests.join("nested");
        fs::create_dir_all(&nested).expect("test directories");
        fs::write(nested.join("smoke_test.zp"), "say 1\n").expect("test fixture");
        symlink(&tests, nested.join("loop")).expect("cycle symlink");
        let mut files = Vec::new();
        collect_test_files(Path::new(&tests), &mut files).expect("test discovery should finish");
        assert_eq!(files.len(), 1);
        assert!(files[0].ends_with("smoke_test.zp"));
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn manifest_and_lockfile_paths_prefer_zepa_with_legacy_fallback() {
        let root =
            std::env::temp_dir().join(format!("zepa-config-fallback-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("temporary project directory");
        // Neither present: primary path is reported (for errors/writes).
        assert_eq!(super::manifest_path(&root), root.join("zepa.toml"));
        assert_eq!(super::lockfile_path(&root), root.join("zepa.lock"));
        // Legacy only: fallback reads the legacy files.
        fs::write(root.join("zap.toml"), "[package]\n").expect("legacy manifest");
        fs::write(root.join("zap.lock"), "lockfile_version = 1\n").expect("legacy lockfile");
        assert_eq!(super::manifest_path(&root), root.join("zap.toml"));
        assert_eq!(super::lockfile_path(&root), root.join("zap.lock"));
        // Both present: zepa wins.
        fs::write(root.join("zepa.toml"), "[package]\n").expect("manifest");
        fs::write(root.join("zepa.lock"), "lockfile_version = 1\n").expect("lockfile");
        assert_eq!(super::manifest_path(&root), root.join("zepa.toml"));
        assert_eq!(super::lockfile_path(&root), root.join("zepa.lock"));
        let _ = fs::remove_dir_all(root);
    }
}

#[cfg(test)]
mod package_extract_tests {
    use super::{
        extract_package_archive, install_dependencies, manifest_permissions, resolve_module,
        validate_manifest_syntax, validate_project, FilesystemPermission,
    };
    use crate::registry::sha256_hex;
    use std::{fs, path::PathBuf, process};

    fn temp_project(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("zepa-pkg-extract-{}-{label}", process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("temporary project directory");
        root
    }

    fn write_octal(field: &mut [u8], value: u64) {
        let text = format!("{:0width$o}\0", value, width = field.len() - 1);
        field.copy_from_slice(text.as_bytes());
    }

    /// Hand-built ustar entry, mirroring `tools/pack.py` output shape.
    fn ustar_entry(name: &str, typeflag: u8, linkname: &str, data: &[u8]) -> Vec<u8> {
        ustar_entry_declared(name, typeflag, linkname, data.len() as u64, data)
    }

    fn ustar_entry_declared(
        name: &str,
        typeflag: u8,
        linkname: &str,
        declared_size: u64,
        data: &[u8],
    ) -> Vec<u8> {
        let mut header = [0u8; 512];
        header[..name.len()].copy_from_slice(name.as_bytes());
        write_octal(&mut header[100..108], 0o644);
        write_octal(&mut header[124..136], declared_size);
        header[156] = typeflag;
        header[157..157 + linkname.len()].copy_from_slice(linkname.as_bytes());
        header[257..263].copy_from_slice(b"ustar\0");
        header[263..265].copy_from_slice(b"00");
        for byte in &mut header[148..156] {
            *byte = b' ';
        }
        let checksum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
        let text = format!("{checksum:06o}\0 ");
        header[148..156].copy_from_slice(text.as_bytes());
        let mut out = header.to_vec();
        out.extend_from_slice(data);
        let padding = (512 - data.len() % 512) % 512;
        out.resize(out.len() + padding, 0);
        out
    }

    fn build_pkg(entries: Vec<Vec<u8>>) -> Vec<u8> {
        let mut archive = Vec::new();
        for entry in entries {
            archive.extend_from_slice(&entry);
        }
        archive.resize(archive.len() + 1024, 0);
        archive
    }

    fn json_pkg(main_source: &str) -> Vec<u8> {
        build_pkg(vec![
            ustar_entry("json-0.1.0/", b'5', "", b""),
            ustar_entry("json-0.1.0/src/main.zp", b'0', "", main_source.as_bytes()),
            ustar_entry(
                "json-0.1.0/src/extra.zp",
                b'0',
                "",
                b"export fn json_extra():\n    return 1\n",
            ),
            ustar_entry(
                "json-0.1.0/zepa.toml",
                b'0',
                "",
                b"[package]\nname = \"json\"\nversion = \"0.1.0\"\n",
            ),
        ])
    }

    #[test]
    fn extract_roundtrip_strips_top_folder_and_replaces_existing() {
        let root = temp_project("roundtrip");
        let archive = json_pkg("export fn json_main():\n    return 1\n");
        let checksum = sha256_hex(&archive);
        let installed =
            extract_package_archive(&root, "json", "0.1.0", &checksum, &archive).expect("extract");
        assert_eq!(installed, root.join(".zepa/packages/json-0.1.0"));
        assert_eq!(
            fs::read_to_string(installed.join("src/main.zp")).expect("installed main"),
            "export fn json_main():\n    return 1\n"
        );
        assert!(installed.join("zepa.toml").is_file());
        // A stale file from the previous install must not survive a
        // re-extract of the same version.
        fs::write(installed.join("src/stale.zp"), "stale").expect("stale file");
        let updated = json_pkg("export fn json_main():\n    return 2\n");
        let updated_checksum = sha256_hex(&updated);
        extract_package_archive(&root, "json", "0.1.0", &updated_checksum, &updated)
            .expect("re-extract");
        assert!(!installed.join("src/stale.zp").exists());
        assert_eq!(
            fs::read_to_string(installed.join("src/main.zp")).expect("updated main"),
            "export fn json_main():\n    return 2\n"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn checksum_mismatch_is_rejected_before_any_extract() {
        let root = temp_project("checksum");
        let archive = json_pkg("export fn json_main():\n    return 1\n");
        let wrong = sha256_hex(b"different bytes");
        let error = extract_package_archive(&root, "json", "0.1.0", &wrong, &archive)
            .expect_err("checksum mismatch must fail");
        assert!(error.contains("checksum mismatch"), "{error}");
        assert!(!root.join(".zepa/packages/json-0.1.0").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn traversal_and_outside_top_folder_entries_are_rejected() {
        let root = temp_project("traversal");
        for entry_name in [
            "json-0.1.0/../evil.zp",
            "json-0.1.0/src/../../evil.zp",
            "/json-0.1.0/src/main.zp",
            "C:/json-0.1.0/src/main.zp",
            "json-0.1.0\\src\\main.zp",
            "other-0.1.0/src/main.zp",
            "src/main.zp",
            "json-0.1.0//main.zp",
        ] {
            let archive = build_pkg(vec![ustar_entry(entry_name, b'0', "", b"evil")]);
            let checksum = sha256_hex(&archive);
            let error = extract_package_archive(&root, "json", "0.1.0", &checksum, &archive)
                .expect_err("unsafe entry must fail");
            assert!(
                !root.join(".zepa/packages/json-0.1.0").exists(),
                "{entry_name} installed despite: {error}"
            );
        }
        assert!(!root.join("evil.zp").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn link_device_and_fifo_entries_are_rejected() {
        let root = temp_project("links");
        for (typeflag, linkname) in [
            (b'1', "json-0.1.0/src/main.zp"),
            (b'2', "/etc/passwd"),
            (b'3', ""),
            (b'4', ""),
            (b'6', ""),
            (b'x', ""),
        ] {
            let archive = build_pkg(vec![
                ustar_entry(
                    "json-0.1.0/src/main.zp",
                    b'0',
                    "",
                    b"export fn a():\n    return 1\n",
                ),
                ustar_entry("json-0.1.0/src/link.zp", typeflag, linkname, b""),
            ]);
            let checksum = sha256_hex(&archive);
            assert!(
                extract_package_archive(&root, "json", "0.1.0", &checksum, &archive).is_err(),
                "typeflag {} must be rejected",
                typeflag as char
            );
            assert!(!root.join(".zepa/packages/json-0.1.0").exists());
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn duplicate_entry_count_and_size_caps_are_rejected() {
        let root = temp_project("caps");
        // Duplicate path.
        let archive = build_pkg(vec![
            ustar_entry("json-0.1.0/src/main.zp", b'0', "", b"one"),
            ustar_entry("json-0.1.0/src/main.zp", b'0', "", b"two"),
        ]);
        let checksum = sha256_hex(&archive);
        let error = extract_package_archive(&root, "json", "0.1.0", &checksum, &archive)
            .expect_err("duplicate must fail");
        assert!(error.contains("duplicate"), "{error}");
        // Per-file cap (declared size alone trips it).
        let archive = build_pkg(vec![ustar_entry_declared(
            "json-0.1.0/src/main.zp",
            b'0',
            "",
            8 * 1024 * 1024 + 1,
            b"",
        )]);
        let checksum = sha256_hex(&archive);
        let error = extract_package_archive(&root, "json", "0.1.0", &checksum, &archive)
            .expect_err("per-file cap must fail");
        assert!(error.contains("per-file"), "{error}");
        // Entry-count cap.
        let mut entries = Vec::new();
        for index in 0..1025 {
            entries.push(ustar_entry(
                &format!("json-0.1.0/src/m{index}.zp"),
                b'0',
                "",
                b"x",
            ));
        }
        let archive = build_pkg(entries);
        let checksum = sha256_hex(&archive);
        let error = extract_package_archive(&root, "json", "0.1.0", &checksum, &archive)
            .expect_err("entry cap must fail");
        assert!(error.contains("entries"), "{error}");
        // Total/archive cap: two files at the per-file cap plus one
        // byte exceed the 16 MiB archive limit (the total-extracted
        // cap is the second layer at the same bound).
        let big = vec![b'x'; 8 * 1024 * 1024];
        let archive = build_pkg(vec![
            ustar_entry("json-0.1.0/src/a.zp", b'0', "", &big),
            ustar_entry("json-0.1.0/src/b.zp", b'0', "", &big),
            ustar_entry("json-0.1.0/src/c.zp", b'0', "", b"x"),
        ]);
        let checksum = sha256_hex(&archive);
        let error = extract_package_archive(&root, "json", "0.1.0", &checksum, &archive)
            .expect_err("total cap must fail");
        assert!(error.contains("exceeds"), "{error}");
        assert!(!root.join(".zepa/packages/json-0.1.0").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn resolve_module_finds_installed_package_and_lock_pin_wins() {
        let root = temp_project("resolve");
        fs::write(
            root.join("zepa.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
        )
        .expect("manifest");
        let archive = json_pkg("export fn json_main():\n    return 1\n");
        let checksum = sha256_hex(&archive);
        extract_package_archive(&root, "json", "0.1.0", &checksum, &archive).expect("extract");
        let main = root.join(".zepa/packages/json-0.1.0/src/main.zp");
        assert_eq!(resolve_module(&root, "json"), Some(main.clone()));
        assert_eq!(
            resolve_module(&root, "json/extra"),
            Some(root.join(".zepa/packages/json-0.1.0/src/extra.zp"))
        );
        // Project-local module takes precedence over the package.
        fs::write(root.join("json.zp"), "export fn local():\n    return 1\n").expect("local");
        assert_eq!(resolve_module(&root, "json"), Some(root.join("json.zp")));
        fs::remove_file(root.join("json.zp")).expect("remove local");
        // Traversal in an import name never resolves, even to a real file.
        fs::write(root.join("secret.zp"), "export fn s():\n    return 1\n").expect("secret");
        assert_eq!(resolve_module(&root, "json/../secret"), None);
        assert_eq!(resolve_module(&root, "../secret"), None);
        assert_eq!(resolve_module(&root, "/secret"), None);
        // A second installed version is ambiguous without a lock pin...
        let newer = root.join(".zepa/packages/json-0.2.0/src");
        fs::create_dir_all(&newer).expect("newer package dir");
        fs::write(
            newer.join("main.zp"),
            "export fn json_main():\n    return 2\n",
        )
        .expect("newer main");
        assert_eq!(resolve_module(&root, "json"), None);
        // ...and the lockfile pin selects exactly the locked version.
        fs::write(
            root.join("zepa.lock"),
            format!(
                "lockfile_version = 2\n\n[resolved]\njson.version = \"0.1.0\"\njson.source = \"file://json-0.1.0.pkg\"\njson.checksum = \"{checksum}\"\n"
            ),
        )
        .expect("lockfile");
        assert_eq!(resolve_module(&root, "json"), Some(main));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn install_dependencies_extracts_locked_cached_package() {
        let root = temp_project("install");
        let archive = json_pkg("export fn json_main():\n    return 1\n");
        let checksum = sha256_hex(&archive);
        fs::write(
            root.join("zepa.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\njson = \"0.1.0\"\n",
        )
        .expect("manifest");
        fs::write(root.join("main.zp"), "say 1\n").expect("main");
        fs::write(
            root.join("zepa.lock"),
            format!(
                "# This file is generated by Zepa. Do not edit manually.\nlockfile_version = 2\n\n[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\njson = \"0.1.0\"\n\n[resolved]\njson.version = \"0.1.0\"\njson.source = \"file://json-0.1.0.pkg\"\njson.checksum = \"{checksum}\"\n"
            ),
        )
        .expect("lockfile");
        let cache_dir = root.join(".zepa/cache/json/0.1.0");
        fs::create_dir_all(&cache_dir).expect("cache dir");
        fs::write(cache_dir.join(format!("{checksum}.pkg")), &archive).expect("cached pkg");
        let report = install_dependencies(&root).expect("install");
        assert!(report.contains("json@0.1.0"), "{report}");
        assert_eq!(
            resolve_module(&root, "json"),
            Some(root.join(".zepa/packages/json-0.1.0/src/main.zp"))
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn permissions_parse_table_and_convert_to_index_set() {
        let manifest = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[permissions]\nnetwork = true  # http client/server builtins\nfilesystem = \"read\"\nprocess = false\nenv = [\"HOME\", \"ZEPA_HOME\"]\n";
        let permissions = manifest_permissions(manifest).expect("valid permissions");
        assert!(permissions.network);
        assert_eq!(permissions.filesystem, FilesystemPermission::Read);
        assert!(!permissions.process);
        assert_eq!(permissions.env, vec!["HOME", "ZEPA_HOME"]);
        // Closed index set: env names stay manifest-only.
        assert_eq!(
            permissions.to_index_permissions(),
            vec!["env", "network", "filesystem:read"]
        );
        assert!(!permissions.is_empty());
        // No section and an all-default section both mean no permissions.
        let none = manifest_permissions("[package]\nname = \"demo\"\n").expect("no section");
        assert!(none.is_empty());
        assert_eq!(none.to_index_permissions(), Vec::<String>::new());
        let defaults = manifest_permissions(
            "[permissions]\nnetwork = false\nfilesystem = \"none\"\nprocess = false\nenv = []\n",
        )
        .expect("defaults");
        assert!(defaults.is_empty());
        let write = manifest_permissions("[permissions]\nfilesystem = \"write\"\nprocess = true\n")
            .expect("write");
        assert_eq!(
            write.to_index_permissions(),
            vec!["filesystem:write", "process"]
        );
    }

    #[test]
    fn permissions_reject_unknown_keys_and_values() {
        for manifest in [
            "[permissions]\ndb = true\n",
            "[permissions]\nfilesystem = \"read-write\"\n",
            "[permissions]\nfilesystem = read\n",
            "[permissions]\nnetwork = \"yes\"\n",
            "[permissions]\nprocess = 1\n",
            "[permissions]\nenv = [\"1BAD\"]\n",
            "[permissions]\nenv = [\"HOME\", \"HOME\"]\n",
            "[permissions]\nenv = \"HOME\"\n",
            "[permissions]\nnetwork = true\nnetwork = false\n",
        ] {
            assert!(
                manifest_permissions(manifest).is_err(),
                "accepted {manifest:?}"
            );
        }
        let error = manifest_permissions("[permissions]\ndb = true\n").expect_err("unknown key");
        assert!(error.contains("unknown permissions key `db`"), "{error}");
    }

    #[test]
    fn project_validation_allows_and_validates_permissions_section() {
        let manifest = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[permissions]\nnetwork = true\n";
        validate_manifest_syntax(manifest).expect("[permissions] is an allowed section");
        let root = temp_project("validate-permissions");
        fs::write(root.join("zepa.toml"), manifest).expect("manifest");
        fs::write(root.join("main.zp"), "say 1\n").expect("main");
        validate_project(&root).expect("project with permissions validates");
        fs::write(
            root.join("zepa.toml"),
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[permissions]\ndb = true\n",
        )
        .expect("bad manifest");
        let error = validate_project(&root).expect_err("unknown permission must fail check");
        assert!(error.contains("unknown permissions key"), "{error}");
        let _ = fs::remove_dir_all(root);
    }
}
