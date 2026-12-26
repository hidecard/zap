use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// Default public registry index (static GitHub Pages site for the
/// `ZepaLang-Dev/zepa-packages` repository). `ZEPA_REGISTRY_INDEX`
/// overrides it, and `zepa search`/`zepa info --registry <url>`
/// overrides both for a single invocation.
pub const DEFAULT_REGISTRY_INDEX: &str = "https://zepalang-dev.github.io/zepa-packages/index.json";

/// Trusted origin prefix for the default registry. This is the
/// directory containing the index, not the index file itself, so
/// package artifact URLs under `.../zepa-packages/packages/...`
/// are trusted as well as the index.
pub const DEFAULT_REGISTRY_ORIGIN: &str = "https://zepalang-dev.github.io/zepa-packages";

/// Package permission names an index entry may declare. This is the
/// closed set from the static registry index schema; an unknown
/// permission is rejected at parse time so a future capability can
/// never be silently granted by an old client.
pub const KNOWN_PACKAGE_PERMISSIONS: &[&str] = &[
    "env",
    "network",
    "filesystem:read",
    "filesystem:write",
    "process",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryPackage {
    pub name: String,
    pub version: String,
    pub source: String,
    pub checksum: String,
    /// Yanked releases remain addressable for lockfile verification but are not
    /// selected for new dependency resolution.
    pub yanked: bool,
    /// Registry dependency requirements keyed by package name.
    pub dependencies: BTreeMap<String, String>,
    /// Optional index metadata. Every field defaults when absent, so
    /// indexes written before metadata existed keep parsing unchanged
    /// (serde-default style back-compat on the `serde_json::Value`
    /// parse path; there is no derive-based (de)serialization here).
    pub description: Option<String>,
    pub license: Option<String>,
    pub repository: Option<String>,
    pub keywords: Vec<String>,
    /// Declared capabilities, validated against
    /// [`KNOWN_PACKAGE_PERMISSIONS`] when present in the index.
    pub permissions: Vec<String>,
    /// True only for packages published by the ZepaLang-Dev org.
    pub official: bool,
}

/// Resolve which registry index to read: an explicit `--registry`
/// value wins, then a non-empty `ZEPA_REGISTRY_INDEX`, then
/// [`DEFAULT_REGISTRY_INDEX`].
pub fn registry_index_source(explicit: Option<&str>) -> String {
    if let Some(source) = explicit.map(str::trim).filter(|source| !source.is_empty()) {
        return source.to_string();
    }
    if let Some(source) = crate::env_compat::env_var_os("ZEPA_REGISTRY_INDEX") {
        let source = source.to_string_lossy();
        let source = source.trim();
        if !source.is_empty() {
            return source.to_string();
        }
    }
    DEFAULT_REGISTRY_INDEX.to_string()
}

/// Canonical origin of [`DEFAULT_REGISTRY_INDEX`]. The constant is a
/// valid registry URL, so normalization cannot fail.
pub fn default_registry_origin() -> RegistryOrigin {
    normalize_registry_origin(DEFAULT_REGISTRY_ORIGIN)
        .expect("DEFAULT_REGISTRY_ORIGIN is a valid registry URL")
}

/// True when `source` is under the default registry origin.
pub fn is_default_registry_source(source: &str) -> bool {
    default_registry_origin()
        .matches_source(source)
        .unwrap_or(false)
}

/// Parse `ZEPA_OFFLINE` with the same accepted values as the project
/// resolver: `1`/`true`/`yes`/`on` enable offline mode,
/// `0`/`false`/`no`/`off` (and unset/empty) mean online, anything
/// else is a deterministic error.
pub fn registry_offline_mode() -> Result<bool, String> {
    let Ok(value) = crate::env_compat::env_var("ZEPA_OFFLINE") else {
        return Ok(false);
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "false" | "no" | "off" => Ok(false),
        "1" | "true" | "yes" | "on" => Ok(true),
        _ => Err(format!(
            "ZEPA_OFFLINE: invalid boolean value `{value}`; use 1/true/yes/on or 0/false/no/off"
        )),
    }
}

pub fn read_index(path: &Path) -> Result<Vec<RegistryPackage>, String> {
    let bytes = fs::read(path).map_err(|e| format!("registry index read failed: {e}"))?;
    parse_index_bytes(&bytes)
}

/// Read and verify a signed index using a shared secret. The index contains a
/// `signature` field equal to HMAC-SHA256(secret, canonical packages JSON).
#[allow(dead_code)]
pub fn read_signed_index(path: &Path, secret: &[u8]) -> Result<Vec<RegistryPackage>, String> {
    let bytes = fs::read(path).map_err(|e| format!("registry index read failed: {e}"))?;
    verify_signed_index_bytes(&bytes, secret)
}

#[allow(dead_code)]
pub fn verify_signed_index_bytes(
    bytes: &[u8],
    secret: &[u8],
) -> Result<Vec<RegistryPackage>, String> {
    let root: Value = serde_json::from_slice(bytes)
        .map_err(|e| format!("registry index JSON is invalid: {e}"))?;
    let signature = root
        .get("signature")
        .and_then(Value::as_str)
        .filter(|value| is_sha256(value))
        .ok_or_else(|| "signed registry index must contain a valid signature".to_string())?;
    let packages = root
        .get("packages")
        .and_then(Value::as_array)
        .ok_or_else(|| "registry index must contain a packages array".to_string())?;
    let canonical = serde_json::to_vec(packages)
        .map_err(|e| format!("registry index canonicalization failed: {e}"))?;
    let expected = hmac_sha256_hex(secret, &canonical);
    if !constant_time_equal(signature.as_bytes(), expected.as_bytes()) {
        return Err("registry index signature mismatch".to_string());
    }
    parse_packages(packages)
}

/// Canonical registry transport schemes supported by the B1 policy layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RegistryScheme {
    Http,
    Https,
    File,
}

/// Canonical identity for a registry endpoint.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RegistryOrigin {
    pub scheme: RegistryScheme,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub path_prefix: String,
}

#[allow(dead_code)]
impl RegistryOrigin {
    pub fn as_url(&self) -> String {
        let scheme = match self.scheme {
            RegistryScheme::Http => "http",
            RegistryScheme::Https => "https",
            RegistryScheme::File => "file",
        };
        match (&self.host, self.port) {
            (Some(host), Some(port)) => format!("{scheme}://{host}:{port}{}", self.path_prefix),
            (Some(host), None) => format!("{scheme}://{host}{}", self.path_prefix),
            (None, None) => format!("{scheme}://{}", self.path_prefix),
            (None, Some(_)) => format!("{scheme}://{}", self.path_prefix),
        }
    }

    pub fn is_secure(&self) -> bool {
        matches!(self.scheme, RegistryScheme::Https | RegistryScheme::File)
    }

    pub fn matches_source(&self, source: &str) -> Result<bool, String> {
        let candidate = normalize_registry_origin(source)?;
        if self.scheme != candidate.scheme
            || self.host != candidate.host
            || self.port != candidate.port
        {
            return Ok(false);
        }
        if self.path_prefix == "/" {
            return Ok(true);
        }
        Ok(candidate.path_prefix == self.path_prefix
            || candidate
                .path_prefix
                .strip_prefix(&self.path_prefix)
                .is_some_and(|suffix| suffix.starts_with('/')))
    }
}

#[allow(dead_code)]
const MAX_TRUSTED_REGISTRIES: usize = 64;

/// Deterministic bounded allowlist for registry origins.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrustedRegistryPolicy {
    origins: BTreeSet<RegistryOrigin>,
}

#[allow(dead_code)]
impl TrustedRegistryPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, source: &str) -> Result<bool, String> {
        let origin = normalize_registry_origin(source)?;
        if self.origins.len() >= MAX_TRUSTED_REGISTRIES && !self.origins.contains(&origin) {
            return Err(format!(
                "trusted registry policy exceeds {MAX_TRUSTED_REGISTRIES} origins"
            ));
        }
        Ok(self.origins.insert(origin))
    }

    pub fn remove(&mut self, source: &str) -> Result<bool, String> {
        let origin = normalize_registry_origin(source)?;
        Ok(self.origins.remove(&origin))
    }

    pub fn is_trusted(&self, source: &str) -> Result<bool, String> {
        self.origins.iter().try_fold(false, |trusted, origin| {
            if trusted {
                Ok(true)
            } else {
                origin.matches_source(source)
            }
        })
    }

    pub fn origins(&self) -> impl Iterator<Item = &RegistryOrigin> {
        self.origins.iter()
    }

    /// Load an explicit allowlist from `ZEPA_TRUSTED_REGISTRIES`.
    /// Entries are comma-separated canonicalizable registry URLs. An unset
    /// variable means no remote registry is trusted; local file sources retain
    /// their existing explicit-local behavior.
    pub fn from_environment() -> Result<Self, String> {
        let mut policy = Self::new();
        let Some(raw) = crate::env_compat::env_var_os("ZEPA_TRUSTED_REGISTRIES") else {
            return Ok(policy);
        };
        let raw = raw
            .to_str()
            .ok_or_else(|| "trusted registry policy is not valid UTF-8".to_string())?;
        if raw.len() > 16 * 1024 {
            return Err("trusted registry policy exceeds 16 KiB".to_string());
        }
        for entry in raw
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
        {
            policy.add(entry)?;
        }
        Ok(policy)
    }

    pub fn require_trusted(&self, source: &str) -> Result<(), String> {
        if !source.contains("://") || source.starts_with("file://") {
            return Ok(());
        }
        let origin = normalize_registry_origin(source)?;
        if matches!(origin.scheme, RegistryScheme::File) {
            return Ok(());
        }
        if self.is_trusted(source)? {
            Ok(())
        } else {
            Err(format!("registry is not trusted: {}", origin.as_url()))
        }
    }
}

/// Origin-scoped bearer credential store.
///
/// Tokens are never included in `Debug` output or error messages. Entries are
/// keyed by canonical origins and resolution prefers the longest matching path
/// prefix, which keeps credential selection deterministic.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct RegistryCredentialStore {
    entries: BTreeMap<RegistryOrigin, String>,
}

#[allow(dead_code)]
impl RegistryCredentialStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, source: &str, token: &str) -> Result<bool, String> {
        let origin = normalize_registry_origin(source)?;
        if !origin.is_secure() {
            return Err("registry credentials require HTTPS or a local file origin".to_string());
        }
        validate_registry_token(token)?;
        Ok(self.entries.insert(origin, token.to_string()).is_none())
    }

    pub fn remove(&mut self, source: &str) -> Result<bool, String> {
        let origin = normalize_registry_origin(source)?;
        Ok(self.entries.remove(&origin).is_some())
    }

    pub fn origins(&self) -> impl Iterator<Item = &RegistryOrigin> {
        self.entries.keys()
    }

    pub fn resolve(&self, source: &str) -> Result<Option<&str>, String> {
        let candidate = normalize_registry_origin(source)?;
        if candidate.scheme == RegistryScheme::Http {
            return Ok(None);
        }
        self.entries
            .iter()
            .filter(|(origin, _)| origin.matches_source(source).unwrap_or(false))
            .max_by_key(|(origin, _)| origin.path_prefix.len())
            .map(|(_, token)| token.as_str())
            .map(Some)
            .ok_or_else(|| {
                if candidate.is_secure() {
                    "registry credential is not configured".to_string()
                } else {
                    "registry credentials require HTTPS or a local file origin".to_string()
                }
            })
            .or_else(|error| {
                if error == "registry credential is not configured" {
                    Ok(None)
                } else {
                    Err(error)
                }
            })
    }
}

pub fn registry_policy_config_path() -> PathBuf {
    if let Some(path) = crate::env_compat::env_var_os("ZEPA_REGISTRY_CONFIG") {
        return PathBuf::from(path);
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config/zepa/registry.json");
    }
    PathBuf::from(".zepa/registry.json")
}

/// Read path for the registry config: the primary `zepa` location, with a
/// legacy `zap` location read as fallback when only it exists. Saves
/// always go to the primary path, migrating the config on first write.
fn registry_policy_config_read_path() -> PathBuf {
    let primary = registry_policy_config_path();
    if primary.exists() || crate::env_compat::env_var_os("ZEPA_REGISTRY_CONFIG").is_some() {
        return primary;
    }
    let legacy = if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home).join(".config/zap/registry.json")
    } else {
        PathBuf::from(".zap/registry.json")
    };
    if legacy.exists() {
        eprintln!(
            "warning: reading legacy registry config {}; it will be saved to {} on next write",
            legacy.display(),
            primary.display()
        );
        return legacy;
    }
    primary
}

/// Effective trust policy: the configured allowlist
/// (`ZEPA_TRUSTED_REGISTRIES` or the registry config file) plus the
/// default registry origin, which is always trusted. The default
/// origin is added here, never persisted by this function, so
/// `zepa registry trust remove` cannot untrust it; pointing
/// `ZEPA_REGISTRY_INDEX` (or `--registry`) elsewhere is how a user
/// stops using the default registry. `zepa registry trust list`
/// shows the default origin marked `(default)`.
pub fn load_effective_trusted_registry_policy() -> Result<TrustedRegistryPolicy, String> {
    let mut policy = if crate::env_compat::env_var_os("ZEPA_TRUSTED_REGISTRIES").is_some() {
        TrustedRegistryPolicy::from_environment()?
    } else {
        load_trusted_registry_policy()?
    };
    policy.add(DEFAULT_REGISTRY_ORIGIN)?;
    Ok(policy)
}

fn load_registry_config_root() -> Result<Value, String> {
    let path = registry_policy_config_read_path();
    if !path.exists() {
        return Ok(serde_json::json!({}));
    }
    let metadata =
        fs::metadata(&path).map_err(|e| format!("registry config metadata failed: {e}"))?;
    if metadata.len() > 64 * 1024 {
        return Err("registry config exceeds 64 KiB".to_string());
    }
    let bytes = fs::read(&path).map_err(|e| format!("registry config read failed: {e}"))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("registry config JSON is invalid: {e}"))
}

pub fn load_trusted_registry_policy() -> Result<TrustedRegistryPolicy, String> {
    let root = load_registry_config_root()?;
    let entries = root
        .get("trusted_registries")
        .and_then(Value::as_array)
        .map(|entries| entries.as_slice())
        .unwrap_or(&[]);
    let mut policy = TrustedRegistryPolicy::new();
    for entry in entries {
        let source = entry
            .as_str()
            .ok_or_else(|| "trusted registry entries must be strings".to_string())?;
        policy.add(source)?;
    }
    Ok(policy)
}

pub fn save_trusted_registry_policy(policy: &TrustedRegistryPolicy) -> Result<(), String> {
    let mut root = load_registry_config_root()?;
    let entries = policy
        .origins()
        .map(RegistryOrigin::as_url)
        .collect::<Vec<_>>();
    root["trusted_registries"] = serde_json::json!(entries);
    save_registry_config_root(&root)
}

pub fn load_registry_credentials() -> Result<RegistryCredentialStore, String> {
    let root = load_registry_config_root()?;
    let entries = root
        .get("credentials")
        .and_then(Value::as_array)
        .map(|entries| entries.as_slice())
        .unwrap_or(&[]);
    let mut credentials = RegistryCredentialStore::new();
    for entry in entries {
        let object = entry
            .as_object()
            .ok_or_else(|| "registry credential entries must be objects".to_string())?;
        let origin = object
            .get("origin")
            .and_then(Value::as_str)
            .ok_or_else(|| "registry credential origin must be a string".to_string())?;
        let token = object
            .get("token")
            .and_then(Value::as_str)
            .ok_or_else(|| "registry credential token must be a string".to_string())?;
        credentials.insert(origin, token)?;
    }
    Ok(credentials)
}

pub fn save_registry_credentials(credentials: &RegistryCredentialStore) -> Result<(), String> {
    let mut root = load_registry_config_root()?;
    let entries = credentials
        .entries
        .iter()
        .map(|(origin, token)| serde_json::json!({"origin": origin.as_url(), "token": token}))
        .collect::<Vec<_>>();
    root["credentials"] = serde_json::json!(entries);
    save_registry_config_root(&root)
}

