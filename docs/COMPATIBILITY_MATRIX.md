# Zepa Compatibility Matrix

This document tracks version compatibility across Zepa components and platforms.

## Current Release

| Component | Version | Notes |
|-----------|---------|-------|
| Compiler | 2.11.19 | Native Rust implementation |
| Language | 2.11.19 | AST schema v1 |
| Standard Library | 2.11.19 | 68 entries across 9 domains |
| Package Format | 2.11.19 | `zepa.toml` manifest |
| LSP | 2.11.19 | `zepa lsp` |
| Bootstrap Stage | B4 certified | Acceptance-contract scope; genuine Zepa-produced-seed evidence passed Linux/Windows/macOS, CI run 50457457324; Rust remains reference owner |

## Platform Support

| Platform | Status | Binary | CI |
|----------|--------|--------|-----|
| Linux x86_64 | ✅ Supported | `zepa` | ✅ |
| macOS x86_64 | ✅ Supported | `zepa` | ✅ |
| macOS ARM64 | ✅ Supported | `zepa` | ✅ |
| Windows x86_64 | ✅ Supported | `zepa.exe` | ✅ |
| Linux ARM64 | ⏳ Planned | - | ❌ |
| Windows ARM64 | ⏳ Planned | - | ❌ |

## Bootstrap Contracts

| Contract | Version | Status |
|----------|---------|--------|
| AST Schema | 1 | Stable |
| Token Schema | 1 | Stable |
| Diagnostic Schema | 1 | Stable |
| Typed-IR Schema | 1 | Reference-only |
| Artifact Schema | 1 | Stable |

## Standard Library Determinism

| Domain | Determinism | Examples |
|--------|-------------|----------|
| async | runtime-dependent | `task_spawn`, `task_join` |
| collections | pure | `append`, `count`, `enumerate` |
| filesystem | external-io | `read_text`, `write_text` |
| json | pure | `from_json`, `json` |
| logging | pure | `log_json`, `log_record` |
| math | pure | `abs`, `max`, `min`, `pow`, `sqrt` |
| network | external-io | `http_get`, `url_parse` |
| system | pure/external-io | `dirname`, `env`, `config_dir` |
| text | pure | `contains`, `join`, `len`, `split`, `trim` |
| time | input-deterministic/runtime-dependent | `utc_now`, `duration_between` |

## Language Surface

| Feature | Status | Bootstrap Stage |
|---------|--------|-----------------|
| Lexer/parser | ✅ Complete | B1 |
| Type checker | ✅ Complete | B2 |
| Generic types | ✅ Complete | B2 |
| Flow analysis | ✅ Complete | B2 |
| Canonical AST bridge | ✅ Complete | B3 |
| Typed-IR producer | ✅ Complete | B3 |
| Bytecode lowering | ✅ Complete | B3 |
| VM execution | ✅ Complete | B3 |
| Package build | ✅ Complete | B3 |
| Self-hosting | ✅ Certified (B4 acceptance scope) | B4 |

## Breaking Changes Policy

- Breaking changes require a major version bump
- Deprecated features receive at least 2 minor versions warning
- Security fixes may be backported to supported versions
- AST schema changes require migration guide

## Support Policy

| Version | Supported | Security Fixes | Bug Fixes |
|---------|-----------|----------------|-----------|
| 2.x | ✅ Yes | ✅ Yes | ✅ Yes |
| 1.x | ❌ No | ❌ No | ❌ No |
