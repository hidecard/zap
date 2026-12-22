//! Environment variable reads with pre-rename fallback.
//!
//! Zepa was formerly Zap: every `ZEPA_*` variable is also read from its
//! legacy `ZAP_*` name when the primary name is unset. The primary name
//! wins when both are set. Writes (where any) use the new name only.

use std::env;
use std::ffi::OsString;

fn legacy_name(name: &str) -> Option<String> {
    name.strip_prefix("ZEPA_").map(|rest| format!("ZAP_{rest}"))
}

/// Like [`env::var`], but a `ZEPA_*` name falls back to legacy `ZAP_*`.
pub(crate) fn env_var(name: &str) -> Result<String, env::VarError> {
    match env::var(name) {
        Ok(value) => Ok(value),
        Err(error) => match legacy_name(name) {
            Some(legacy) => env::var(legacy).map_err(|_| error),
            None => Err(error),
        },
    }
}

/// Like [`env::var_os`], but a `ZEPA_*` name falls back to legacy `ZAP_*`.
pub(crate) fn env_var_os(name: &str) -> Option<OsString> {
    env::var_os(name).or_else(|| legacy_name(name).and_then(env::var_os))
}

#[cfg(test)]
mod tests {
    use super::{env_var, env_var_os};

    #[test]
    fn zepa_env_falls_back_to_legacy_zap_name() {
        // Unique names so parallel tests cannot collide.
        std::env::remove_var("ZEPA_RENAME_FALLBACK_TEST");
        std::env::set_var("ZAP_RENAME_FALLBACK_TEST", "legacy");
        assert_eq!(env_var("ZEPA_RENAME_FALLBACK_TEST").unwrap(), "legacy");
        assert_eq!(env_var_os("ZEPA_RENAME_FALLBACK_TEST").unwrap(), "legacy");
        // Primary wins when both are set.
        std::env::set_var("ZEPA_RENAME_FALLBACK_TEST", "primary");
        assert_eq!(env_var("ZEPA_RENAME_FALLBACK_TEST").unwrap(), "primary");
        std::env::remove_var("ZEPA_RENAME_FALLBACK_TEST");
        std::env::remove_var("ZAP_RENAME_FALLBACK_TEST");
        assert!(env_var("ZEPA_RENAME_FALLBACK_TEST").is_err());
        // Non-ZEPA names are read as-is, with no fallback.
        assert!(env_var("ZEPA_RENAME_FALLBACK_TEST_MISSING").is_err());
    }
}