fn save_registry_config_root(root: &Value) -> Result<(), String> {
    let path = registry_policy_config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("registry config directory failed: {e}"))?;
    }
    let bytes = serde_json::to_vec_pretty(root)
        .map_err(|e| format!("registry config serialization failed: {e}"))?;
    if bytes.len() > 64 * 1024 {
        return Err("registry config exceeds 64 KiB".to_string());
    }
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, bytes).map_err(|e| format!("registry config write failed: {e}"))?;
    fs::rename(&temporary, &path).map_err(|e| format!("registry config commit failed: {e}"))?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistryAuthFailure {
    MissingCredentials,
    InvalidCredentials,
    InsufficientPermissions,
}

#[allow(dead_code)]
impl RegistryAuthFailure {
    pub fn code(self) -> &'static str {
        match self {
            Self::MissingCredentials => "ZEPA-REG-AUTH-001",
            Self::InvalidCredentials => "ZEPA-REG-AUTH-002",
            Self::InsufficientPermissions => "ZEPA-REG-AUTH-003",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::MissingCredentials => "credentials required",
            Self::InvalidCredentials => "credentials rejected",
            Self::InsufficientPermissions => "permission denied",
        }
    }
}

fn registry_auth_failure_message(status: u16, source: &str, token: Option<&str>) -> Option<String> {
    let failure = match status {
        401 if token.is_some() => RegistryAuthFailure::InvalidCredentials,
        401 => RegistryAuthFailure::MissingCredentials,
        403 => RegistryAuthFailure::InsufficientPermissions,
        _ => return None,
    };
    let origin = normalize_registry_origin(source)
        .map(|origin| origin.as_url())
        .unwrap_or_else(|_| "registry origin".to_string());
    Some(format!(
        "registry authentication error [{}]: {} for {}",
        failure.code(),
        failure.label(),
        origin
    ))
}

fn validate_registry_token(token: &str) -> Result<(), String> {
    if token.is_empty()
        || token.len() > 4096
        || token.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("registry authentication token is invalid".to_string());
    }
    Ok(())
}

/// Resolve a token with deterministic precedence: explicit argument, scoped
/// credential store, then `ZEPA_REGISTRY_TOKEN` for HTTPS requests.
pub fn resolve_registry_token(
    source: &str,
    explicit: Option<&str>,
    credentials: &RegistryCredentialStore,
) -> Result<Option<String>, String> {
    let origin = normalize_registry_origin(source)?;
    if let Some(token) = explicit {
        validate_registry_token(token)?;
        if !origin.is_secure() {
            return Err("registry credentials require HTTPS or a local file origin".to_string());
        }
        return Ok(Some(token.to_string()));
    }
    if let Some(token) = credentials.resolve(source)? {
        return Ok(Some(token.to_string()));
    }
    let Some(token) = crate::env_compat::env_var_os("ZEPA_REGISTRY_TOKEN") else {
        return Ok(None);
    };
    let token = token
        .to_str()
        .ok_or_else(|| "registry authentication token is not valid UTF-8".to_string())?;
    validate_registry_token(token)?;
    if !origin.is_secure() {
        return Err("registry credentials require HTTPS or a local file origin".to_string());
    }
    Ok(Some(token.to_string()))
}

/// Redact a secret from a diagnostic before it is shown to a user or written
/// to a log. This is intentionally simple and deterministic for all text.
pub fn redact_registry_secret(message: &str, secret: Option<&str>) -> String {
    match secret.filter(|value| !value.is_empty()) {
        Some(value) => message.replace(value, "<redacted>"),
        None => message.to_string(),
    }
}

/// Normalize a registry URL into a deterministic origin.
///
/// This B1 primitive accepts only explicit `http://`, `https://`, and
/// `file://` URLs. Userinfo, query strings, fragments, control characters,
/// traversal segments, and malformed ports are rejected.
pub fn normalize_registry_origin(source: &str) -> Result<RegistryOrigin, String> {
    let source = source.trim();
    if source.is_empty() || source.chars().any(|character| character.is_control()) {
        return Err("registry URL is invalid".to_string());
    }
    let (scheme, remainder) = source
        .split_once("://")
        .ok_or_else(|| "registry URL must include an explicit scheme".to_string())?;
    let scheme = match scheme.to_ascii_lowercase().as_str() {
        "http" => RegistryScheme::Http,
        "https" => RegistryScheme::Https,
        "file" => RegistryScheme::File,
        _ => return Err("registry URL scheme is unsupported".to_string()),
    };
    if remainder.contains('?') || remainder.contains('#') || remainder.contains('\\') {
        return Err("registry URL contains unsupported query, fragment, or separator".to_string());
    }
    if matches!(scheme, RegistryScheme::File) {
        if remainder.starts_with('@') {
            return Err("registry file URL must not contain credentials".to_string());
        }
        return Ok(RegistryOrigin {
            scheme,
            host: None,
            port: None,
            path_prefix: normalize_registry_path(remainder)?,
        });
    }
    let (authority, path) = remainder.split_once('/').unwrap_or((remainder, ""));
    if authority.is_empty() || authority.contains('@') {
        return Err("registry URL authority is invalid".to_string());
    }
    let (host, port) = parse_registry_authority(authority)?;
    let port = match (scheme, port) {
        (RegistryScheme::Http, Some(80)) | (RegistryScheme::Https, Some(443)) => None,
        (_, value) => value,
    };
    Ok(RegistryOrigin {
        scheme,
        host: Some(host),
        port,
        path_prefix: normalize_registry_path(path)?,
    })
}

fn parse_registry_authority(authority: &str) -> Result<(String, Option<u16>), String> {
    if authority.starts_with('[') {
        let end = authority
            .find(']')
            .ok_or_else(|| "registry URL host is invalid".to_string())?;
        let host = authority[1..end].to_ascii_lowercase();
        if host.is_empty() {
            return Err("registry URL host is invalid".to_string());
        }
        let port = if end + 1 == authority.len() {
            None
        } else {
            let suffix = authority[end + 1..]
                .strip_prefix(':')
                .ok_or_else(|| "registry URL port is invalid".to_string())?;
            Some(parse_registry_port(suffix)?)
        };
        return Ok((format!("[{host}]"), port));
    }
    let mut parts = authority.split(':');
    let host = parts.next().unwrap_or_default();
    if host.is_empty() || parts.clone().count() > 1 {
        return Err("registry URL host is invalid".to_string());
    }
    let port = parts.next().map(parse_registry_port).transpose()?;
    Ok((host.to_ascii_lowercase(), port))
}

fn parse_registry_port(value: &str) -> Result<u16, String> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("registry URL port is invalid".to_string());
    }
    value
        .parse::<u16>()
        .map_err(|_| "registry URL port is invalid".to_string())
}

fn normalize_registry_path(path: &str) -> Result<String, String> {
    let mut segments = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => return Err("registry URL path traversal is invalid".to_string()),
            value if value.chars().any(char::is_whitespace) => {
                return Err("registry URL path contains whitespace".to_string())
            }
            value => segments.push(value),
        }
    }
    if segments.is_empty() {
        Ok("/".to_string())
    } else {
        Ok(format!("/{}", segments.join("/")))
    }
}

/// Read a registry index from a local file, `file://` URL, or HTTP(S) URL.
/// Remote access is deterministic at the response-byte level and is restricted
/// to HTTPS unless `ZEPA_ALLOW_INSECURE_HTTP=1` is explicitly set for fixtures.
pub fn read_index_source(source: &str) -> Result<Vec<RegistryPackage>, String> {
    read_index_source_with_credentials(source, &RegistryCredentialStore::new())
}

pub fn read_index_source_with_credentials(
    source: &str,
    credentials: &RegistryCredentialStore,
) -> Result<Vec<RegistryPackage>, String> {
    parse_index_bytes(&fetch_source_with_credentials(source, credentials)?)
}

pub fn parse_index_bytes(bytes: &[u8]) -> Result<Vec<RegistryPackage>, String> {
    let root: Value = serde_json::from_slice(bytes)
        .map_err(|e| format!("registry index JSON is invalid: {e}"))?;
    let entries = root
        .get("packages")
        .and_then(Value::as_array)
        .ok_or_else(|| "registry index must contain a packages array".to_string())?;
    parse_packages(entries)
}

fn parse_packages(entries: &[Value]) -> Result<Vec<RegistryPackage>, String> {
    let mut packages = entries
        .iter()
        .map(parse_package)
        .collect::<Result<Vec<_>, _>>()?;
    packages.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| left.version.cmp(&right.version))
            .then_with(|| left.checksum.cmp(&right.checksum))
    });
    for pair in packages.windows(2) {
        if pair[0].name == pair[1].name && pair[0].version == pair[1].version {
            return Err(format!(
                "registry index contains duplicate package: {} {}",
                pair[0].name, pair[0].version
            ));
        }
    }
    Ok(packages)
}

pub fn find_package(
    index: &[RegistryPackage],
    name: &str,
    version: &str,
) -> Result<RegistryPackage, String> {
    if let Some(package) = index
        .iter()
        .find(|package| package.name == name && package.version == version && !package.yanked)
        .cloned()
    {
        return Ok(package);
    }
    if index
        .iter()
        .any(|package| package.name == name && package.version == version && package.yanked)
    {
        return Err(format!("registry package is yanked: {name} {version}"));
    }
    Err(format!("registry package not found: {name} {version}"))
}

/// Latest non-yanked entry per package name, keyed by name.
/// Versions compare as parsed semver cores; an unparseable version
/// (only reachable for hand-built entries, index parsing validates)
/// sorts as 0.0.0.
fn latest_non_yanked_by_name(index: &[RegistryPackage]) -> BTreeMap<&str, &RegistryPackage> {
    let mut latest: BTreeMap<&str, &RegistryPackage> = BTreeMap::new();
    for package in index.iter().filter(|package| !package.yanked) {
        let replace = match latest.get(package.name.as_str()) {
            None => true,
            Some(current) => {
                Version::parse(&package.version).unwrap_or(Version {
                    major: 0,
                    minor: 0,
                    patch: 0,
                }) > Version::parse(&current.version).unwrap_or(Version {
                    major: 0,
                    minor: 0,
                    patch: 0,
                })
            }
        };
        if replace {
            latest.insert(package.name.as_str(), package);
        }
    }
    latest
}

/// Search an index by case-insensitive substring over the latest
/// non-yanked entry's name, keywords, and description. Ranking is
/// deterministic: official packages first, then exact-name matches,
/// name substrings, keyword matches, and description matches, with
/// name as the tiebreak. Packages whose versions are all yanked
/// never appear. An empty query matches every package. Pure: no I/O.
pub fn search_registry_index(index: &[RegistryPackage], query: &str) -> Vec<RegistryPackage> {
    let query = query.trim().to_ascii_lowercase();
    let mut hits: Vec<(bool, u8, RegistryPackage)> = Vec::new();
    for package in latest_non_yanked_by_name(index).into_values() {
        let rank = if query.is_empty() || package.name.to_ascii_lowercase() == query {
            Some(0)
        } else if package.name.to_ascii_lowercase().contains(&query) {
            Some(1)
        } else if package
            .keywords
            .iter()
            .any(|keyword| keyword.to_ascii_lowercase().contains(&query))
        {
            Some(2)
        } else if package
            .description
            .as_deref()
            .is_some_and(|description| description.to_ascii_lowercase().contains(&query))
        {
            Some(3)
        } else {
            None
        };
        if let Some(rank) = rank {
            hits.push((package.official, rank, package.clone()));
        }
    }
    hits.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| left.1.cmp(&right.1))
            .then_with(|| left.2.name.cmp(&right.2.name))
    });
    hits.into_iter().map(|(_, _, package)| package).collect()
}

/// All index entries for one package name, newest version first,
/// yanked entries included (callers mark them). Empty when the name
/// is not in the index. Pure: no I/O.
pub fn registry_package_versions(index: &[RegistryPackage], name: &str) -> Vec<RegistryPackage> {
    let mut versions: Vec<RegistryPackage> = index
        .iter()
        .filter(|package| package.name == name)
        .cloned()
        .collect();
    versions.sort_by(|left, right| {
        Version::parse(&right.version)
            .unwrap_or(Version {
                major: 0,
                minor: 0,
                patch: 0,
            })
            .cmp(&Version::parse(&left.version).unwrap_or(Version {
                major: 0,
                minor: 0,
                patch: 0,
            }))
            .then_with(|| left.version.cmp(&right.version))
    });
    versions
}

/// Latest non-yanked entry for one package name, if any. Pure.
pub fn latest_registry_package(index: &[RegistryPackage], name: &str) -> Option<RegistryPackage> {
    latest_non_yanked_by_name(index)
        .get(name)
        .map(|package| (*package).clone())
}

/// Check whether a concrete version satisfies a requirement without applying
/// yanked-release selection policy. Locked installs use this semantic check
/// while allowing an already-cached yanked artifact.
pub fn version_satisfies_requirement(version: &str, requirement: &str) -> Result<bool, String> {
    let version = Version::parse(version)?;
    Ok(VersionRequirement::parse(requirement)?.matches(version))
}

/// Resolve registry dependency requirements recursively.
///
/// Requirements for each package name are accumulated across the whole
/// graph before a version is chosen, and selection backtracks: when the
/// highest candidate for a name makes a later requirement unsatisfiable,
/// the next candidate is tried, so a requirement set with any valid
/// one-version-per-name solution resolves. Candidates are tried highest
/// first and names are visited in lexical order, so the result is
/// deterministic and independent of index entry order. Yanked releases
/// are never selected. Cycles and genuinely incompatible requirements
/// produce deterministic diagnostics.
pub fn resolve_dependency_graph(
    index: &[RegistryPackage],
    roots: &BTreeMap<String, String>,
) -> Result<Vec<RegistryPackage>, String> {
    let mut constraints: BTreeMap<String, Vec<VersionRequirement>> = BTreeMap::new();
    for (name, requirement) in roots {
        constraints
            .entry(name.clone())
            .or_default()
            .push(VersionRequirement::parse(requirement)?);
    }
    let mut budget = RESOLVER_SEARCH_BUDGET;
    let selected = search_dependency_graph(
        index,
        &constraints,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &mut budget,
    )?;
    Ok(selected.into_values().collect())
}

/// Upper bound on backtracking search nodes. A hostile or pathological
/// index must fail with a deterministic diagnostic instead of searching
/// forever; real graphs resolve in a handful of nodes.
const RESOLVER_SEARCH_BUDGET: usize = 100_000;

