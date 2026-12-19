# Zap v2.11.19 Release Notes

## Release summary

- B4 acceptance contract certified: genuine Zap-produced-seed evidence passed on Linux x86_64, Windows x86_64, and macOS ARM64 in CI run 50457457324.
- Zap-owned VM coverage complete: 66/66 opcodes and 31/31 builtins, CI-proven.
- Seed frontend ownership complete (f1–f5): try/except/raise, break/continue, field/method access, classes/constructors, and import/export with nested-function closures.
- Seed lowering gate: 1,263 fixtures CI-proven.
- Runner entry: single-file and import-inlining execution with guest `argv` support.
- Seed production is fast and deterministic: shared return dispatch and `-O0` seed C compile (seed production went from hours to seconds), deterministic Mach-O `LC_UUID` with ad-hoc re-signing on macOS, and CRLF-normalized evidence comparisons for Windows seed stdout.

## Platform support

- Linux x86_64: tested (genuine Zap-produced-seed evidence passed)
- macOS ARM64: tested (genuine Zap-produced-seed evidence passed)
- Windows x86_64: tested (genuine Zap-produced-seed evidence passed)

## Security

- RustSec advisories remediated by lockfile updates: `serde_json` 1.0.154 → 1.0.157 and `url` 2.5.8 → 2.5.9.
- `certification_ready=true` applies to Zap-produced seeds only; cargo-built Rust seeds remain `certification_ready=false`.

## Implemented scope

This release includes the following implemented features and improvements:
- B4 acceptance-contract certification backed by three-platform genuine-seed evidence (validation parity, rust-free checks, acceptance, three-stage self-hosting, second-stage rebuild, clean-environment, and byte-determinism gates)
- Complete Zap-owned VM opcode and builtin coverage
- Complete Zap-owned seed frontend (try, break/continue, field/method, class, import/closure)
- General-purpose Zap-produced seed with `zap run <file> [args...]` and `zap --help` dispatch
- Typed scalars and real compact JSON in the C seed runtime, dynamic heap registry with interned scalars, and output flushing on `exit()`

## Deferred scope

The following remain deferred for future releases:
- The shipped CLI is still the Rust reference implementation (`self_hosted=false`); a Zap-owned shipped CLI is the next stage
- Rust remains the reference owner of complete language semantics
- `native/src/stdlib_catalog.rs` catalog completion (held pending owner go-ahead)
- Full framework ecosystem expansion
- Package registry and broad async feature expansion beyond the current bounded foundation
