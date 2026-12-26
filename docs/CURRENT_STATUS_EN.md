# Zepa Current Status

**Status label:** active
**Latest release:** [v2.13.0](https://github.com/hidecard/zepa/releases/tag/v2.13.0) (published 2026-12-26, tag on master `f18556d`; CI #1285 15 passed / 0 failed / 1 macOS-runner-cancelled / 2 B4 skipped — not full green; previous [v2.12.0](https://github.com/hidecard/zepa/releases/tag/v2.12.0) was the first Zepa-named release (`zepa` binary; legacy `zap.toml`/`ZAP_*` fallbacks). B4 acceptance-contract certification re-earned under the Zepa name 2026-12-25 (full-evidence CI #1231, 20/20 on master `32e80f9`). Shipped CLI is the Rust reference (`self_hosted=false`). Previous release v2.11.19 (Zap-named assets, 2026-12-20; no macOS x64 archive).
**Current release line:** v2.13.0
**Bootstrap stage:** B4 certified (acceptance-contract scope; re-earned under Zepa name, CI #1231 20/20; Rust remains reference owner)
**Last updated:** 2026-12-26 (master `f18556d`, v2.13.0 released; package registry live with test/json/log/sqlite/jwt 0.1.0 (usable with the v2.13.0 binary; env/datetime/csv/http/markdown prepared, registry push pending); B4 re-earned under Zepa name 2026-12-25, full-evidence CI #1231 20/20 on `32e80f9`; genuine Zap-era evidence: CI run 50457457324)
**Roadmap phase:** Phase 0 — self-hosting and B4 certification; later AI-native phases remain planned and are not represented as completed product capability.

> Zepa is a Rust reference/native implementation. The Zepa lexer, parser, type-checker, and typed-IR work under `bootstrap/` remains provisional and corpus-limited. Recent B4 work has migrated bounded Zepa-owned runtime/lowering slices for numeric and generic collections, strings, options/errors, locals, function frames, and closure captures. A new `driver_compile_c_source()` path now promotes, lowers, validates, and emits C through the Zepa-owned backend, with a dedicated CI gate. B4 was **certified within its acceptance-contract scope** (see "B4 status" below): first earned under the former Zap name in CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324), re-earned under the Zepa name in full-evidence CI #1231 (20/20, master `32e80f9`, 2026-12-25) with genuine seed evidence on Linux, Windows, and macOS. Full production compiler ownership beyond that scope remains incomplete and Rust remains reference owner.

The attached AI-native roadmap is adopted as the repository-level sequence: Phase 0 B4 certification; Phase 1 language/runtime reliability; Phase 2 developer experience; Phase 3 machine-readable AI interfaces; Phase 4 permission-aware agent tools; Phase 5 real-world applications; Phase 6 provider-neutral AI application contracts; and Phase 7 community/adoption. Existing CLI, LSP, package, Web, SQLite, and AI starter foundations are audited and extended rather than treated as production-complete by default.

## Package registry and community (2026-12-26)

- **Registry live:** static index at [https://zepalang-dev.github.io/zepa-packages/index.json](https://zepalang-dev.github.io/zepa-packages/index.json)
  (repo [ZepaLang-Dev/zepa-packages](https://github.com/ZepaLang-Dev/zepa-packages),
  head `f0cc351`, Pages main/root, validate workflow #1 green; templates index
  lists the four bundled `zepa new` templates `hello`/`cli`/`api`/`library`).
- **First official packages 0.1.0:** `test` (assertion helpers + case runner),
  `json` (safe decode, dotted path lookup, merge, pretty print), `log` (leveled
  structured logging, text + JSON lines) — zero permissions, zero dependencies,
  SHA-256-checksummed `.pkg` artifacts, `zepa >=2.12.0`.
- **Signing pending:** index is checksum-verified only; maintainer
  `index.json.asc` signing is not done, so signature verification is not claimed.
- **CLI commands in released v2.13.0:** `zepa search`/`info`/`add`
  (resolve + lock + install, permission prompt)/`remove`/`clean`/
  `publish --dry-run` plus `.pkg` extraction and import resolution landed
  on master (mega-batch, locally verified cargo test 402 passed / clippy
  clean / `zepa add json` import e2e); they shipped in v2.13.0 (2026-12-26).
  Resolver backtracking and `ZEPA_OFFLINE` parsing fixes (`ff1aaa2`) also
  shipped in v2.13.0.
- **Typed IR (next-14, in v2.13.0):** reference typed-IR `inferred_type` now
  resolves homogeneous `list<T>`/`map<text,T>` (heterogeneous stays
  `list<any>`/`map<text,any>`), earlier declarations, function return
  types, indexing, conditionals (incl. `option<T>`), and bool-only
  `and`/`or`; assignments carry `inferred_type` too. Owned
  `inferred_type_for` no longer defaults names/calls to `number`
  (unknown instead) and checks every map entry. Nested-block typed-IR
  nodes and member/await inference remain partial.
- **try/except runtime errors (in v2.13.0):** `try` now also catches
  runtime/builtin errors (e.g. `from_json` on invalid JSON, division by
  zero, failed `assert`), binding the message text; previously only
  `raise` was catchable, which broke the json package's
  `json_is_valid`/`json_decode_or`. Internal errors and resource-limit
  exhaustion still propagate. Seed-VM parity is a follow-up.
- **Community:** good-first issues #37–#46 bodies refreshed; new batch
  #49–#58 opened (docs/examples/tests/MM translation); roadmap update posted
  in [Discussion #28](https://github.com/hidecard/zepa/discussions/28).

## Proven state (2026-12-20)

Current focus is the language itself; the Web framework is set aside until the language/bootstrap work is further along. The latest published release is **v2.12.0** (first Zepa-named release; B4 acceptance-contract certification re-earned under the Zepa name in CI #1231, 20/20), tagged at `5420fce` after disclosed retargets (`04da918` -> `0b07cce` -> `5420fce`, preflight test-script fixes only, before any binary assets had been published; disclosed in the release notes). Native binary assets are **published** (18 assets: Linux x86_64, macOS ARM64 and Windows x86_64 archives with SHA-256 checksums, detached signatures, manifest and signed provenance; no macOS x64 archive). Zepa CI run 50610181830 passed 11/11 on `5420fce` and Zepa Native Release #85 succeeded. Clean-machine install verification is still pending.

- **VM:** Zepa-owned VM coverage **66/66 opcodes + 31/31 builtins, CI-proven**.
- **Seed lowering gate:** **1,263 fixtures** run in CI.
- **Runner r1–r3:** single-file running, import inlining, and guest `argv` are in.
- **General-purpose seed s1–s3:** `seed_main` entry and its exit surface are in.
- **Seed frontend:** f1 `try`/`except`, f2 `break`/`continue`, and f3 field/method access are landed; the f3 guard fix (`306ad5c3`) passed CI run [49934258199](https://github.com/hidecard/zepa/actions/runs/49934258199) (all jobs success except Sonar, which was cancelled). f4 (class definitions) is landed with CI green after the stale-host-while-condition guard fix (`fd6e6e20`). f5 (import/export statement lowering and nested-fn closures) is landed with CI green after the parse-shape fix (`22c0729a`, CI run [50053465353](https://github.com/hidecard/zepa/actions/runs/50053465353); Rust quality checks success including seed lowering 1,263 fixtures and VM opcode coverage).
- **B4 certified:** genuine Zepa-produced-seed three-platform evidence passed in CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324) (validation parity, Rust-free contract, manifest, full acceptance, three-stage, second-stage, clean-environment, byte-determinism on Linux/Windows/macOS). `certification_ready=true` applies to Zepa-produced seeds only. The `stdlib_catalog` update remains held pending its own go-ahead and test run.

This section supersedes the older CI-run notes that previously stood here (the December 9 parity-step failure and related runs); those remain in git history and the changelogs as historical record.

## Current bootstrap ownership

| Section | Current status | Remaining |
|---------|----------------|-----------|
| Parser | Partial / candidate | Full grammar ownership |
| Type inference | Partial | Complete flow-sensitive inference for arbitrary programs |
| Generics | Partial | Full language-level semantics |
| Collections | Partial | Arbitrary heterogeneous collection + full integration |
| Diagnostics | Partial | Full parity with the reference error matrix |
| Typed-IR | Partial | Arbitrary blocks / nested loops / complete integration |
| Package/Build | Partial | Actual compiler artifact production + ownership transfer |
| VM | 66/66 opcodes + 31/31 builtins CI-proven (2026-12-17) | Arbitrary compiler-generated bytecode / full production ownership |
| Platform seed | General-purpose Zepa-produced seed; genuine three-platform evidence passed 2026-12-19 | Production ownership beyond B4 acceptance scope |
| B4 self-hosting | **Certified (acceptance-contract scope)** | Complete Zepa-owned production ownership beyond the B4 contract; Rust remains reference owner |

Map-literal inference counts every entry (heterogeneous maps infer `map<text,any>`; only `{}` takes a context value type), and nested-map indexing keeps the full value type.

## Release and provenance

The latest published release is v2.12.0 (tag on master `b7cca68`, 18 assets, checksums/signatures verified). The previous v2.11.19 was Zap-named (tagged at `5420fce` after disclosed retargets). The v2.11.12 tag was preserved after its macOS ARM64 release workflow failed, and no public v2.11.12 release was published; its tag and workflow record remain immutable incident evidence. v2.11.13 was published only after source validation, all three native platform jobs, Publish, checksum/manifest/provenance checks, and isolated-keyring signature verification passed. v2.11.14 was then published only after the same source, Linux x86_64, macOS ARM64, Windows x86_64, Publish, checksum/manifest/provenance, and isolated-keyring signature checks passed. v2.11.15 was published after its immutable-tag release workflow initially encountered the known macOS target-native response race, the failed macOS job was safely rerun without moving the tag, and source validation, all three native platform jobs, Publish, checksum/manifest/provenance, and isolated-keyring signature checks then passed. v2.11.18 was published after its exact preflight, source validation, all three native platform jobs, Publish, checksum/manifest/provenance, and isolated-keyring signature checks passed. A later release must use a new tag and must not rewrite prior tags (sole disclosed exception: the v2.11.19 retargets above, before any binary assets existed). Each published release includes a versioned manifest, aggregate checksums, detached signatures, and a signed provenance asset.

The versioned provenance asset is the canonical machine-readable record for release identity. It records the source URI, tag/ref, source commit, workflow run ID, reproducible manifest and checksums, signing metadata, and artifact subjects with their SHA-256 digests and sizes. The release verifier checks this record together with the downloaded archives and signatures.

## CI release-version validator hardening (P0 follow-up)

The `scripts/validate_release_version.sh` validator was hardened so that:
- `read_cargo_version` strips trailing CR (`tr -d '\r'`) before the sed match, so `core.autocrlf=true` Windows checkouts of `native/Cargo.toml` still yield the correct Cargo version.
- `read_lock_version` adds a per-line `sub(/\\r$/, "")` so the awk `name = "zepa-native"` match and the subsequent `version = ` extract succeed even when the lockfile was checked out with CRLF endings. CI runs on Linux with LF and was already correct; this prevents the same regression from breaking CI if a future change ever loosened the LF-only assumption.
- `read_cli_version` only invokes `ZEPA_CLI_BINARY` when the path is an existing executable, only falls back to `cargo run` when cargo is on PATH, and degrades to a recorded `<missing>` row when neither is available — so the validator no longer cascades into a non-zero shell exit when the binary or toolchain is missing, and the gate reports the failure cleanly with exit 1.
- When the native CLI binary is missing, the validator now provides helpful build instructions: `cargo build --release --manifest-path native/Cargo.toml`, `mkdir -p bin`, and `cp native/target/release/zepa bin/zepa` (platform-specific commands).

`scripts/test_validate_release_version.sh` now includes a CRLF regression block that builds a CRLF-ending copy of `native/Cargo.lock`, runs the same awk block, and asserts the result equals the current Cargo version. With the old awk block (no CR strip) the result is empty; with the hardened awk block the result equals the current version, demonstrating the regression would now be caught.

All CI artifact uploads already use `if-no-files-found: warn` so a missing evidence file does not cascade a gate failure.

A new `scripts/bootstrap/assert_clean_repo_root.sh` CI assertion closes the TODO.md "temporary file cleanup via trap + CI assertion" P0 follow-up. It runs a representative subset of bootstrap verifiers (success and forced-failure paths) and fails nonzero if any `$ROOT_DIR` scratch artifact remains after EXIT, providing a deterministic regression gate for the missing-trap class of bugs. The primary subset covers the three scripts that previously lacked a complete EXIT trap (`verify_b1_lexer.sh`, `verify_b1_general_parser.sh`, `verify_b1_token_native_indentation.sh`). A secondary subset exercises B1/B3/B4 verifiers refactored to use the `run_zepa()` helper so the in-flight portability refactor stays cleanup-safe end-to-end before commit. The gate is wired into `make test` as `bootstrap-clean-repo-test`. The gate uses a before/after repo-root snapshot diff so it stays correct in developer environments where `zepa lsp` creates its own `.zepa-*.zp` files in the workspace root — those are captured in the baseline and ignored, while only files introduced by THIS gate run are flagged. `scripts/bootstrap/verify_b1_lexer.sh`, `verify_b1_general_parser.sh`, and `verify_b1_token_native_indentation.sh` were hardened so every `$ROOT_DIR` `mktemp` scratch file is cleaned on both success and abnormal exit paths.

A binary-lag regression block was added to `scripts/test_validate_release_version.sh`: when `ZEPA_CLI_BINARY` points at a binary whose `--version` output reports an older release line than `native/Cargo.toml`, the validator must now report FAIL on the `zepa --version` row (exit 1); when the binary matches, it must still report PASS. This closes the failure mode where a committed `bin/zepa` lags behind the Cargo source version.

A `scripts/bootstrap/run_zap_refactor_smoke.sh` gate exercises the full 150-script `run_zepa()` portability refactor through three phases (bash -n parse check, end-to-end smoke run with a 60s per-script timeout, and a before/after repo-root diff) and is wired into `make test` as `bootstrap-refactor-smoke-test`. The before/after diff distinguishes script-induced leaks from pre-existing scratch files; this was important because a running `zepa lsp` was discovered to actively create `.zepa-*.zp` files in the workspace root as a side-effect of analyzing open editor buffers — a fact that explained previously-anomalous `assert_clean_repo_root.sh` reports. Both new gates are also wired into `.github/workflows/ci.yml` so they run on every push and PR alongside `scripts/test_validate_release_version.sh`, giving concrete cleanup-safety evidence for the in-flight `run_zepa()` portability refactor at the CI level rather than only locally.

## P0 release gates completion

All P0 release gates have been completed:
- **P0.1 Native CLI release gate**: Enhanced version validation with helpful build instructions when binary is missing, and successful integration with CI workflow.
- **P0.2 Cross-platform release verification**: Complete cross-platform builds for Linux x86_64, macOS ARM64, and Windows x86_64 with comprehensive release verification scripts.
- **P0.3 Runtime/security regression gates**: Added focused regression tests for filesystem race boundary, DNS-to-connection pinning, and dependency license checking. All integrated into release preflight.

## P1 language platform completion

All P1 language platform tasks have been completed:
- **P1.1 Install and onboarding**: Complete installation guides for all platforms, end-to-end tutorial, comprehensive language reference, and 10 example projects.
- **P1.2 Standard library baseline**: Established public API policy, compatibility policy, and stable APIs for all major modules with comprehensive documentation and tests.
- **P1.3 Tooling**: Stable contracts for all CLI commands (`zepa fmt`, `zepa test`, `zepa check`, `zepa doc`), complete LSP support with hover, diagnostics, document symbols, and signature help, deterministic formatter, and comprehensive error messages.
- **P1 Package ecosystem**: Complete package manifest schema, semantic version range support, lockfile format, all package management workflows, registry API implementation, and offline build support.

## Active implementation status

| Area | Status label | Current boundary |
|---|---|---|
| Native compiler/runtime | active | Rust remains the reference owner for complete semantics and supported release targets. |
| B0 artifacts | completed | Canonical tokens, AST, diagnostics, metadata, VM, and platform-seed fixtures are reproducible. |
| B1 lexer/parser candidates | provisional | Candidate output is checked only against the owned corpus and does not replace the Rust pipeline. |
| B2 type-checker candidate | provisional | Includes selected declarations, conditionals, functions, calls, bounded list-element diagnostics, a paired nested-list index slice, a bounded text-key map-element slice, a bounded direct-`is_some` branch-local option-narrowing slice, a bounded direct-`is_some` loop-body/loop-boundary restoration slice, and a bounded direct `is_option_none` else-body slice, a bounded direct bool-literal annotation slice, a bounded direct none-literal annotation slice, and a bounded exact `[1, 2]` list-literal annotation slice, the published v2.11.15 release adds a bounded exact `{"score": 7}` map-literal annotation slice, and the published v2.11.16 release adds a bounded exact direct `some(1)` option-constructor annotation slice; the v2.11.18 preparation adds an A2 expression matrix for exact numeric addition, text addition, boolean logic, comparison, result construction, list arithmetic, and map arithmetic; the current A3 checkpoint adds a Rust-backed generic `identity<T>`/`same<T>` declaration slice with AST metadata, inferred identity calls, multiple-parameter substitution, structural `option<T>` and `result<T>` wrapper substitution, generic arity diagnostics, conflict diagnostics, runtime substitution checks, exact malformed generic-header rejection cases, a bounded structural `list<T>` wrapper pair, a bounded structural `map<K,V>` wrapper pair with nesting-aware signature splitting, a bounded cross-module exported-generic signature pair, an explicit generic-call deferred probe, generic class/alias deferred probes, one bounded generic identity typed-IR metadata slice, one Rust-reference generic-function LSP hover metadata slice, one Rust-reference generic document-symbol detail slice, and one bounded Rust-reference generic signature-help metadata slice. |
| Typed-IR candidate | provisional | Covers the existing annotated declaration slice and one exact generic `identity<T>` metadata slice; Rust remains the reference emitter. |
| Malformed-source safety | regression-gated | A small invalid-source corpus must fail nonzero without panic or unchecked-unwrap signatures; this is a safety regression gate, not compiler-ownership evidence. |
| B3 package/build foundations | reference-only | Offline and deterministic foundation checks do not transfer compiler ownership to Zepa. |
| B4 self-hosting | certified (acceptance-contract scope) | Genuine Zepa-seed evidence passed all three platforms 2026-12-19 (CI run 50457457324); production ownership beyond contract scope and `stdlib_catalog` remain open |

## Next bounded work

The v2.11.8 release added a bounded `map<text,number>` element indexed by a text literal and a paired incompatible assignment to the B2 evidence corpus. The v2.11.9 release added a bounded direct-`is_some` branch-local narrowing case for a tracked `option<number>` inside one indented `if` body, with a paired incompatible payload assignment. The v2.11.10 release records the branch-hygiene audit, safe no-merge decision, and intentional retention of the superseded `fix/json-cycle-guard` history. The v2.11.11 release completed the bounded direct-`is_some` loop-body case for a tracked `option<number>` and verified that the original wrapper type is restored after the loop through a paired incompatible assignment. The v2.11.12 tag attempt added the separately evidenced direct `is_option_none` else-body case for a tracked `option<number>`, but its release workflow failed on the macOS ARM64 target-native web-server test and no public release was published. The v2.11.13 corrective release completed that bounded evidence together with the validated cross-platform test-harness fix; its native release workflow and public artifact verification passed. The published v2.11.14 release records three separately evidenced direct annotation cases: direct `true`/`false` assignment to `bool` is accepted while a direct numeric literal assigned to `bool` is rejected; direct `none` assignment to `none` is accepted while a direct boolean literal assigned to `none` is rejected; and the exact `[1, 2]` literal is accepted as `list<number>` while assigning it to `text` is rejected. Each pair uses a stable candidate diagnostic and remains limited to its owned corpus shape. The published v2.11.15 release adds one separately evidenced exact map-literal annotation case: `{"score": 7}` is accepted as `map<text,number>`, while assigning it to `text` is rejected with the stable candidate diagnostic. A narrow native test-harness hardening now reads HTTP responses through declared `Content-Length` rather than waiting for socket EOF, and the current master-only follow-up retries one exact transient `400`/`zepa-1` first response on macOS targets; these changes affect test determinism only and do not transfer network or compiler ownership. The published v2.11.16 release adds one separately evidenced exact option-constructor case: `some(1)` is accepted as `option<number>`, while assigning it to `text` is rejected with the stable candidate diagnostic. The v2.11.18 preparation line adds the A2 exact-expression matrix, including the exact list/map arithmetic cases, with only Rust-confirmed incompatible pairs and must continue with separately evidenced B0-safe work rather than generalizing these slices. These remain corpus-limited B0-safe increments; broader basic-type and collection inference and general type-checker ownership are deferred. Broader B2 inference and diagnostics must continue through separately evidenced fixtures. Malformed-source no-panic behavior remains regression-gated, and candidate typed-IR production will be extended only from the same owned analysis. The current A3 parser checkpoint also records exact Rust-backed rejection for empty, duplicate, and invalid lowercase generic parameters, plus bounded accepted/rejected `list<T>` and `map<K,V>` wrapper pairs, a bounded cross-module exported-generic signature pair, a Rust-reference-only nested `option<list<T>>` substitution probe, Rust-reference-only generic declaration scope probes, an explicit `identity<number>(1)` deferred probe, generic class/alias deferred probes, bounded generic identity typed-IR metadata parity, bounded generic-function LSP hover metadata, bounded generic document-symbol detail metadata, and bounded inferred generic signature-help metadata; broader malformed-header parsing, imported-body checking, explicit-call syntax, class/alias expansion, and broader collection substitution remain deferred; the nested option/list and declaration-scope probes are reference-only and are not mirrored by the provisional candidate. Broader generic declarations, constraints, explicit generic call arguments, generic classes and aliases, nested maps, deeper nested inference, compound guards, loop mutation, reassignment invalidation, arbitrary program parsing, package/build ownership, VM ownership, and platform-seed self-hosting remain deferred until their acceptance criteria are met; the bounded A3 slice does not close the A3 gate.

## Developer environment

Run `make doctor` before local validation. It reports Cargo, Rust, rustup, Python, cargo-audit, the pinned toolchain, host target, and the selected `ZEPA_BIN` or built runtime separately. Normal mode reports an incomplete environment without pretending that tests failed; `make doctor` can be followed by `bash scripts/doctor.sh --strict` when all prerequisites are required.

## Status policy

This page is the current-status index. Historical release notes and changelogs remain immutable records and should not be read as current implementation claims. Any behavior change must update the relevant English/Burmese contract, fixture, ownership record, validation gate, and release documentation together.

## Compiler maturity phase (from 2026-12-20)

B4 certification closes the bootstrap acceptance contract; it does not make Zepa a Rust-free production language. The shipped CLI is still the Rust reference (`self_hosted=false`), and parser, type inference, typed IR, and diagnostics remain partial/corpus-limited. Zepa now moves from feature expansion to a **compiler maturity phase**, in this order:

- Diagnostics parity: embedded parser/lexer `at L:C` spans now surface as CLI JSON/LSP line/column (not pinned 1:1); lexer failures classify `SyntaxError`/`ZEPA-SYNTAX-001`; parity gate covers missing bracket, unterminated string, invalid integer, return mismatch, call arity.
- Type inference (next-12): parameters are in scope for call checking, unary/comparison returns infer, map literals infer from every entry (`{}` takes context type), nested `map<text,map<...>>` index types parse fully, and `is_some(m) or flag` no longer unsoundly narrows.
- Generic methods + named arguments (next-17): class registration keeps method type parameters and the method binder substitutes them like generic functions (previously every generic method call failed at runtime); `export`/visibility/`async` headers are visible to the static checker; named call arguments bind by parameter name statically (reordered generic calls infer the same substitution, defaults may be skipped, unknown/duplicate/positional-after-named/missing-required match runtime wording).
- Guest builtins: crypto `sha256`/`hmac_sha256`/`hmac_sha256_base64url`/`base64url_encode`/`base64url_decode`/`constant_time_equals` (pure text, JWT HS256 ready) and SQLite `db_open`/`db_exec`/`db_query`/`db_close` (capability-gated, workspace-confined paths, bound parameters, authorizer + caps, fail-closed in browser build) — unblocks `sqlite`/`jwt` packages. `stdlib_catalog` entries still held for Smith go-ahead.
- **P0 — Compiler correctness:** arbitrary-program parser completeness, complete type inference (incl. generic semantics), general typed-IR production, diagnostic parity with the Rust reference.
  - Owned-parser nesting parity (next-11): the 64-level cap now also covers block (indentation) and generic type-annotation (`list<...>`) nesting in `bootstrap/b1/parser.zp`, and the canonical `parse_general` entry point runs the nesting diagnostic instead of bypassing it; messages match the Rust reference (`block nesting too deep`, `type annotation nesting too deep`). Expression-chain length and direct sequence/token entry points remain deferred.
  - Parser arbitrary completeness (next-15): the Rust reference now parses `elif` chains (desugared to nested `if`, capped at 256 branches, matching the owned parser's node shape) instead of rejecting them with a misleading token error; bare reserved keywords (`say`, `import`, `let`, ...) and malformed unquoted import paths (`import 123`) are syntax diagnostics instead of `check`-valid undefined names; the postfix chain cap now accepts exactly 256 links like the binary chain. Owned parser: flat operator/postfix chains and `elif` runs are capped at 256 in `nesting_diagnostic`, and comment-line filtering is iterative instead of recursing per source line. Direct sequence/token entry points remain deferred.
  - Owned-parser delimiter diagnostics (next-16): `delimiter_diagnostics` is stack-based, so mismatched pairs (`([)]`, `{"a": [1}]`) and unclosed braces are diagnostics instead of silent accepts; spans are expression-relative like the Rust reference (`expected ']' at 1:6`, `expected ')' at 1:7`, `expected '}' at 1:8`) instead of the old hard-coded 1:6/1:4, and unmatched closers report `expected expression, got RBracket/RBrace/RParen`. Gate: `scripts/bootstrap/verify_b1_delimiter_diagnostics.sh` (not yet CI-wired; workflow change is Browser-direct).
  - CI #1283 B0-B2 fix: the owned parser now parses `async fn` headers (`is_async: true`, correct name) and `await` expressions (kind `await`) matching the Rust reference AST for `await_expression.zp` (previously name `nc fn main`, `is_async: false`, value name `await future`); delimiter EOF spans use the last real token end instead of the trailing-newline EOF token, so `missing_closing_bracket` again reports `expected ']' at 1:6` and the B1 parser candidate gate passes.
  - CI #1284 B0-B2 fix: the Python parser host (`host/zepa-parser-host/parser.py`) now mirrors the owned parser — `await` expressions parse as kind `await` (previously name `await future`) and delimiter diagnostics are stack-based with expression-relative spans (`expected ')' at 2:17`/`1:5`/`2:9`, mismatched/unclosed braces rejected) instead of depth counters with hard-coded 1:6/1:4; the stale `malformed_recovery` Python fixture now expects `expected ']' at 1:2`. The B1 no-Rust proof gate passes 74/0 (1 skip).
- **P1 — Runtime/package reliability:** VM semantic completeness beyond opcode coverage, package/build ownership, reproducible compiler builds, native release assets populated for v2.11.19.
- **P2 — AI-native interfaces and stdlib:** versioned machine-readable diagnostics (`zepa check --json` schema), project inspection, permission-aware agent tools with audit logs; `stdlib_catalog` only after its own go-ahead, test plan, and compatibility requirements.
- **P3 — Real-world validation and community:** CLI/database/Web applications built in Zepa, then adoption work. The Web framework stays set aside until the language work is further along.

## Open pull request audit (2026-12-20)

- **PR #20** (Typed IR candidate semantics, head `37336bd`, 2026-09-10) and **PR #21** (B4-FULL-018, head `7004556`, 2026-09-16) predate B4 certification and the current `master`. Their diffs against their merge bases are large and deletion-heavy relative to today's tree, and the B4/typed-IR state they describe has been superseded on `master`. Recommendation: **do not merge as-is**; close as superseded after owner confirmation, and re-derive any still-wanted slice as a fresh, separately evidenced increment on current `master`.

**SDKs live (v0.2.0, 2026-12-24):** `npm install @zepalang/sdk` · `pip install zepa-sdk` · `cargo add zepa-sdk` · `go get github.com/ZepaLang-Dev/zepa-sdk-go@v0.2.0`. Announcement: https://github.com/hidecard/zepa/discussions/36

### B4 status (single canonical statement)

- **Certified:** the B4 acceptance contract was certified under the former **Zap** name on 2026-12-19 (master `687b11e3`, CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324)) — genuine seed evidence passed on Linux, Windows, and macOS within that contract scope — and re-earned under the **Zepa** name on 2026-12-25 (master `32e80f9`, full-evidence CI #1231, 20/20).
- **Re-earned (Zepa):** after the 2026-12-22 rename to Zepa, full-evidence CI #1231 on master `32e80f9` (2026-12-25) passed **20/20 jobs — 0 failed / 0 cancelled / 0 skipped** — including B4 Platform Evidence on Linux (2h59m), Windows (4h14m), and macOS (3h37m) and the B4 cross-platform comparison, so B4 is claimed certified under the Zepa name within the same acceptance-contract scope. Fast-tier CI passes alone (B4 jobs skipped) are still not B4 proof.
- **Boundary:** certification covers the B4 acceptance contract, not production Zepa-only ownership. The shipped CLI is still the Rust reference (`self_hosted=false`); v2.12.0 is tagged at `b7cca68`.