fn search_dependency_graph(
    index: &[RegistryPackage],
    constraints: &BTreeMap<String, Vec<VersionRequirement>>,
    selected: &BTreeMap<String, RegistryPackage>,
    edges: &BTreeMap<String, Vec<String>>,
    budget: &mut usize,
) -> Result<BTreeMap<String, RegistryPackage>, String> {
    if *budget == 0 {
        return Err(
            "registry dependency resolution exceeded the search budget;              simplify the requirement graph"
                .to_string(),
        );
    }
    *budget -= 1;
    let Some(name) = constraints
        .keys()
        .find(|name| !selected.contains_key(*name))
    else {
        return Ok(selected.clone());
    };
    let name = name.clone();
    let requirements = &constraints[&name];
    let mut candidates: Vec<(Version, &RegistryPackage)> = index
        .iter()
        .filter(|package| package.name == name && !package.yanked)
        .filter_map(|package| {
            Version::parse(&package.version)
                .ok()
                .filter(|version| {
                    requirements
                        .iter()
                        .all(|requirement| requirement.matches(*version))
                })
                .map(|version| (version, package))
        })
        .collect();
    candidates.sort_by(|(left_version, left), (right_version, right)| {
        right_version
            .cmp(left_version)
            .then_with(|| right.version.cmp(&left.version))
    });
    if candidates.is_empty() {
        return Err(no_candidate_diagnostic(index, &name, requirements));
    }
    let mut first_error: Option<String> = None;
    for (_, candidate) in candidates {
        let mut next_constraints = constraints.clone();
        let mut next_selected = selected.clone();
        let mut next_edges = edges.clone();
        next_selected.insert(name.clone(), candidate.clone());
        let mut branch_error: Option<String> = None;
        for (dependency_name, dependency_requirement) in &candidate.dependencies {
            let parsed = VersionRequirement::parse(dependency_requirement)?;
            if let Some(existing) = next_selected.get(dependency_name) {
                let version = Version::parse(&existing.version)?;
                if !parsed.matches(version) {
                    branch_error = Some(format!(
                        "registry dependency version conflict for {dependency_name}: selected {} does not satisfy {dependency_requirement}",
                        existing.version
                    ));
                    break;
                }
            }
            if let Some(cycle) = dependency_cycle(&next_edges, &name, dependency_name) {
                branch_error = Some(format!(
                    "registry dependency cycle detected: {}",
                    cycle.join(" -> ")
                ));
                break;
            }
            next_edges
                .entry(name.clone())
                .or_default()
                .push(dependency_name.clone());
            let entry = next_constraints.entry(dependency_name.clone()).or_default();
            if !entry.iter().any(|known| known.display == parsed.display) {
                entry.push(parsed);
            }
        }
        let result = match branch_error {
            Some(error) => Err(error),
            None => search_dependency_graph(
                index,
                &next_constraints,
                &next_selected,
                &next_edges,
                budget,
            ),
        };
        match result {
            Ok(resolved) => return Ok(resolved),
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
    }
    Err(first_error
        .unwrap_or_else(|| format!("registry package does not satisfy requirement: {name}")))
}

/// If adding edge `from -> to` closes a cycle, return the cycle path
/// (`to -> ... -> from -> to`); otherwise `None`.
fn dependency_cycle(
    edges: &BTreeMap<String, Vec<String>>,
    from: &str,
    to: &str,
) -> Option<Vec<String>> {
    if from == to {
        return Some(vec![from.to_string(), to.to_string()]);
    }
    // Depth-first search for a path from `to` back to `from`.
    fn reach(
        edges: &BTreeMap<String, Vec<String>>,
        current: &str,
        target: &str,
        path: &mut Vec<String>,
        seen: &mut std::collections::BTreeSet<String>,
    ) -> bool {
        if current == target {
            return true;
        }
        if !seen.insert(current.to_string()) {
            return false;
        }
        if let Some(next) = edges.get(current) {
            for name in next {
                path.push(name.clone());
                if reach(edges, name, target, path, seen) {
                    return true;
                }
                path.pop();
            }
        }
        false
    }
    let mut path = vec![to.to_string()];
    let mut seen = std::collections::BTreeSet::new();
    if reach(edges, to, from, &mut path, &mut seen) {
        path.push(to.to_string());
        Some(path)
    } else {
        None
    }
}

/// Diagnostic when no non-yanked candidate satisfies every accumulated
/// requirement for `name`. Preserves the historical conflict wording:
/// the highest version satisfying all but the last requirement is named
/// against that last requirement.
fn no_candidate_diagnostic(
    index: &[RegistryPackage],
    name: &str,
    requirements: &[VersionRequirement],
) -> String {
    let joined = requirements
        .iter()
        .map(|requirement| requirement.display.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let matching_yanked = index
        .iter()
        .filter(|package| package.name == name && package.yanked)
        .filter_map(|package| Version::parse(&package.version).ok())
        .any(|version| {
            requirements
                .iter()
                .all(|requirement| requirement.matches(version))
        });
    if matching_yanked {
        return format!("all matching registry packages are yanked: {name} {joined}");
    }
    if requirements.len() > 1 {
        let (last, earlier) = requirements.split_last().unwrap();
        let highest_earlier = index
            .iter()
            .filter(|package| package.name == name && !package.yanked)
            .filter_map(|package| {
                Version::parse(&package.version)
                    .ok()
                    .filter(|version| {
                        earlier
                            .iter()
                            .all(|requirement| requirement.matches(*version))
                    })
                    .map(|version| (version, package))
            })
            .max_by(|(left_version, left), (right_version, right)| {
                left_version
                    .cmp(right_version)
                    .then_with(|| left.version.cmp(&right.version))
            });
        if let Some((version, package)) = highest_earlier {
            if !last.matches(version) {
                return format!(
                    "registry dependency version conflict for {name}: selected {} does not satisfy {}",
                    package.version, last.display
                );
            }
        }
    }
    format!("registry package does not satisfy requirement: {name} {joined}")
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Version {
    major: u64,
    minor: u64,
    patch: u64,
}

impl Version {
    fn parse(raw: &str) -> Result<Self, String> {
        let core = raw.split(['-', '+']).next().unwrap_or(raw);
        let parts = core.split('.').collect::<Vec<_>>();
        if parts.is_empty() || parts.len() > 3 || parts.iter().any(|part| part.is_empty()) {
            return Err(format!("invalid registry version: {raw}"));
        }
        let mut values = parts
            .iter()
            .map(|part| {
                part.parse::<u64>()
                    .map_err(|_| format!("invalid registry version: {raw}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        while values.len() < 3 {
            values.push(0);
        }
        Ok(Self {
            major: values[0],
            minor: values[1],
            patch: values[2],
        })
    }
}

#[derive(Clone, Debug)]
struct VersionRequirement {
    clauses: Vec<VersionClause>,
    display: String,
}

#[derive(Clone, Copy, Debug)]
enum VersionClause {
    Exact(Version),
    Greater(Version),
    GreaterOrEqual(Version),
    Less(Version),
    LessOrEqual(Version),
}

impl VersionRequirement {
    fn parse(raw: &str) -> Result<Self, String> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err("registry version requirement must not be empty".to_string());
        }
        let mut clauses = Vec::new();
        for token in raw
            .split(',')
            .map(str::trim)
            .filter(|token| !token.is_empty())
        {
            let (operator, version_text) = if let Some(value) = token.strip_prefix(">=") {
                (">=", value)
            } else if let Some(value) = token.strip_prefix("<=") {
                ("<=", value)
            } else if let Some(value) = token.strip_prefix('>') {
                (">", value)
            } else if let Some(value) = token.strip_prefix('<') {
                ("<", value)
            } else if let Some(value) = token.strip_prefix('^') {
                let version = Version::parse(value.trim())?;
                clauses.push(VersionClause::GreaterOrEqual(version));
                clauses.push(VersionClause::Less(Self::caret_upper(version)));
                continue;
            } else if let Some(value) = token.strip_prefix('~') {
                let version = Version::parse(value.trim())?;
                clauses.push(VersionClause::GreaterOrEqual(version));
                clauses.push(VersionClause::Less(Self::tilde_upper(version)));
                continue;
            } else {
                ("", token)
            };
            let version_text = version_text.trim();
            let version = Version::parse(version_text)?;
            clauses.push(match operator {
                ">" => VersionClause::Greater(version),
                ">=" => VersionClause::GreaterOrEqual(version),
                "<" => VersionClause::Less(version),
                "<=" => VersionClause::LessOrEqual(version),
                _ => VersionClause::Exact(version),
            });
        }
        if clauses.is_empty() {
            return Err(format!("invalid registry version requirement: {raw}"));
        }
        Ok(Self {
            clauses,
            display: raw.to_string(),
        })
    }

    fn matches(&self, version: Version) -> bool {
        self.clauses.iter().all(|clause| match clause {
            VersionClause::Exact(expected) => version == *expected,
            VersionClause::Greater(expected) => version > *expected,
            VersionClause::GreaterOrEqual(expected) => version >= *expected,
            VersionClause::Less(expected) => version < *expected,
            VersionClause::LessOrEqual(expected) => version <= *expected,
        })
    }

    fn caret_upper(version: Version) -> Version {
        if version.major > 0 {
            Version {
                major: version.major + 1,
                minor: 0,
                patch: 0,
            }
        } else if version.minor > 0 {
            Version {
                major: 0,
                minor: version.minor + 1,
                patch: 0,
            }
        } else {
            Version {
                major: 0,
                minor: 0,
                patch: version.patch + 1,
            }
        }
    }

    fn tilde_upper(version: Version) -> Version {
        Version {
            major: version.major,
            minor: version.minor + 1,
            patch: 0,
        }
    }
}

impl std::fmt::Display for VersionRequirement {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.display)
    }
}

pub fn cache_package(
    source: &Path,
    cache_root: &Path,
    package: &RegistryPackage,
) -> Result<PathBuf, String> {
    let bytes = fs::read(source).map_err(|e| format!("package source read failed: {e}"))?;
    cache_bytes(&bytes, cache_root, package)
}

/// Fetch and cache an artifact from a local or HTTP(S) source after verifying SHA-256.
pub fn cache_package_source(
    source: &str,
    cache_root: &Path,
    package: &RegistryPackage,
) -> Result<PathBuf, String> {
    cache_package_source_with_credentials(
        source,
        cache_root,
        package,
        &RegistryCredentialStore::new(),
    )
}

pub fn cache_package_source_with_credentials(
    source: &str,
    cache_root: &Path,
    package: &RegistryPackage,
    credentials: &RegistryCredentialStore,
) -> Result<PathBuf, String> {
    cache_bytes(
        &fetch_source_with_credentials(source, credentials)?,
        cache_root,
        package,
    )
}

fn cache_bytes(
    bytes: &[u8],
    cache_root: &Path,
    package: &RegistryPackage,
) -> Result<PathBuf, String> {
    validate_package_identity(package)?;
    let actual = sha256_hex(bytes);
    if actual != package.checksum {
        return Err(format!(
            "package checksum mismatch for {} {}: expected {}, got {}",
            package.name, package.version, package.checksum, actual
        ));
    }
    let directory = cache_root.join(&package.name).join(&package.version);
    fs::create_dir_all(&directory).map_err(|e| format!("package cache directory failed: {e}"))?;
    let destination = directory.join(format!("{}.pkg", package.checksum));
    let temporary = directory.join(format!("{}.pkg.tmp", package.checksum));
    fs::write(&temporary, bytes).map_err(|e| format!("package cache write failed: {e}"))?;
    fs::rename(&temporary, &destination)
        .map_err(|e| format!("package cache commit failed: {e}"))?;
    Ok(destination)
}

pub fn verify_cached_package(path: &Path, package: &RegistryPackage) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| format!("cached package read failed: {e}"))?;
    let actual = sha256_hex(&bytes);
    if actual != package.checksum {
        return Err(format!(
            "cached package checksum mismatch for {} {}: expected {}, got {}",
            package.name, package.version, package.checksum, actual
        ));
    }
    Ok(())
}

fn parse_package(value: &Value) -> Result<RegistryPackage, String> {
    let name = required_string(value, "name")?;
    let version = required_string(value, "version")?;
    let source = required_string(value, "source")?;
    let checksum = required_string(value, "checksum")?.to_ascii_lowercase();
    if !is_sha256(&checksum) {
        return Err(format!("registry checksum is invalid for {name} {version}"));
    }
    let yanked = match value.get("yanked") {
        None => false,
        Some(raw) => raw.as_bool().ok_or_else(|| {
            format!("registry yanked field must be a boolean for {name} {version}")
        })?,
    };
    let dependencies = parse_registry_dependencies(value, &name, &version)?;
    let description = optional_metadata_string(value, "description", 1024, &name, &version)?;
    let license = optional_metadata_string(value, "license", 128, &name, &version)?;
    let repository = optional_metadata_string(value, "repository", 2048, &name, &version)?;
    let keywords = optional_metadata_strings(value, "keywords", 32, 64, &name, &version)?;
    let permissions = parse_package_permissions(value, &name, &version)?;
    let official = match value.get("official") {
        None | Some(Value::Null) => false,
        Some(raw) => raw.as_bool().ok_or_else(|| {
            format!("registry official field must be a boolean for {name} {version}")
        })?,
    };
    let package = RegistryPackage {
        name,
        version,
        source,
        checksum,
        yanked,
        dependencies,
        description,
        license,
        repository,
        keywords,
        permissions,
        official,
    };
    validate_package_identity(&package)?;
    Ok(package)
}

fn parse_registry_dependencies(
    value: &Value,
    package_name: &str,
    package_version: &str,
) -> Result<BTreeMap<String, String>, String> {
    let Some(raw_dependencies) = value.get("dependencies") else {
        return Ok(BTreeMap::new());
    };
    let object = raw_dependencies.as_object().ok_or_else(|| {
        format!("registry dependencies for {package_name} {package_version} must be an object")
    })?;
    let mut dependencies = BTreeMap::new();
    for (name, requirement) in object {
        validate_package_name(name).map_err(|error| {
            format!("registry dependency in {package_name} {package_version}: {error}")
        })?;
        let requirement = requirement.as_str().ok_or_else(|| {
            format!(
                "registry dependency `{name}` in {package_name} {package_version} must be a string"
            )
        })?;
        VersionRequirement::parse(requirement).map_err(|error| {
            format!("registry dependency `{name}` in {package_name} {package_version}: {error}")
        })?;
        if dependencies
            .insert(name.clone(), requirement.to_string())
            .is_some()
        {
            return Err(format!(
                "duplicate registry dependency `{name}` in {package_name} {package_version}"
            ));
        }
    }
    Ok(dependencies)
}

/// Optional metadata string: absent/`null`/empty means `None`
/// (back-compat with pre-metadata indexes); a present non-string or
/// over-long value is rejected rather than silently dropped.
fn optional_metadata_string(
    value: &Value,
    field: &str,
    max_len: usize,
    package_name: &str,
    package_version: &str,
) -> Result<Option<String>, String> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(raw) => {
            let text = raw.as_str().ok_or_else(|| {
                format!(
                    "registry {field} field must be a string for {package_name} {package_version}"
                )
            })?;
            let text = text.trim();
            if text.is_empty() {
                return Ok(None);
            }
            if text.len() > max_len || text.chars().any(char::is_control) {
                return Err(format!(
                    "registry {field} field is too long or contains control characters for {package_name} {package_version}"
                ));
            }
            Ok(Some(text.to_string()))
        }
    }
}

/// Optional metadata string list (`keywords`): absent/`null` means
/// empty; entries must be non-empty bounded strings. The result is
/// sorted and de-duplicated so display and JSON output are stable.
fn optional_metadata_strings(
    value: &Value,
    field: &str,
    max_entries: usize,
    max_len: usize,
    package_name: &str,
    package_version: &str,
) -> Result<Vec<String>, String> {
    let Some(raw) = value.get(field) else {
        return Ok(Vec::new());
    };
    if raw.is_null() {
        return Ok(Vec::new());
    }
    let entries = raw.as_array().ok_or_else(|| {
        format!("registry {field} field must be an array for {package_name} {package_version}")
    })?;
    if entries.len() > max_entries {
        return Err(format!(
            "registry {field} field has too many entries for {package_name} {package_version}"
        ));
    }
    let mut values = Vec::new();
    for entry in entries {
        let text = entry.as_str().map(str::trim).filter(|text| {
            !text.is_empty() && text.len() <= max_len && !text.chars().any(char::is_control)
        });
        let Some(text) = text else {
            return Err(format!(
                "registry {field} entries must be non-empty strings for {package_name} {package_version}"
            ));
        };
        values.push(text.to_string());
    }
    values.sort();
    values.dedup();
    Ok(values)
}

/// Declared package permissions: absent/`null` means none declared.
/// Every present entry must be in [`KNOWN_PACKAGE_PERMISSIONS`];
/// unknown permissions fail the whole index parse instead of being
/// ignored, so they can never be granted by accident.
fn parse_package_permissions(
    value: &Value,
    package_name: &str,
    package_version: &str,
) -> Result<Vec<String>, String> {
    let permissions =
        optional_metadata_strings(value, "permissions", 16, 64, package_name, package_version)?;
    for permission in &permissions {
        if !KNOWN_PACKAGE_PERMISSIONS.contains(&permission.as_str()) {
            return Err(format!(
                "registry package {package_name} {package_version} declares unknown permission `{permission}`; known permissions: {}",
                KNOWN_PACKAGE_PERMISSIONS.join(", ")
            ));
        }
    }
    Ok(permissions)
}

fn required_string(value: &Value, field: &str) -> Result<String, String> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("registry package field '{field}' must be a non-empty string"))
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}

/// Publish a verified package archive to a registry endpoint.
/// The endpoint receives the archive as the request body and package identity
/// as stable headers; authentication is supplied through `ZEPA_REGISTRY_TOKEN`.
pub fn publish_package(
    registry_url: &str,
    archive: &Path,
    package: &RegistryPackage,
    token: Option<&str>,
) -> Result<(), String> {
    let pinned_agent = restricted_registry_agent(
        registry_url,
        crate::env_compat::env_var("ZEPA_UNTRUSTED").as_deref() == Ok("1"),
    )?;
    let agent = pinned_agent.unwrap_or_else(|| ureq::builder().redirects(0).build());
    publish_package_with_agent(&agent, registry_url, archive, package, token)
}

fn publish_package_with_agent(
    agent: &ureq::Agent,
    registry_url: &str,
    archive: &Path,
    package: &RegistryPackage,
    token: Option<&str>,
) -> Result<(), String> {
    require_secure_transport(registry_url)?;
    let token = resolve_registry_token(registry_url, token, &RegistryCredentialStore::new())?;
    let bytes = fs::read(archive).map_err(|e| format!("package archive read failed: {e}"))?;
    let actual = sha256_hex(&bytes);
    if actual != package.checksum {
        return Err(format!(
            "publish checksum mismatch for {} {}: expected {}, got {}",
            package.name, package.version, package.checksum, actual
        ));
    }
    let mut request = agent
        .post(registry_url)
        .set("Content-Type", "application/octet-stream")
        .set("X-Zepa-Package-Name", &package.name)
        .set("X-Zepa-Package-Version", &package.version)
        .set("X-Zepa-Package-Checksum", &package.checksum)
        // Legacy headers for pre-rename registry servers (dual-send).
        .set("X-Zap-Package-Name", &package.name)
        .set("X-Zap-Package-Version", &package.version)
        .set("X-Zap-Package-Checksum", &package.checksum);
    if let Some(token) = token.as_deref() {
        request = request.set("Authorization", &format!("Bearer {token}"));
    }
    let response = request.send_bytes(&bytes).map_err(|error| {
        let message = match error {
            ureq::Error::Status(status, _) => {
                registry_auth_failure_message(status, registry_url, token.as_deref())
                    .unwrap_or_else(|| format!("registry publish failed with HTTP {status}"))
            }
            other => format!("registry publish failed: {other}"),
        };
        redact_registry_secret(&message, token.as_deref())
    })?;
    if !(200..300).contains(&response.status()) {
        return Err(registry_auth_failure_message(
            response.status(),
            registry_url,
            token.as_deref(),
        )
        .unwrap_or_else(|| format!("registry publish failed with HTTP {}", response.status())));
    }
    Ok(())
}

/// Persist a verified package into a registry directory using a bearer token.
/// This models the server-side publish boundary without requiring a network server:
/// artifacts and the signed index are committed atomically to disk.
#[allow(dead_code)]
pub fn persist_registry_package(
    registry_root: &Path,
    archive: &Path,
    package: &RegistryPackage,
    token: Option<&str>,
    signing_secret: &[u8],
) -> Result<PathBuf, String> {
    if match token {
        None => true,
        Some(value) => value.trim().is_empty(),
    } {
        return Err("registry persistence requires an authentication token".to_string());
    }
    if signing_secret.is_empty() {
        return Err("registry persistence requires a signing secret".to_string());
    }
    let bytes = fs::read(archive).map_err(|e| format!("package archive read failed: {e}"))?;
    let actual = sha256_hex(&bytes);
    if actual != package.checksum {
        return Err(format!(
            "publish checksum mismatch for {} {}: expected {}, got {}",
            package.name, package.version, package.checksum, actual
        ));
    }

    let artifact_root = registry_root.join("packages");
    let artifact_path = package_cache_path(&artifact_root, package);
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("registry package directory failed: {e}"))?;
    }
    let artifact_tmp = artifact_path.with_extension("pkg.tmp");
    fs::write(&artifact_tmp, &bytes).map_err(|e| format!("registry package write failed: {e}"))?;
    fs::rename(&artifact_tmp, &artifact_path)
        .map_err(|e| format!("registry package commit failed: {e}"))?;

    let index_path = registry_root.join("index.json");
    let mut packages = if index_path.exists() {
        read_index(&index_path)?
    } else {
        Vec::new()
    };
    if let Some(existing) = packages
        .iter_mut()
        .find(|entry| entry.name == package.name && entry.version == package.version)
    {
        if existing.checksum != package.checksum {
            return Err(format!(
                "registry package already exists with a different checksum: {} {}",
                package.name, package.version
            ));
        }
        *existing = package.clone();
    } else {
        packages.push(package.clone());
    }
    packages.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| {
                Version::parse(&left.version)
                    .ok()
                    .cmp(&Version::parse(&right.version).ok())
            })
            .then_with(|| left.version.cmp(&right.version))
    });
    let package_values = packages
        .iter()
        .map(|entry| {
            let mut object = serde_json::json!({
                "name": entry.name,
                "version": entry.version,
                "source": entry.source,
                "checksum": entry.checksum,
                "yanked": entry.yanked,
                "dependencies": entry.dependencies,
                "keywords": entry.keywords,
                "permissions": entry.permissions,
                "official": entry.official,
            });
            if let Some(description) = &entry.description {
                object["description"] = serde_json::json!(description);
            }
            if let Some(license) = &entry.license {
                object["license"] = serde_json::json!(license);
            }
            if let Some(repository) = &entry.repository {
                object["repository"] = serde_json::json!(repository);
            }
            object
        })
        .collect::<Vec<_>>();
    let package_array = Value::Array(package_values);
    let canonical = serde_json::to_vec(&package_array)
        .map_err(|e| format!("registry index canonicalization failed: {e}"))?;
    let index = serde_json::json!({
        "signature": hmac_sha256_hex(signing_secret, &canonical),
        "packages": package_array,
    });
    let index_tmp = index_path.with_extension("json.tmp");
    let index_bytes = serde_json::to_vec_pretty(&index)
        .map_err(|e| format!("registry index serialization failed: {e}"))?;
    fs::write(&index_tmp, index_bytes).map_err(|e| format!("registry index write failed: {e}"))?;
    fs::rename(&index_tmp, &index_path)
        .map_err(|e| format!("registry index commit failed: {e}"))?;
    Ok(artifact_path)
}

/// Hard limits for the built-in registry service request parser.
const REGISTRY_SERVICE_MAX_HEADERS: usize = 64 * 1024;
const REGISTRY_SERVICE_MAX_BODY: usize = 16 * 1024 * 1024;
const REGISTRY_CLIENT_MAX_RESPONSE: usize = 16 * 1024 * 1024;
const REGISTRY_CLIENT_TIMEOUT: Duration = Duration::from_secs(5);
const REGISTRY_SERVICE_WORKERS: usize = 8;
const REGISTRY_SERVICE_QUEUE: usize = 32;

/// Serve a small authenticated HTTP registry endpoint using only the standard
/// library. The listener is non-blocking and exits when `stop` is cancelled.
/// `POST /publish` persists an authenticated package and atomically rewrites the
/// signed index; `GET /index.json` and safe `/packages/...` paths serve artifacts.
#[allow(dead_code)]
pub fn serve_registry(
    bind: &str,
    registry_root: PathBuf,
    token: String,
    signing_secret: Vec<u8>,
    stop: Arc<AtomicBool>,
) -> Result<(), String> {
    if token.trim().is_empty() {
        return Err("registry service requires a non-empty authentication token".to_string());
    }
    if signing_secret.is_empty() {
        return Err("registry service requires a non-empty signing secret".to_string());
    }
    fs::create_dir_all(&registry_root)
        .map_err(|error| format!("registry service root failed: {error}"))?;
    let listener = TcpListener::bind(bind)
        .map_err(|error| format!("registry service bind failed: {error}"))?;
    serve_registry_listener(listener, registry_root, token, signing_secret, stop)
}

struct RegistryServiceConfig {
    registry_root: PathBuf,
    token: String,
    signing_secret: Vec<u8>,
    publish_lock: Mutex<()>,
}

fn serve_registry_listener(
    listener: TcpListener,
    registry_root: PathBuf,
    token: String,
    signing_secret: Vec<u8>,
    stop: Arc<AtomicBool>,
) -> Result<(), String> {
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("registry service non-blocking setup failed: {error}"))?;
    let config = Arc::new(RegistryServiceConfig {
        registry_root,
        token,
        signing_secret,
        publish_lock: Mutex::new(()),
    });
    let (sender, receiver) = mpsc::sync_channel(REGISTRY_SERVICE_QUEUE);
    let receiver = Arc::new(Mutex::new(receiver));
    let mut workers = Vec::with_capacity(REGISTRY_SERVICE_WORKERS);
    for _ in 0..REGISTRY_SERVICE_WORKERS {
        let worker_receiver = Arc::clone(&receiver);
        let worker_config = Arc::clone(&config);
        let worker_stop = Arc::clone(&stop);
        workers.push(std::thread::spawn(move || loop {
            if worker_stop.load(Ordering::Acquire) {
                break;
            }
            let stream = match worker_receiver.lock() {
                Ok(queue) => queue.recv_timeout(Duration::from_millis(100)),
                Err(_) => break,
            };
            match stream {
                Ok(stream) => {
                    let _ = handle_registry_connection(stream, &worker_config);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }));
    }

    let accept_result = loop {
        if stop.load(Ordering::Acquire) {
            break Ok(());
        }
        match listener.accept() {
            Ok((stream, _)) => match sender.try_send(stream) {
                Ok(()) => {}
                Err(mpsc::TrySendError::Full(mut returned_stream)) => {
                    let _ = write_registry_response(
                        &mut returned_stream,
                        503,
                        b"registry service busy",
                    );
                }
                Err(mpsc::TrySendError::Disconnected(_)) => {
                    break Err("registry service worker queue disconnected".to_string());
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(error) => break Err(format!("registry service accept failed: {error}")),
        }
    };

    stop.store(true, Ordering::Release);
    drop(sender);
    for worker in workers {
        if worker.join().is_err() {
            return Err("registry service worker panicked".to_string());
        }
    }
    accept_result
}

/// A managed registry service suitable for local deployment and integration
/// tests. Dropping it does not silently leave a worker running; call `stop` to
/// request shutdown and join the service thread.
#[allow(dead_code)]
pub struct RegistryService {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<Result<(), String>>>,
}

#[allow(dead_code)]
impl RegistryService {
    pub fn start(
        bind: &str,
        registry_root: PathBuf,
        token: String,
        signing_secret: Vec<u8>,
    ) -> Result<Self, String> {
        if token.trim().is_empty() {
            return Err("registry service requires a non-empty authentication token".to_string());
        }
        if signing_secret.is_empty() {
            return Err("registry service requires a non-empty signing secret".to_string());
        }
        fs::create_dir_all(&registry_root)
            .map_err(|error| format!("registry service root failed: {error}"))?;
        let listener = TcpListener::bind(bind)
            .map_err(|error| format!("registry service bind failed: {error}"))?;
        let address = listener
            .local_addr()
            .map_err(|error| format!("registry service address failed: {error}"))?;
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let join = std::thread::spawn(move || {
            serve_registry_listener(listener, registry_root, token, signing_secret, worker_stop)
        });
        Ok(Self {
            address,
            stop,
            join: Some(join),
        })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn stop(mut self) -> Result<(), String> {
        self.stop.store(true, Ordering::Release);
        self.join
            .take()
            .ok_or_else(|| "registry service already stopped".to_string())?
            .join()
            .map_err(|_| "registry service worker panicked".to_string())?
    }
}

impl Drop for RegistryService {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn handle_registry_connection(
    mut stream: TcpStream,
    config: &RegistryServiceConfig,
) -> Result<(), String> {
    // The listener is intentionally non-blocking for its accept loop. Some
    // Unix targets can propagate that mode to accepted sockets, so normalize
    // each connection before the request parser performs blocking reads.
    stream
        .set_nonblocking(false)
        .map_err(|error| format!("registry connection blocking-mode setup failed: {error}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|error| format!("registry connection timeout failed: {error}"))?;
    let registry_root = &config.registry_root;
    let token = config.token.as_str();
    let signing_secret = config.signing_secret.as_slice();
    let mut request = Vec::new();
    let mut buffer = [0_u8; 4096];
    let header_end = loop {
        let count = stream
            .read(&mut buffer)
            .map_err(|error| format!("registry request read failed: {error}"))?;
        if count == 0 {
            return Err("registry request ended before headers".to_string());
        }
        request.extend_from_slice(&buffer[..count]);
        if request.len() > REGISTRY_SERVICE_MAX_HEADERS + REGISTRY_SERVICE_MAX_BODY {
            return write_registry_response(&mut stream, 413, b"request too large");
        }
        if let Some(position) = request.windows(4).position(|window| window == b"\r\n\r\n") {
            break position + 4;
        }
        if request.len() > REGISTRY_SERVICE_MAX_HEADERS {
            return write_registry_response(&mut stream, 431, b"request headers too large");
        }
    };
    let header_text = std::str::from_utf8(&request[..header_end])
        .map_err(|_| "registry request headers are not UTF-8".to_string())?;
    let mut lines = header_text.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| "registry request line is missing".to_string())?;
    let mut request_parts = request_line.split_whitespace();
    let method = request_parts.next().unwrap_or_default().to_owned();
    let path = request_parts.next().unwrap_or_default().to_owned();
    let mut content_length = 0_usize;
    let mut authorization = None;
    let mut package_name = None;
    let mut package_version = None;
    let mut package_checksum = None;
    for line in lines {
        if line.is_empty() {
            break;
        }
        let Some((name, value)) = line.split_once(':') else {
            return write_registry_response(&mut stream, 400, b"malformed header");
        };
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "content-length" => {
                content_length = value
                    .parse()
                    .map_err(|_| "invalid content length".to_string())?;
            }
            "authorization" => authorization = Some(value.to_string()),
            "x-zepa-package-name" | "x-zap-package-name" => package_name = Some(value.to_string()),
            "x-zepa-package-version" | "x-zap-package-version" => {
                package_version = Some(value.to_string())
            }
            "x-zepa-package-checksum" | "x-zap-package-checksum" => {
                package_checksum = Some(value.to_string())
            }
            _ => {}
        }
    }
    if content_length > REGISTRY_SERVICE_MAX_BODY {
        return write_registry_response(&mut stream, 413, b"request body too large");
    }
    while request.len() - header_end < content_length {
        let count = stream
            .read(&mut buffer)
            .map_err(|error| format!("registry request body read failed: {error}"))?;
        if count == 0 {
            return write_registry_response(&mut stream, 400, b"request body is incomplete");
        }
        request.extend_from_slice(&buffer[..count]);
    }
    if method == "GET" && path == "/healthz" {
        return write_registry_response(&mut stream, 200, b"ok\n");
    }
    if method == "GET" && path == "/readyz" {
        let (status, body) = if registry_root.is_dir() {
            (200, b"ready\n".as_slice())
        } else {
            (503, b"not ready\n".as_slice())
        };
        return write_registry_response(&mut stream, status, body);
    }
    let authorized = authorization
        .as_deref()
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(|candidate| constant_time_equal(candidate.as_bytes(), token.as_bytes()))
        .unwrap_or(false);
    if !authorized {
        return write_registry_response(&mut stream, 401, b"registry authentication failed");
    }
    match method.as_str() {
        "POST" if path == "/publish" || path == "/" => {
            let name = package_name.ok_or_else(|| "package name header is missing".to_string())?;
            let version =
                package_version.ok_or_else(|| "package version header is missing".to_string())?;
            let checksum =
                package_checksum.ok_or_else(|| "package checksum header is missing".to_string())?;
            if !is_safe_registry_segment(&name) || !is_safe_registry_segment(&version) {
                return write_registry_response(&mut stream, 400, b"invalid package identity");
            }
            let body = request[header_end..header_end + content_length].to_vec();
            let package = RegistryPackage {
                name,
                version,
                source: path.to_string(),
                checksum,
                yanked: false,
                dependencies: BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            };
            let _publish_guard = config
                .publish_lock
                .lock()
                .map_err(|_| "registry publish lock poisoned".to_string())?;
            let temporary = registry_root.join(".zepa-registry-request.pkg");
            fs::write(&temporary, body)
                .map_err(|error| format!("registry request staging failed: {error}"))?;
            let result = persist_registry_package(
                registry_root,
                &temporary,
                &package,
                Some(token),
                signing_secret,
            );
            let _ = fs::remove_file(&temporary);
            match result {
                Ok(_) => write_registry_response(&mut stream, 201, b"published"),
                Err(error) => write_registry_response(&mut stream, 422, error.as_bytes()),
            }
        }
        "GET" => {
            let relative = path.strip_prefix('/').unwrap_or(&path);
            if relative.is_empty() || relative.contains("..") {
                return write_registry_response(&mut stream, 400, b"invalid registry path");
            }
            let requested = registry_root.join(relative);
            if !is_safe_registry_path(registry_root, &requested) {
                return write_registry_response(&mut stream, 400, b"invalid registry path");
            }
            match fs::read(requested) {
                Ok(bytes) => write_registry_response(&mut stream, 200, &bytes),
                Err(_) => write_registry_response(&mut stream, 404, b"not found"),
            }
        }
        _ => write_registry_response(&mut stream, 405, b"method not allowed"),
    }
}

fn write_registry_response(stream: &mut TcpStream, status: u16, body: &[u8]) -> Result<(), String> {
    let reason = match status {
        200 => "OK",
        201 => "Created",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        422 => "Unprocessable Entity",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Error",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .and_then(|_| stream.write_all(body))
    .map_err(|error| format!("registry response write failed: {error}"))
}

fn is_safe_registry_segment(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value != "."
        && value != ".."
        && !value.contains('/')
        && !value.contains('\\')
        && !value.chars().any(|character| character.is_control())
}

fn is_safe_registry_path(root: &Path, requested: &Path) -> bool {
    let relative = requested.strip_prefix(root).ok();
    relative
        .map(|path| {
            path.components()
                .all(|component| matches!(component, Component::Normal(value) if !value.is_empty()))
        })
        .unwrap_or(false)
}

fn fetch_source_with_credentials(
    source: &str,
    credentials: &RegistryCredentialStore,
) -> Result<Vec<u8>, String> {
    let agent = ureq::builder().redirects(0).build();
    fetch_source_with_agent(&agent, source, credentials)
}

fn fetch_source_with_agent(
    agent: &ureq::Agent,
    source: &str,
    credentials: &RegistryCredentialStore,
) -> Result<Vec<u8>, String> {
    fetch_source_with_agent_timeout(agent, source, credentials, REGISTRY_CLIENT_TIMEOUT)
}

fn fetch_source_with_agent_timeout(
    agent: &ureq::Agent,
    source: &str,
    credentials: &RegistryCredentialStore,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let untrusted = crate::env_compat::env_var("ZEPA_UNTRUSTED").as_deref() == Ok("1");
    if let Some(path) = source.strip_prefix("file://") {
        if untrusted {
            return Err(
                "local registry sources are disabled in untrusted mode; use an approved remote registry"
                    .into(),
            );
        }
        return fs::read(path).map_err(|e| format!("registry source read failed: {e}"));
    }
    if source.starts_with("http://") || source.starts_with("https://") {
        require_secure_transport(source)?;
        let pinned_agent = restricted_registry_agent(source, untrusted)?;
        let request_agent = pinned_agent.as_ref().unwrap_or(agent);
        let token = resolve_registry_token(source, None, credentials)?;
        let mut request = request_agent.get(source).timeout(timeout);
        if let Some(token) = token.as_deref() {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let response = request.call().map_err(|error| {
            let message = match error {
                ureq::Error::Status(status, _) => {
                    registry_auth_failure_message(status, source, token.as_deref())
                        .unwrap_or_else(|| format!("registry HTTP fetch failed with HTTP {status}"))
                }
                other => normalize_registry_transport_error("fetch", &other.to_string()),
            };
            redact_registry_secret(&message, token.as_deref())
        })?;
        let expected_length = response
            .header("Content-Length")
            .map(|value| {
                value
                    .parse::<usize>()
                    .map_err(|_| "registry response content length is invalid".to_string())
            })
            .transpose()?;
        if let Some(length) = expected_length {
            if length > REGISTRY_CLIENT_MAX_RESPONSE {
                return Err(format!(
                    "registry response exceeds {REGISTRY_CLIENT_MAX_RESPONSE} bytes"
                ));
            }
        }
        let mut reader = response.into_reader();
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 8192];
        loop {
            let count = reader.read(&mut buffer).map_err(|error| {
                if error.kind() == std::io::ErrorKind::UnexpectedEof {
                    "registry response body truncated".to_string()
                } else if error.kind() == std::io::ErrorKind::TimedOut {
                    "registry response read timed out".to_string()
                } else {
                    format!("registry response read failed: {error}")
                }
            })?;
            if count == 0 {
                break;
            }
            if bytes.len().saturating_add(count) > REGISTRY_CLIENT_MAX_RESPONSE {
                return Err(format!(
                    "registry response exceeds {REGISTRY_CLIENT_MAX_RESPONSE} bytes"
                ));
            }
            bytes.extend_from_slice(&buffer[..count]);
        }
        if let Some(expected_length) = expected_length {
            if bytes.len() != expected_length {
                return Err(format!(
                    "registry response body truncated: expected {} bytes, got {}",
                    expected_length,
                    bytes.len()
                ));
            }
        }
        return Ok(bytes);
    }
    if untrusted {
        return Err(
            "bare local registry sources are disabled in untrusted mode; use an approved remote registry"
                .into(),
        );
    }
    fs::read(source).map_err(|e| format!("registry source read failed: {e}"))
}

fn normalize_registry_transport_error(operation: &str, message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    if lower.contains("timed out") || lower.contains("timeout") {
        format!("registry {operation} timed out")
    } else {
        format!("registry HTTP {operation} failed: {message}")
    }
}

fn restricted_registry_agent(
    source: &str,
    restricted: bool,
) -> Result<Option<ureq::Agent>, String> {
    if !restricted || !(source.starts_with("http://") || source.starts_with("https://")) {
        return Ok(None);
    }
    let origin = normalize_registry_origin(source)?;
    let host = origin
        .host
        .as_deref()
        .ok_or_else(|| "registry URL host is missing".to_string())?;
    let port = origin.port.unwrap_or(match origin.scheme {
        RegistryScheme::Http => 80,
        RegistryScheme::Https => 443,
        RegistryScheme::File => {
            return Err("registry URL is not a network source".to_string());
        }
    });
    let addresses = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|error| format!("registry DNS resolution failed: {error}"))?
        .collect::<Vec<_>>();
    if addresses.is_empty() {
        return Err("registry DNS resolution returned no addresses".to_string());
    }
    for address in &addresses {
        if blocked_registry_network_ip(address.ip()) {
            return Err(format!(
                "registry network destination is blocked in untrusted mode: {}",
                address.ip()
            ));
        }
    }
    Ok(Some(
        ureq::AgentBuilder::new()
            .redirects(0)
            .resolver(move |_netloc: &str| Ok::<Vec<SocketAddr>, std::io::Error>(addresses.clone()))
            .build(),
    ))
}

fn blocked_registry_network_ip(ip: IpAddr) -> bool {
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
                .map(|mapped| blocked_registry_network_ip(IpAddr::V4(mapped)))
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

fn require_secure_transport(source: &str) -> Result<(), String> {
    let origin = normalize_registry_origin(source)?;
    if origin.scheme == RegistryScheme::Http
        && crate::env_compat::env_var("ZEPA_ALLOW_INSECURE_HTTP").as_deref() != Ok("1")
    {
        return Err("insecure HTTP registry transport is disabled; use HTTPS or set ZEPA_ALLOW_INSECURE_HTTP=1 for local fixtures".to_string());
    }
    if !matches!(origin.scheme, RegistryScheme::Http | RegistryScheme::Https) {
        return Err(format!(
            "registry publish requires an HTTP(S) URL: {source}"
        ));
    }
    Ok(())
}

pub fn package_cache_path(cache_root: &Path, package: &RegistryPackage) -> PathBuf {
    cache_root
        .join(&package.name)
        .join(&package.version)
        .join(format!("{}.pkg", package.checksum))
}

pub(crate) fn validate_package_name(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err("package name must not be empty".to_string());
    };
    if !first.is_ascii_alphanumeric()
        || !chars.all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        })
    {
        return Err(format!("invalid package name `{name}`"));
    }
    Ok(())
}

fn validate_package_version(version: &str) -> Result<(), String> {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let parts = core.split('.').collect::<Vec<_>>();
    if parts.is_empty()
        || parts.len() > 3
        || parts.iter().any(|part| {
            part.is_empty()
                || (part.len() > 1 && part.starts_with('0'))
                || !part.bytes().all(|byte| byte.is_ascii_digit())
        })
    {
        return Err(format!("invalid registry version: {version}"));
    }
    if version
        .chars()
        .any(|character| character.is_control() || character == '/' || character == '\\')
    {
        return Err(format!("invalid registry version: {version}"));
    }
    Ok(())
}

fn validate_package_identity(package: &RegistryPackage) -> Result<(), String> {
    validate_package_name(&package.name)?;
    validate_package_version(&package.version)?;
    if package.checksum.len() != 64 || !is_sha256(&package.checksum) {
        return Err(format!(
            "invalid package checksum for {} {}",
            package.name, package.version
        ));
    }
    Ok(())
}

/// A deterministic cache-GC plan and its execution result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheGcReport {
    pub candidates: Vec<PathBuf>,
    pub removed: usize,
    pub dry_run: bool,
}

/// Plan and optionally remove unreferenced package artifacts and temporary files.
/// Candidate paths are traversed and returned in lexical order.
pub fn gc_cache(
    cache_root: &Path,
    referenced: &[RegistryPackage],
    dry_run: bool,
) -> Result<CacheGcReport, String> {
    if !cache_root.exists() {
        return Ok(CacheGcReport {
            candidates: Vec::new(),
            removed: 0,
            dry_run,
        });
    }
    let keep = referenced
        .iter()
        .map(|package| package_cache_path(cache_root, package))
        .collect::<std::collections::BTreeSet<_>>();
    let mut files = Vec::new();
    collect_cache_files(cache_root, &mut files)?;
    files.sort();
    let mut candidates = Vec::new();
    for path in files {
        if path.extension().and_then(|value| value.to_str()) == Some("tmp") || !keep.contains(&path)
        {
            candidates.push(path);
        }
    }
    if !dry_run {
        for path in &candidates {
            fs::remove_file(path).map_err(|e| format!("package cache cleanup failed: {e}"))?;
        }
    }
    Ok(CacheGcReport {
        removed: if dry_run { 0 } else { candidates.len() },
        candidates,
        dry_run,
    })
}

/// Remove unreferenced package artifacts and temporary files from a cache.
#[allow(dead_code)]
pub fn prune_cache(cache_root: &Path, referenced: &[RegistryPackage]) -> Result<usize, String> {
    Ok(gc_cache(cache_root, referenced, false)?.removed)
}

fn collect_cache_files(root: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries = fs::read_dir(root)
        .map_err(|e| format!("package cache read failed: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("package cache read failed: {e}"))?;
    entries.sort_by_key(|entry| entry.path());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            collect_cache_files(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

fn hmac_sha256_hex(secret: &[u8], message: &[u8]) -> String {
    let mut key = secret.to_vec();
    if key.len() > 64 {
        key = Sha256::digest(&key).to_vec();
    }
    key.resize(64, 0);
    let mut inner = vec![0x36; 64];
    let mut outer = vec![0x5c; 64];
    for (index, byte) in key.iter().enumerate() {
        inner[index] ^= byte;
        outer[index] ^= byte;
    }
    let mut inner_input = inner;
    inner_input.extend_from_slice(message);
    let inner_digest = Sha256::digest(&inner_input);
    let mut outer_input = outer;
    outer_input.extend_from_slice(&inner_digest);
    sha256_hex(&outer_input)
}

fn constant_time_equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

#[cfg(test)]
mod tests {
    use super::{
        blocked_registry_network_ip, cache_package, cache_package_source, fetch_source_with_agent,
        fetch_source_with_agent_timeout, find_package, hmac_sha256_hex, is_default_registry_source,
        latest_registry_package, normalize_registry_origin, parse_index_bytes,
        persist_registry_package, prune_cache, publish_package, publish_package_with_agent,
        read_index, read_index_source, read_signed_index, redact_registry_secret,
        registry_auth_failure_message, registry_index_source, registry_package_versions,
        resolve_dependency_graph, resolve_registry_token, restricted_registry_agent,
        search_registry_index, sha256_hex, validate_package_name, verify_cached_package,
        verify_signed_index_bytes, RegistryCredentialStore, RegistryPackage, RegistryScheme,
        RegistryService, TrustedRegistryPolicy, DEFAULT_REGISTRY_INDEX,
    };
    use std::collections::BTreeMap;
    use std::fs;
    use std::io::{Read, Write};
    use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
    use std::path::Path;
    use std::sync::{Arc, Mutex, OnceLock};
    use std::thread;
    use std::time::Duration;

    static ENV_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

    /// Resolve a single root requirement through the production resolver.
    fn resolve_requirement(
        index: &[RegistryPackage],
        name: &str,
        requirement: &str,
    ) -> Result<RegistryPackage, String> {
        let roots = BTreeMap::from([(name.to_string(), requirement.to_string())]);
        resolve_dependency_graph(index, &roots)?
            .into_iter()
            .next()
            .ok_or_else(|| format!("registry package not found: {name}"))
    }

    fn authenticated_tls_fixture(
        method: &'static str,
        expected_token: &'static str,
        response_body: &'static str,
        response_status: &'static str,
    ) -> (String, ureq::Agent, thread::JoinHandle<()>) {
        let rcgen::CertifiedKey { cert, key_pair } =
            rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let certificate_der = cert.der().to_vec();
        let private_key = key_pair.serialize_der();
        let server_certificate = rustls::pki_types::CertificateDer::from(certificate_der.clone());
        let server_key = rustls::pki_types::PrivateKeyDer::Pkcs8(
            rustls::pki_types::PrivatePkcs8KeyDer::from(private_key),
        );
        let server_config = rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(vec![server_certificate.clone()], server_key)
            .unwrap();
        let mut roots = rustls::RootCertStore::empty();
        roots.add(server_certificate).unwrap();
        let client_config = rustls::ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let agent = ureq::builder().tls_config(Arc::new(client_config)).build();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let connection = rustls::ServerConnection::new(Arc::new(server_config)).unwrap();
            let mut tls = rustls::StreamOwned::new(connection, stream);
            let mut request = Vec::new();
            let mut buffer = [0u8; 1024];
            while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                let count = tls.read(&mut buffer).unwrap();
                if count == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..count]);
            }
            let header_end = request
                .windows(4)
                .position(|window| window == b"\r\n\r\n")
                .map(|position| position + 4)
                .unwrap_or(request.len());
            let request_headers = String::from_utf8_lossy(&request[..header_end]);
            let content_length = request_headers
                .lines()
                .find_map(|line| {
                    line.strip_prefix("Content-Length:")
                        .and_then(|value| value.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            let mut body_received = request.len().saturating_sub(header_end);
            while body_received < content_length {
                let count = tls.read(&mut buffer).unwrap();
                if count == 0 {
                    break;
                }
                body_received += count;
            }
            assert!(request_headers.starts_with(method));
            assert!(request_headers
                .lines()
                .any(|line| line == format!("Authorization: Bearer {expected_token}")));
            let response = format!(
                "HTTP/1.1 {response_status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
                response_body.len()
            );
            tls.write_all(response.as_bytes()).unwrap();
            tls.flush().unwrap();
        });
        (
            format!("https://localhost:{}/index.json", address.port()),
            agent,
            handle,
        )
    }

    #[test]
    fn authenticated_https_fetch_sends_bearer_token() {
        let (url, agent, handle) =
            authenticated_tls_fixture("GET", "fixture-token", "[]", "200 OK");
        let mut credentials = RegistryCredentialStore::new();
        credentials.insert(&url, "fixture-token").unwrap();
        let bytes = fetch_source_with_agent(&agent, &url, &credentials).unwrap();
        assert_eq!(bytes, b"[]");
        handle.join().unwrap();
    }

    #[test]
    fn authenticated_https_publish_sends_bearer_token() {
        let (url, agent, handle) =
            authenticated_tls_fixture("POST", "publish-token", "", "201 Created");
        let root =
            std::env::temp_dir().join(format!("zepa-registry-tls-publish-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("source.pkg");
        fs::write(&archive, b"package").unwrap();
        let package = RegistryPackage {
            name: "demo".into(),
            version: "1.0.0".into(),
            source: "demo.pkg".into(),
            checksum: sha256_hex(b"package"),
            yanked: false,
            dependencies: BTreeMap::new(),
            description: None,
            license: None,
            repository: None,
            keywords: Vec::new(),
            permissions: Vec::new(),
            official: false,
        };
        publish_package_with_agent(&agent, &url, &archive, &package, Some("publish-token"))
            .unwrap();
        handle.join().unwrap();
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn credential_store_prefers_the_longest_matching_origin_path() {
        let mut credentials = RegistryCredentialStore::new();
        assert!(credentials
            .insert("https://example.test", "root-token")
            .unwrap());
        assert!(credentials
            .insert("https://example.test/team", "team-token")
            .unwrap());
        assert_eq!(
            credentials
                .resolve("https://example.test/team/package.pkg")
                .unwrap(),
            Some("team-token")
        );
        assert_eq!(
            credentials
                .resolve("https://example.test/other/package.pkg")
                .unwrap(),
            Some("root-token")
        );
        assert_eq!(
            credentials
                .resolve("https://other.test/package.pkg")
                .unwrap(),
            None
        );
    }

    #[test]
    fn credential_store_rejects_insecure_and_invalid_tokens() {
        let mut credentials = RegistryCredentialStore::new();
        assert_eq!(
            credentials
                .insert("http://example.test", "token")
                .unwrap_err(),
            "registry credentials require HTTPS or a local file origin"
        );
        for token in ["", "contains whitespace", "contains\nnewline"] {
            assert_eq!(
                credentials
                    .insert("https://example.test", token)
                    .unwrap_err(),
                "registry authentication token is invalid"
            );
        }
    }

    #[test]
    fn explicit_token_and_redaction_are_deterministic() {
        let credentials = RegistryCredentialStore::new();
        assert_eq!(
            resolve_registry_token("https://example.test", Some("explicit-token"), &credentials)
                .unwrap(),
            Some("explicit-token".to_string())
        );
        assert_eq!(
            redact_registry_secret(
                "registry request failed with token explicit-token",
                Some("explicit-token")
            ),
            "registry request failed with token <redacted>"
        );
    }

    #[test]
    fn authentication_errors_have_stable_codes_and_no_secret_content() {
        assert_eq!(
            registry_auth_failure_message(401, "https://Example.test/api", None).unwrap(),
            "registry authentication error [ZEPA-REG-AUTH-001]: credentials required for https://example.test/api"
        );
        assert_eq!(
            registry_auth_failure_message(401, "https://example.test/api", Some("secret-token"))
                .unwrap(),
            "registry authentication error [ZEPA-REG-AUTH-002]: credentials rejected for https://example.test/api"
        );
        assert_eq!(
            registry_auth_failure_message(403, "https://example.test/api", Some("secret-token"))
                .unwrap(),
            "registry authentication error [ZEPA-REG-AUTH-003]: permission denied for https://example.test/api"
        );
        assert!(!registry_auth_failure_message(
            401,
            "https://example.test/api",
            Some("secret-token")
        )
        .unwrap()
        .contains("secret-token"));
        assert!(registry_auth_failure_message(503, "https://example.test/api", None).is_none());
    }

    #[test]
    fn security_property_origin_normalization_is_idempotent_for_adversarial_corpus() {
        let valid_sources = [
            "https://EXAMPLE.test",
            "https://example.test:443/api///",
            "http://registry.test:8080/team/./packages",
            "file:///var/lib/zepa/registry///",
            "file://relative/path",
            "https://[::1]:443/api",
        ];
        for source in valid_sources {
            let first = normalize_registry_origin(source).unwrap();
            let canonical = first.as_url();
            let second = normalize_registry_origin(&canonical).unwrap();
            assert_eq!(
                first, second,
                "normalization changed {source} -> {canonical}"
            );
        }

        let invalid_sources = [
            "",
            "example.test/index",
            "ftp://example.test/index",
            "https://user:secret@example.test/index",
            "https://example.test/index?token=secret",
            "https://example.test/index#fragment",
            "https://example.test/a/../b",
            "https://example.test:65536/index",
            "https://example.test\\index",
            "https://example.test/with whitespace",
        ];
        for source in invalid_sources {
            assert!(
                normalize_registry_origin(source).is_err(),
                "accepted {source}"
            );
        }
    }

    #[test]
    fn security_property_trust_and_credential_scopes_do_not_cross_boundaries() {
        let mut policy = TrustedRegistryPolicy::new();
        assert!(policy.add("https://example.test/team").unwrap());
        assert!(policy.is_trusted("https://example.test/team/pkg").unwrap());
        assert!(!policy
            .is_trusted("https://example.test/teammate/pkg")
            .unwrap());
        assert!(!policy.is_trusted("http://example.test/team/pkg").unwrap());
        assert!(!policy.is_trusted("https://other.test/team/pkg").unwrap());

        let mut credentials = RegistryCredentialStore::new();
        credentials
            .insert("https://example.test", "root-token")
            .unwrap();
        credentials
            .insert("https://example.test/team", "team-token")
            .unwrap();
        assert_eq!(
            credentials
                .resolve("https://example.test/team/pkg")
                .unwrap(),
            Some("team-token")
        );
        assert_eq!(
            credentials
                .resolve("https://example.test/teammate/pkg")
                .unwrap(),
            Some("root-token")
        );
        assert_eq!(
            credentials.resolve("http://example.test/team/pkg").unwrap(),
            None
        );
        assert!(credentials
            .insert("https://example.test", "token with spaces")
            .is_err());
    }

    #[test]
    fn security_property_trusted_registry_allowlist_is_bounded_and_deterministic() {
        let mut policy = TrustedRegistryPolicy::new();
        for index in 0..64 {
            assert!(policy
                .add(&format!("https://registry-{index}.example.test"))
                .unwrap());
        }
        assert_eq!(policy.origins().count(), 64);
        assert!(policy.add("https://overflow.example.test").is_err());
        assert!(!policy.add("https://registry-63.example.test/").unwrap());
        let origins = policy
            .origins()
            .map(|origin| origin.as_url())
            .collect::<Vec<_>>();
        let mut sorted = origins.clone();
        sorted.sort();
        assert_eq!(origins, sorted);
    }

    #[test]
    fn security_property_signed_index_mutations_never_panic_or_accept_tampering() {
        let package = serde_json::json!([{
            "name": "demo",
            "version": "1.0.0",
            "source": "demo.pkg",
            "checksum": sha256_hex(b"package")
        }]);
        let canonical = serde_json::to_vec(&package).unwrap();
        let signature = hmac_sha256_hex(b"test-secret", &canonical);
        let valid = serde_json::to_vec(&serde_json::json!({
            "signature": signature,
            "packages": package
        }))
        .unwrap();
        assert!(verify_signed_index_bytes(&valid, b"test-secret").is_ok());
        assert!(verify_signed_index_bytes(&valid, b"wrong-secret").is_err());
        let mut corpus = vec![Vec::new(), b"null".to_vec(), b"[]".to_vec(), valid.clone()];
        corpus.extend((0..valid.len()).map(|index| {
            let mut mutated = valid.clone();
            mutated[index] ^= 0x01;
            mutated
        }));
        for bytes in corpus {
            let result =
                std::panic::catch_unwind(|| verify_signed_index_bytes(&bytes, b"test-secret"));
            assert!(
                result.is_ok(),
                "signed-index parser panicked for corpus input"
            );
            if bytes != valid {
                assert!(result.unwrap().is_err(), "accepted mutated signed index");
            }
        }
    }

    #[test]
    fn rejects_non_boolean_yanked_metadata_without_fallback() {
        let package = serde_json::json!([{
            "name": "demo",
            "version": "1.0.0",
            "source": "demo.pkg",
            "checksum": sha256_hex(b"package"),
            "yanked": "true"
        }]);
        let canonical = serde_json::to_vec(&package).unwrap();
        let signature = hmac_sha256_hex(b"test-secret", &canonical);
        let index = serde_json::to_vec(&serde_json::json!({
            "signature": signature,
            "packages": package
        }))
        .unwrap();
        let error = verify_signed_index_bytes(&index, b"test-secret").unwrap_err();
        assert_eq!(
            error,
            "registry yanked field must be a boolean for demo 1.0.0"
        );
    }
    #[test]
    fn security_property_secret_redaction_removes_all_token_occurrences() {
        let token = "s3cr3t-token-123";
        let message = format!("token={token}; retry token={token}; bearer {token}");
        let redacted = redact_registry_secret(&message, Some(token));
        assert!(!redacted.contains(token));
        assert_eq!(redacted.matches("<redacted>").count(), 3);
    }

    #[test]
    fn restricted_registry_network_policy_blocks_private_and_special_addresses() {
        for address in [
            "127.0.0.1".parse::<IpAddr>().unwrap(),
            "192.168.1.1".parse::<IpAddr>().unwrap(),
            "::ffff:127.0.0.1".parse::<IpAddr>().unwrap(),
            "ff02::1".parse::<IpAddr>().unwrap(),
        ] {
            assert!(blocked_registry_network_ip(address));
        }
        assert!(restricted_registry_agent("https://127.0.0.1/index", true).is_err());
        assert!(restricted_registry_agent("https://[::1]/index", true).is_err());
    }

    #[test]
    fn canonical_origin_normalizes_scheme_host_port_and_path() {
        let origin = normalize_registry_origin(" HTTPS://Registry.Example:443/api/// ").unwrap();
        assert_eq!(origin.scheme, RegistryScheme::Https);
        assert_eq!(origin.host.as_deref(), Some("registry.example"));
        assert_eq!(origin.port, None);
        assert_eq!(origin.path_prefix, "/api");
        assert!(origin.is_secure());
    }

    #[test]
    fn package_name_validation_rejects_path_traversal_components() {
        for name in [
            "..",
            "../escape",
            "nested/name",
            "nested\\\\name",
            "bad\u{7f}name",
        ] {
            assert!(
                validate_package_name(name).is_err(),
                "accepted unsafe package name {name:?}"
            );
        }
        for name in ["demo", "zap_core", "zap-runtime-2"] {
            assert!(
                validate_package_name(name).is_ok(),
                "rejected safe package name {name:?}"
            );
        }
    }

    #[test]
    fn canonical_origin_rejects_credentials_queries_fragments_and_traversal() {
        for source in [
            "https://user:secret@example.test/index",
            "https://example.test/index?token=secret",
            "https://example.test/index#fragment",
            "https://example.test/a/../b",
            "https://example.test:bad/index",
            "example.test/index",
        ] {
            assert!(
                normalize_registry_origin(source).is_err(),
                "accepted {source}"
            );
        }
    }

    #[test]
    fn trusted_policy_is_deterministic_idempotent_and_path_scoped() {
        let mut policy = TrustedRegistryPolicy::new();
        assert!(policy.add("https://EXAMPLE.test/api/").unwrap());
        assert!(!policy.add("https://example.test:443/api").unwrap());
        assert!(policy
            .is_trusted("https://example.test/api/packages")
            .unwrap());
        assert!(!policy
            .is_trusted("https://example.test/apix/packages")
            .unwrap());
        assert!(!policy
            .is_trusted("https://other.test/api/packages")
            .unwrap());
        assert_eq!(
            policy
                .origins()
                .map(|origin| origin.path_prefix.as_str())
                .collect::<Vec<_>>(),
            vec!["/api"]
        );
        assert!(policy.remove("https://example.test/api").unwrap());
        assert!(!policy
            .is_trusted("https://example.test/api/packages")
            .unwrap());
    }

    #[test]
    fn trusted_policy_has_a_bounded_origin_count() {
        let mut policy = TrustedRegistryPolicy::new();
        for index in 0..64 {
            assert!(policy
                .add(&format!("https://registry-{index}.example.test"))
                .unwrap());
        }
        let error = policy
            .add("https://registry-overflow.example.test")
            .unwrap_err();
        assert_eq!(error, "trusted registry policy exceeds 64 origins");
    }

    #[test]
    fn index_is_sorted_and_exact_lookup_is_deterministic() {
        let root = std::env::temp_dir().join(format!("zepa-registry-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let index = root.join("index.json");
        let checksum = sha256_hex(b"package");
        fs::write(&index, format!(r#"{{"packages":[{{"name":"z","version":"1","source":"z.pkg","checksum":"{checksum}"}},{{"name":"a","version":"1","source":"a.pkg","checksum":"{checksum}"}}]}}"#)).unwrap();
        let packages = read_index(&index).unwrap();
        assert_eq!(packages[0].name, "a");
        assert_eq!(find_package(&packages, "z", "1").unwrap().source, "z.pkg");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn file_backed_index_and_source_use_the_same_validation() {
        let root =
            std::env::temp_dir().join(format!("zepa-registry-source-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let package_path = root.join("package.pkg");
        let index_path = root.join("index.json");
        fs::write(&package_path, b"package").unwrap();
        let checksum = sha256_hex(b"package");
        let source = format!("file://{}", package_path.display());
        let index = serde_json::json!({
            "packages": [{
                "name": "demo",
                "version": "1.0.0",
                "source": source,
                "checksum": checksum,
            }]
        });
        fs::write(&index_path, serde_json::to_vec(&index).unwrap()).unwrap();
        let packages = read_index_source(&format!("file://{}", index_path.display())).unwrap();
        let cached =
            cache_package_source(&packages[0].source, &root.join("cache"), &packages[0]).unwrap();
        verify_cached_package(&cached, &packages[0]).unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn publish_rejects_bad_checksum_before_network_access() {
        let root = std::env::temp_dir().join(format!("zepa-publish-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("package.pkg");
        fs::write(&archive, b"package").unwrap();
        let package = RegistryPackage {
            name: "demo".into(),
            version: "1.0.0".into(),
            source: archive.display().to_string(),
            checksum: "0".repeat(64),
            yanked: false,
            dependencies: std::collections::BTreeMap::new(),
            description: None,
            license: None,
            repository: None,
            keywords: Vec::new(),
            permissions: Vec::new(),
            official: false,
        };
        let error = publish_package("https://registry.invalid/publish", &archive, &package, None)
            .unwrap_err();
        assert!(error.contains("publish checksum mismatch"));
        fs::remove_dir_all(&root).unwrap();
    }

    fn with_insecure_http<T>(operation: impl FnOnce() -> T) -> T {
        let _guard = ENV_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap();
        std::env::set_var("ZEPA_ALLOW_INSECURE_HTTP", "1");
        let result = operation();
        std::env::remove_var("ZEPA_ALLOW_INSECURE_HTTP");
        result
    }

    fn with_secure_http<T>(operation: impl FnOnce() -> T) -> T {
        let _guard = ENV_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap();
        std::env::remove_var("ZEPA_ALLOW_INSECURE_HTTP");
        operation()
    }

    fn local_http_response(status: &str, body: &[u8]) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let body = body.to_vec();
        let status = status.to_string();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::with_capacity(4096);
            let mut buffer = [0_u8; 1024];
            let header_end = loop {
                if let Some(position) = request.windows(4).position(|window| window == b"\r\n\r\n")
                {
                    break position + 4;
                }
                let read = stream.read(&mut buffer).unwrap();
                if read == 0 || request.len() >= 64 * 1024 {
                    break request.len();
                }
                request.extend_from_slice(&buffer[..read]);
            };
            let content_length = String::from_utf8_lossy(&request[..header_end.min(request.len())])
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length:"))
                .and_then(|value| value.trim().parse::<usize>().ok())
                .unwrap_or(0);
            let request_end = header_end.saturating_add(content_length);
            while request.len() < request_end && request.len() < 64 * 1024 {
                let read = stream.read(&mut buffer).unwrap();
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..read]);
            }
            let headers = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(headers.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
        });
        (format!("http://{address}"), handle)
    }

    fn chunked_http_response(body: &[u8]) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let body = body.to_vec();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request);
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n",
                )
                .unwrap();
            for chunk in body.chunks(3) {
                write!(stream, "{:X}\r\n", chunk.len()).unwrap();
                stream.write_all(chunk).unwrap();
                stream.write_all(b"\r\n").unwrap();
            }
            stream.write_all(b"0\r\n\r\n").unwrap();
        });
        (format!("http://{address}"), handle)
    }

    fn truncated_http_response(
        declared_length: usize,
        body: &[u8],
    ) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let body = body.to_vec();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request);
            let headers = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {declared_length}\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(headers.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
        });
        (format!("http://{address}"), handle)
    }

    fn delayed_http_response(delay: Duration) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n")
                .unwrap();
            stream.flush().unwrap();
            std::thread::sleep(delay);
            let _ = stream.write_all(b"[]");
            let _ = stream.flush();
        });
        (format!("http://{address}"), handle)
    }

    fn oversized_http_response(declared_length: usize) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request);
            let headers = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {declared_length}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(headers.as_bytes());
            let _ = stream.flush();
        });
        (format!("http://{address}"), handle)
    }

    #[test]
    fn registry_client_accepts_chunked_response_body() {
        let body = b"{\"packages\":[]}".to_vec();
        let (url, handle) = chunked_http_response(&body);
        let result = with_insecure_http(|| {
            let agent = ureq::builder().build();
            fetch_source_with_agent_timeout(
                &agent,
                &format!("{url}/index.json"),
                &RegistryCredentialStore::new(),
                Duration::from_secs(1),
            )
        });
        handle.join().unwrap();
        assert_eq!(result.unwrap(), body);
    }

    #[test]
    fn registry_client_rejects_truncated_content_length_body() {
        let (url, handle) = truncated_http_response(12, b"{}");
        let result = with_insecure_http(|| {
            let agent = ureq::builder().build();
            fetch_source_with_agent_timeout(
                &agent,
                &format!("{url}/index.json"),
                &RegistryCredentialStore::new(),
                Duration::from_secs(1),
            )
        });
        handle.join().unwrap();
        assert_eq!(result.unwrap_err(), "registry response body truncated");
    }

    #[test]
    fn registry_client_normalizes_slow_peer_timeout() {
        let (url, handle) = delayed_http_response(Duration::from_millis(250));
        let result = with_insecure_http(|| {
            let agent = ureq::builder().build();
            fetch_source_with_agent_timeout(
                &agent,
                &format!("{url}/index.json"),
                &RegistryCredentialStore::new(),
                Duration::from_millis(20),
            )
        });
        handle.join().unwrap();
        assert_eq!(result.unwrap_err(), "registry response read timed out");
    }

    #[test]
    fn registry_client_rejects_oversized_content_length_before_reading_body() {
        let declared_length = super::REGISTRY_CLIENT_MAX_RESPONSE + 1;
        let (url, handle) = oversized_http_response(declared_length);
        let result = with_insecure_http(|| {
            let agent = ureq::builder().build();
            fetch_source_with_agent_timeout(
                &agent,
                &format!("{url}/index.json"),
                &RegistryCredentialStore::new(),
                Duration::from_secs(1),
            )
        });
        handle.join().unwrap();
        assert_eq!(
            result.unwrap_err(),
            format!(
                "registry response exceeds {} bytes",
                super::REGISTRY_CLIENT_MAX_RESPONSE
            )
        );
    }

    #[test]
    fn insecure_http_registry_transport_is_rejected_by_default() {
        with_secure_http(|| {
            let error = read_index_source("http://127.0.0.1:1/index.json").unwrap_err();
            assert!(error.contains("insecure HTTP registry transport is disabled"));
        });
    }

    #[test]
    fn malformed_remote_index_has_stable_diagnostic() {
        let (url, handle) = local_http_response("200 OK", b"not-json");
        let error =
            with_insecure_http(|| read_index_source(&format!("{url}/index.json"))).unwrap_err();
        handle.join().unwrap();
        assert!(error.starts_with("registry index JSON is invalid:"));
    }

    #[test]
    fn registry_index_reports_missing_credentials_status() {
        let (url, handle) = local_http_response("401 Unauthorized", b"authentication required");
        let error =
            with_insecure_http(|| read_index_source(&format!("{url}/index.json"))).unwrap_err();
        handle.join().unwrap();
        assert_eq!(
            error,
            format!(
                "registry authentication error [ZEPA-REG-AUTH-001]: credentials required for {url}/index.json"
            )
        );
    }

    #[test]
    fn registry_index_reports_permission_status() {
        let (url, handle) = local_http_response("403 Forbidden", b"forbidden");
        let error =
            with_insecure_http(|| read_index_source(&format!("{url}/index.json"))).unwrap_err();
        handle.join().unwrap();
        assert_eq!(
            error,
            format!(
                "registry authentication error [ZEPA-REG-AUTH-003]: permission denied for {url}/index.json"
            )
        );
    }

    #[test]
    fn registry_index_reports_service_http_status() {
        let (url, handle) =
            local_http_response("503 Service Unavailable", b"temporarily unavailable");
        let error =
            with_insecure_http(|| read_index_source(&format!("{url}/index.json"))).unwrap_err();
        handle.join().unwrap();
        assert_eq!(error, "registry HTTP fetch failed with HTTP 503");
    }

    #[test]
    fn registry_publish_reports_service_http_status() {
        let root = std::env::temp_dir().join(format!("zepa-publish-http-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("package.pkg");
        fs::write(&archive, b"package").unwrap();
        let package = RegistryPackage {
            name: "demo".into(),
            version: "1.0.0".into(),
            source: archive.display().to_string(),
            checksum: sha256_hex(b"package"),
            yanked: false,
            dependencies: BTreeMap::new(),
            description: None,
            license: None,
            repository: None,
            keywords: Vec::new(),
            permissions: Vec::new(),
            official: false,
        };
        let (url, handle) =
            local_http_response("503 Service Unavailable", b"temporarily unavailable");
        let error = with_insecure_http(|| {
            publish_package(&format!("{url}/publish"), &archive, &package, None)
        })
        .unwrap_err();
        handle.join().unwrap();
        assert_eq!(error, "registry publish failed with HTTP 503");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn cache_write_and_verification_use_checksum_path() {
        let root = std::env::temp_dir().join(format!("zepa-cache-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("source.pkg");
        fs::write(&source, b"package").unwrap();
        let checksum = sha256_hex(b"package");
        let package = super::RegistryPackage {
            name: "demo".into(),
            version: "1.0.0".into(),
            source: "file://source.pkg".into(),
            checksum: checksum.clone(),
            yanked: false,
            dependencies: std::collections::BTreeMap::new(),
            description: None,
            license: None,
            repository: None,
            keywords: Vec::new(),
            permissions: Vec::new(),
            official: false,
        };
        let cached = cache_package(Path::new(&source), &root.join("cache"), &package).unwrap();
        verify_cached_package(&cached, &package).unwrap();
        let locked_yanked = RegistryPackage {
            yanked: true,
            ..package.clone()
        };
        verify_cached_package(&cached, &locked_yanked).unwrap();
        assert!(cached.ends_with(format!("demo/1.0.0/{checksum}.pkg")));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn recursive_resolution_is_sorted_and_selects_transitive_packages() {
        let checksum = sha256_hex(b"package");
        let mut a_dependencies = BTreeMap::new();
        a_dependencies.insert("b".to_string(), "^1.0.0".to_string());
        let mut b_dependencies = BTreeMap::new();
        b_dependencies.insert("c".to_string(), "^1.0.0".to_string());
        let index = vec![
            RegistryPackage {
                name: "c".into(),
                version: "1.2.0".into(),
                source: "c.pkg".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
            RegistryPackage {
                name: "a".into(),
                version: "1.0.0".into(),
                source: "a.pkg".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: a_dependencies,
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
            RegistryPackage {
                name: "b".into(),
                version: "1.0.0".into(),
                source: "b.pkg".into(),
                checksum,
                yanked: false,
                dependencies: b_dependencies,
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
        ];
        let mut roots = BTreeMap::new();
        roots.insert("a".to_string(), "^1.0.0".to_string());
        let resolved = resolve_dependency_graph(&index, &roots).unwrap();
        assert_eq!(
            resolved
                .iter()
                .map(|package| package.name.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b", "c"]
        );
        assert_eq!(resolved[2].version, "1.2.0");
    }

    #[test]
    fn recursive_resolution_reports_cycles_and_conflicts() {
        let checksum = sha256_hex(b"package");
        let mut a_dependencies = BTreeMap::new();
        a_dependencies.insert("b".to_string(), "^1.0.0".to_string());
        let mut b_dependencies = BTreeMap::new();
        b_dependencies.insert("a".to_string(), "^1.0.0".to_string());
        let cycle_index = vec![
            RegistryPackage {
                name: "a".into(),
                version: "1.0.0".into(),
                source: "a.pkg".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: a_dependencies,
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
            RegistryPackage {
                name: "b".into(),
                version: "1.0.0".into(),
                source: "b.pkg".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: b_dependencies,
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
        ];
        let mut roots = BTreeMap::new();
        roots.insert("a".to_string(), "^1.0.0".to_string());
        let cycle_error = resolve_dependency_graph(&cycle_index, &roots).unwrap_err();
        assert_eq!(
            cycle_error,
            "registry dependency cycle detected: a -> b -> a"
        );

        let mut left_dependencies = BTreeMap::new();
        left_dependencies.insert("shared".to_string(), "^1.0.0".to_string());
        let mut right_dependencies = BTreeMap::new();
        right_dependencies.insert("shared".to_string(), "^2.0.0".to_string());
        let conflict_index = vec![
            RegistryPackage {
                name: "left".into(),
                version: "1.0.0".into(),
                source: "left.pkg".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: left_dependencies,
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
            RegistryPackage {
                name: "right".into(),
                version: "1.0.0".into(),
                source: "right.pkg".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: right_dependencies,
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
            RegistryPackage {
                name: "shared".into(),
                version: "1.5.0".into(),
                source: "shared-1.pkg".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
            RegistryPackage {
                name: "shared".into(),
                version: "2.1.0".into(),
                source: "shared-2.pkg".into(),
                checksum,
                yanked: false,
                dependencies: BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
        ];
        let mut conflict_roots = BTreeMap::new();
        conflict_roots.insert("left".to_string(), "1.0.0".to_string());
        conflict_roots.insert("right".to_string(), "1.0.0".to_string());
        let conflict_error =
            resolve_dependency_graph(&conflict_index, &conflict_roots).unwrap_err();
        assert_eq!(
            conflict_error,
            "registry dependency version conflict for shared: selected 1.5.0 does not satisfy ^2.0.0"
        );
    }

    #[test]
    fn recursive_resolution_backtracks_to_satisfy_later_requirements() {
        // leaf ^1.0.0 alone would select 1.1.0, but pinned requires
        // leaf <1.1.0; the only valid solution is leaf 1.0.0.
        let checksum = sha256_hex(b"package");
        let package =
            |name: &str, version: &str, dependencies: BTreeMap<String, String>| RegistryPackage {
                name: name.into(),
                version: version.into(),
                source: format!("{name}-{version}.pkg"),
                checksum: checksum.clone(),
                yanked: false,
                dependencies,
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            };
        let mut pinned_dependencies = BTreeMap::new();
        pinned_dependencies.insert("leaf".to_string(), ">=1.0.0, <1.1.0".to_string());
        let index = vec![
            package("leaf", "1.0.0", BTreeMap::new()),
            package("leaf", "1.1.0", BTreeMap::new()),
            package("pinned", "1.0.0", pinned_dependencies),
        ];
        let mut roots = BTreeMap::new();
        roots.insert("leaf".to_string(), "^1.0.0".to_string());
        roots.insert("pinned".to_string(), "1.0.0".to_string());
        let resolved = resolve_dependency_graph(&index, &roots).unwrap();
        let versions: BTreeMap<&str, &str> = resolved
            .iter()
            .map(|package| (package.name.as_str(), package.version.as_str()))
            .collect();
        assert_eq!(versions["leaf"], "1.0.0");
        assert_eq!(versions["pinned"], "1.0.0");
        // Index entry order must not change the result.
        let reversed: Vec<_> = index.iter().rev().cloned().collect();
        assert_eq!(
            resolve_dependency_graph(&reversed, &roots).unwrap(),
            resolved
        );
    }

    #[test]
    fn recursive_resolution_backtracks_over_transitive_versions() {
        // app 2.0.0 needs leaf ^2.0.0, which does not exist; app 1.0.0
        // needs leaf ^1.0.0 and must be selected instead of failing.
        let checksum = sha256_hex(b"package");
        let package =
            |name: &str, version: &str, dependencies: BTreeMap<String, String>| RegistryPackage {
                name: name.into(),
                version: version.into(),
                source: format!("{name}-{version}.pkg"),
                checksum: checksum.clone(),
                yanked: false,
                dependencies,
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            };
        let mut app2_dependencies = BTreeMap::new();
        app2_dependencies.insert("leaf".to_string(), "^2.0.0".to_string());
        let mut app1_dependencies = BTreeMap::new();
        app1_dependencies.insert("leaf".to_string(), "^1.0.0".to_string());
        let index = vec![
            package("app", "2.0.0", app2_dependencies),
            package("app", "1.0.0", app1_dependencies),
            package("leaf", "1.5.0", BTreeMap::new()),
        ];
        let mut roots = BTreeMap::new();
        roots.insert("app".to_string(), ">=1.0.0".to_string());
        let resolved = resolve_dependency_graph(&index, &roots).unwrap();
        let versions: BTreeMap<&str, &str> = resolved
            .iter()
            .map(|package| (package.name.as_str(), package.version.as_str()))
            .collect();
        assert_eq!(versions["app"], "1.0.0");
        assert_eq!(versions["leaf"], "1.5.0");
    }

    #[test]
    fn yanked_releases_are_not_selected_for_exact_or_range_requests() {
        let checksum = sha256_hex(b"package");
        let index = vec![
            RegistryPackage {
                name: "demo".into(),
                version: "1.0.0".into(),
                source: "stable.pkg".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
            RegistryPackage {
                name: "demo".into(),
                version: "2.0.0".into(),
                source: "yanked.pkg".into(),
                checksum,
                yanked: true,
                dependencies: BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
        ];
        assert_eq!(
            super::find_package(&index, "demo", "2.0.0").unwrap_err(),
            "registry package is yanked: demo 2.0.0"
        );
        assert_eq!(
            resolve_requirement(&index, "demo", ">=1.0.0")
                .unwrap()
                .version,
            "1.0.0"
        );
    }

    #[test]
    fn range_selection_prefers_highest_compatible_version() {
        let checksum = sha256_hex(b"package");
        let index = vec![
            RegistryPackage {
                name: "demo".into(),
                version: "1.2.0".into(),
                source: "a".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: std::collections::BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
            RegistryPackage {
                name: "demo".into(),
                version: "1.4.2".into(),
                source: "b".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: std::collections::BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
            RegistryPackage {
                name: "demo".into(),
                version: "2.0.0".into(),
                source: "c".into(),
                checksum,
                yanked: false,
                dependencies: std::collections::BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
        ];
        assert_eq!(
            resolve_requirement(&index, "demo", "^1.2.0")
                .unwrap()
                .version,
            "1.4.2"
        );
    }

    #[test]
    fn range_selection_supports_tilde_and_comparator_intersections() {
        let checksum = sha256_hex(b"package");
        let index = vec![
            RegistryPackage {
                name: "demo".into(),
                version: "1.2.0".into(),
                source: "a".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: std::collections::BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
            RegistryPackage {
                name: "demo".into(),
                version: "1.2.9".into(),
                source: "b".into(),
                checksum: checksum.clone(),
                yanked: false,
                dependencies: std::collections::BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
            RegistryPackage {
                name: "demo".into(),
                version: "1.3.0".into(),
                source: "c".into(),
                checksum,
                yanked: false,
                dependencies: std::collections::BTreeMap::new(),
                description: None,
                license: None,
                repository: None,
                keywords: Vec::new(),
                permissions: Vec::new(),
                official: false,
            },
        ];
        assert_eq!(
            resolve_requirement(&index, "demo", "~1.2.0")
                .unwrap()
                .version,
            "1.2.9"
        );
        assert_eq!(
            resolve_requirement(&index, "demo", ">=1.2.0,<1.3.0")
                .unwrap()
                .version,
            "1.2.9"
        );
    }

    #[test]
    fn signed_index_verification_accepts_only_the_expected_secret() {
        let checksum = sha256_hex(b"package");
        let packages = serde_json::json!([{
            "name": "demo",
            "version": "1.0.0",
            "source": "demo.pkg",
            "checksum": checksum
        }]);
        let canonical = serde_json::to_vec(&packages).unwrap();
        let signature = hmac_sha256_hex(b"secret", &canonical);
        let bytes = serde_json::to_vec(&serde_json::json!({
            "signature": signature,
            "packages": packages
        }))
        .unwrap();
        assert_eq!(
            verify_signed_index_bytes(&bytes, b"secret").unwrap().len(),
            1
        );
        assert_eq!(
            verify_signed_index_bytes(&bytes, b"wrong").unwrap_err(),
            "registry index signature mismatch"
        );
    }

    #[test]
    fn cache_pruning_keeps_referenced_packages_and_removes_temporary_files() {
        let root = std::env::temp_dir().join(format!("zepa-cache-prune-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let checksum = sha256_hex(b"package");
        let keep = RegistryPackage {
            name: "demo".into(),
            version: "1.0.0".into(),
            source: "keep".into(),
            checksum: checksum.clone(),
            yanked: false,
            dependencies: std::collections::BTreeMap::new(),
            description: None,
            license: None,
            repository: None,
            keywords: Vec::new(),
            permissions: Vec::new(),
            official: false,
        };
        let stale = RegistryPackage {
            name: "demo".into(),
            version: "2.0.0".into(),
            source: "stale".into(),
            checksum,
            yanked: false,
            dependencies: std::collections::BTreeMap::new(),
            description: None,
            license: None,
            repository: None,
            keywords: Vec::new(),
            permissions: Vec::new(),
            official: false,
        };
        let cache = root.join("cache");
        fs::create_dir_all(cache.join("demo/1.0.0")).unwrap();
        fs::create_dir_all(cache.join("demo/2.0.0")).unwrap();
        fs::write(super::package_cache_path(&cache, &keep), b"package").unwrap();
        fs::write(super::package_cache_path(&cache, &stale), b"package").unwrap();
        fs::write(cache.join("demo/1.0.0/temp.pkg.tmp"), b"partial").unwrap();
        assert_eq!(prune_cache(&cache, std::slice::from_ref(&keep)).unwrap(), 2);
        assert!(super::package_cache_path(&cache, &keep).exists());
        assert!(!super::package_cache_path(&cache, &stale).exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn cache_gc_dry_run_is_sorted_and_non_destructive() {
        let root =
            std::env::temp_dir().join(format!("zepa-cache-gc-dry-run-{}", std::process::id()));
        let cache = root.join("cache");
        fs::create_dir_all(cache.join("zeta/1.0.0")).unwrap();
        fs::create_dir_all(cache.join("alpha/1.0.0")).unwrap();
        fs::write(cache.join("zeta/1.0.0/stale.pkg"), b"stale").unwrap();
        fs::write(cache.join("alpha/1.0.0/partial.tmp"), b"partial").unwrap();
        let report = super::gc_cache(&cache, &[], true).unwrap();
        assert_eq!(report.removed, 0);
        assert!(report.dry_run);
        assert_eq!(report.candidates, {
            let mut expected = vec![
                cache.join("alpha/1.0.0/partial.tmp"),
                cache.join("zeta/1.0.0/stale.pkg"),
            ];
            expected.sort();
            expected
        });
        assert!(cache.join("zeta/1.0.0/stale.pkg").exists());
        assert!(cache.join("alpha/1.0.0/partial.tmp").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn authenticated_persistence_commits_artifact_and_signed_index() {
        let root =
            std::env::temp_dir().join(format!("zepa-registry-persist-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("source.pkg");
        fs::write(&archive, b"package").unwrap();
        let package = RegistryPackage {
            name: "demo".into(),
            version: "1.0.0".into(),
            source: "demo.pkg".into(),
            checksum: sha256_hex(b"package"),
            yanked: false,
            dependencies: std::collections::BTreeMap::new(),
            description: None,
            license: None,
            repository: None,
            keywords: Vec::new(),
            permissions: Vec::new(),
            official: false,
        };
        let artifact = persist_registry_package(
            &root.join("registry"),
            &archive,
            &package,
            Some("token"),
            b"secret",
        )
        .unwrap();
        assert!(artifact.exists());
        let packages = read_signed_index(&root.join("registry/index.json"), b"secret").unwrap();
        assert_eq!(packages, vec![package.clone()]);
        assert_eq!(
            persist_registry_package(&root.join("registry"), &archive, &package, None, b"secret")
                .unwrap_err(),
            "registry persistence requires an authentication token"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn range_selection_reports_deterministic_no_match_errors() {
        let index = vec![RegistryPackage {
            name: "demo".into(),
            version: "1.0.0".into(),
            source: "a".into(),
            checksum: sha256_hex(b"package"),
            yanked: false,
            dependencies: std::collections::BTreeMap::new(),
            description: None,
            license: None,
            repository: None,
            keywords: Vec::new(),
            permissions: Vec::new(),
            official: false,
        }];
        let error = resolve_requirement(&index, "demo", "^2.0.0").unwrap_err();
        assert_eq!(
            error,
            "registry package does not satisfy requirement: demo ^2.0.0"
        );

        let yanked_index = vec![RegistryPackage {
            name: "demo".into(),
            version: "2.0.0".into(),
            source: "yanked.pkg".into(),
            checksum: sha256_hex(b"package"),
            yanked: true,
            dependencies: BTreeMap::new(),
            description: None,
            license: None,
            repository: None,
            keywords: Vec::new(),
            permissions: Vec::new(),
            official: false,
        }];
        assert_eq!(
            resolve_requirement(&yanked_index, "demo", "^2.0.0").unwrap_err(),
            "all matching registry packages are yanked: demo ^2.0.0"
        );
    }

    fn raw_registry_request(address: SocketAddr, request: &[u8]) -> Vec<u8> {
        let mut stream = TcpStream::connect(address).unwrap();
        stream.write_all(request).unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        response
    }

    #[test]
    fn managed_registry_service_authenticates_and_persists_packages() {
        let root = std::env::temp_dir().join(format!(
            "zepa-registry-service-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let service = RegistryService::start(
            "127.0.0.1:0",
            root.clone(),
            "token".to_owned(),
            b"secret".to_vec(),
        )
        .unwrap();
        let address = service.address();
        let health_response = raw_registry_request(
            address,
            b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        );
        assert!(String::from_utf8_lossy(&health_response).starts_with("HTTP/1.1 200"));
        assert!(String::from_utf8_lossy(&health_response).ends_with("ok\n"));
        let readiness_response = raw_registry_request(
            address,
            b"GET /readyz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        );
        assert!(String::from_utf8_lossy(&readiness_response).starts_with("HTTP/1.1 200"));
        assert!(String::from_utf8_lossy(&readiness_response).ends_with("ready\n"));
        let bytes = b"package";
        let checksum = sha256_hex(bytes);
        let unauthorized_publish = format!(
            "POST /publish HTTP/1.1\r\nHost: localhost\r\nX-Zap-Package-Name: demo\r\nX-Zap-Package-Version: 1.0.0\r\nX-Zap-Package-Checksum: {checksum}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        );
        let mut unauthorized_publish_bytes = unauthorized_publish.into_bytes();
        unauthorized_publish_bytes.extend_from_slice(bytes);
        let unauthorized_publish_response =
            raw_registry_request(address, &unauthorized_publish_bytes);
        assert!(String::from_utf8_lossy(&unauthorized_publish_response).starts_with("HTTP/1.1 401"));

        let invalid_identity_request = format!(
            "POST /publish HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer token\r\nX-Zepa-Package-Name: ../escape\r\nX-Zepa-Package-Version: 1.0.0\r\nX-Zepa-Package-Checksum: {checksum}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        );
        let mut invalid_identity_bytes = invalid_identity_request.into_bytes();
        invalid_identity_bytes.extend_from_slice(bytes);
        let invalid_identity_response = raw_registry_request(address, &invalid_identity_bytes);
        assert!(String::from_utf8_lossy(&invalid_identity_response).starts_with("HTTP/1.1 400"));

        let publish_request = format!(
            "POST /publish HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer token\r\nX-Zepa-Package-Name: demo\r\nX-Zepa-Package-Version: 1.0.0\r\nX-Zepa-Package-Checksum: {checksum}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        );
        let mut publish_bytes = publish_request.into_bytes();
        publish_bytes.extend_from_slice(bytes);
        let publish_response = raw_registry_request(address, &publish_bytes);
        assert!(String::from_utf8_lossy(&publish_response).starts_with("HTTP/1.1 201"));

        let bad_checksum_request = format!(
            "POST /publish HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer token\r\nX-Zepa-Package-Name: mismatch\r\nX-Zepa-Package-Version: 1.0.0\r\nX-Zepa-Package-Checksum: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            "0".repeat(64),
            bytes.len()
        );
        let mut bad_checksum_bytes = bad_checksum_request.into_bytes();
        bad_checksum_bytes.extend_from_slice(bytes);
        let bad_checksum_response = raw_registry_request(address, &bad_checksum_bytes);
        let bad_checksum_text = String::from_utf8_lossy(&bad_checksum_response);
        assert!(bad_checksum_text.starts_with("HTTP/1.1 422"));
        assert!(bad_checksum_text.contains("publish checksum mismatch"));

        let index_response = raw_registry_request(
            address,
            b"GET /index.json HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer token\r\nConnection: close\r\n\r\n",
        );
        assert!(String::from_utf8_lossy(&index_response).starts_with("HTTP/1.1 200"));
        let header_end = index_response
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .unwrap()
            + 4;
        let index_bytes = &index_response[header_end..];
        assert_eq!(
            verify_signed_index_bytes(index_bytes, b"secret")
                .unwrap()
                .len(),
            1
        );
        let unauthorized_bytes = raw_registry_request(
            address,
            b"GET /index.json HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        );
        assert!(String::from_utf8_lossy(&unauthorized_bytes).starts_with("HTTP/1.1 401"));
        let traversal_bytes = raw_registry_request(
            address,
            b"GET /packages/../index.json HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer token\r\nConnection: close\r\n\r\n",
        );
        assert!(String::from_utf8_lossy(&traversal_bytes).starts_with("HTTP/1.1 400"));
        service.stop().unwrap();
        fs::remove_dir_all(root).unwrap();
    }
    fn metadata_package(
        name: &str,
        version: &str,
        yanked: bool,
        official: bool,
        description: Option<&str>,
        keywords: &[&str],
    ) -> RegistryPackage {
        RegistryPackage {
            name: name.into(),
            version: version.into(),
            source: format!("{name}.pkg"),
            checksum: sha256_hex(b"package"),
            yanked,
            dependencies: BTreeMap::new(),
            description: description.map(ToOwned::to_owned),
            license: Some("MIT".into()),
            repository: None,
            keywords: keywords.iter().map(|keyword| keyword.to_string()).collect(),
            permissions: Vec::new(),
            official,
        }
    }

    #[test]
    fn index_metadata_parses_with_back_compat_defaults() {
        let checksum = "a".repeat(64);
        let full = format!(
            r#"{{"packages":[{{"name":"json","version":"0.1.0","source":"https://example.test/json.pkg","checksum":"{checksum}","yanked":false,"dependencies":{{}},"description":"JSON helpers","license":"MIT","repository":"https://github.com/ZepaLang-Dev/zepa-packages","keywords":["serialization","json","json"],"permissions":["env"],"official":true}}]}}"#
        );
        let packages = parse_index_bytes(full.as_bytes()).unwrap();
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].description.as_deref(), Some("JSON helpers"));
        assert_eq!(packages[0].license.as_deref(), Some("MIT"));
        assert_eq!(
            packages[0].repository.as_deref(),
            Some("https://github.com/ZepaLang-Dev/zepa-packages")
        );
        // Sorted and de-duplicated for stable display.
        assert_eq!(packages[0].keywords, vec!["json", "serialization"]);
        assert_eq!(packages[0].permissions, vec!["env"]);
        assert!(packages[0].official);

        // Pre-metadata indexes keep parsing with empty defaults.
        let legacy = format!(
            r#"{{"packages":[{{"name":"json","version":"0.1.0","source":"json.pkg","checksum":"{checksum}"}}]}}"#
        );
        let packages = parse_index_bytes(legacy.as_bytes()).unwrap();
        assert_eq!(packages[0].description, None);
        assert_eq!(packages[0].license, None);
        assert_eq!(packages[0].repository, None);
        assert!(packages[0].keywords.is_empty());
        assert!(packages[0].permissions.is_empty());
        assert!(!packages[0].official);
        assert!(!packages[0].yanked);
    }

    #[test]
    fn index_metadata_rejects_unknown_permissions_and_bad_types() {
        let checksum = "b".repeat(64);
        let unknown_permission = format!(
            r#"{{"packages":[{{"name":"demo","version":"1.0.0","source":"demo.pkg","checksum":"{checksum}","permissions":["teleport"]}}]}}"#
        );
        let error = parse_index_bytes(unknown_permission.as_bytes()).unwrap_err();
        assert!(error.contains("unknown permission `teleport`"), "{error}");

        let bad_official = format!(
            r#"{{"packages":[{{"name":"demo","version":"1.0.0","source":"demo.pkg","checksum":"{checksum}","official":"yes"}}]}}"#
        );
        assert!(parse_index_bytes(bad_official.as_bytes()).is_err());

        let bad_keywords = format!(
            r#"{{"packages":[{{"name":"demo","version":"1.0.0","source":"demo.pkg","checksum":"{checksum}","keywords":"json"}}]}}"#
        );
        assert!(parse_index_bytes(bad_keywords.as_bytes()).is_err());
    }

    #[test]
    fn search_ranks_official_first_and_uses_latest_non_yanked() {
        let index = vec![
            metadata_package("jsonx", "1.0.0", false, false, Some("Other"), &[]),
            metadata_package(
                "json",
                "0.1.0",
                false,
                true,
                Some("JSON helpers"),
                &["json"],
            ),
            metadata_package("json", "0.2.0", true, true, Some("Yanked"), &["json"]),
            metadata_package("data", "1.0.0", false, false, Some("json tools"), &[]),
            metadata_package("codec", "1.0.0", false, false, Some("Codecs"), &["json"]),
            metadata_package("gone", "1.0.0", true, true, Some("json gone"), &["json"]),
        ];
        let hits = search_registry_index(&index, "JSON");
        let names: Vec<(&str, &str)> = hits
            .iter()
            .map(|package| (package.name.as_str(), package.version.as_str()))
            .collect();
        // Official first (latest non-yanked 0.1.0, not yanked 0.2.0),
        // then name, keyword, and description matches; the
        // all-yanked package never appears.
        assert_eq!(
            names,
            vec![
                ("json", "0.1.0"),
                ("jsonx", "1.0.0"),
                ("codec", "1.0.0"),
                ("data", "1.0.0")
            ]
        );
        assert!(search_registry_index(&index, "no-such-thing").is_empty());
    }

    #[test]
    fn info_grouping_sorts_versions_newest_first_with_yanked() {
        let index = vec![
            metadata_package("json", "0.1.0", false, true, None, &[]),
            metadata_package("log", "0.1.0", false, true, None, &[]),
            metadata_package("json", "0.3.0", true, true, None, &[]),
            metadata_package("json", "0.2.0", false, true, None, &[]),
        ];
        let versions = registry_package_versions(&index, "json");
        let labels: Vec<(&str, bool)> = versions
            .iter()
            .map(|package| (package.version.as_str(), package.yanked))
            .collect();
        assert_eq!(
            labels,
            vec![("0.3.0", true), ("0.2.0", false), ("0.1.0", false)]
        );
        assert_eq!(
            latest_registry_package(&index, "json").unwrap().version,
            "0.2.0"
        );
        assert!(registry_package_versions(&index, "missing").is_empty());
        assert!(latest_registry_package(&index, "missing").is_none());
    }

    #[test]
    fn default_registry_source_and_trust_origin() {
        assert_eq!(
            registry_index_source(Some("https://example.test/index.json")),
            "https://example.test/index.json"
        );
        assert!(is_default_registry_source(DEFAULT_REGISTRY_INDEX));
        assert!(is_default_registry_source(
            "https://zepalang-dev.github.io/zepa-packages/packages/json/0.1.0/json-0.1.0.pkg"
        ));
        assert!(!is_default_registry_source(
            "https://example.test/zepa-packages/index.json"
        ));
        let mut policy = TrustedRegistryPolicy::new();
        policy.add(super::DEFAULT_REGISTRY_ORIGIN).unwrap();
        assert!(policy.require_trusted(DEFAULT_REGISTRY_INDEX).is_ok());
        assert!(policy
            .require_trusted(
                "https://zepalang-dev.github.io/zepa-packages/packages/json/0.1.0/json-0.1.0.pkg"
            )
            .is_ok());
        assert!(policy
            .require_trusted("https://example.test/index.json")
            .is_err());
    }
}
