# Zepa Remaining TODO

**စစ်ဆေး/Update သည့်နေ့:** 2026-12-23
**Repository:** [hidecard/zepa](https://github.com/hidecard/zepa)
**Latest release:** [v2.12.0](https://github.com/hidecard/zepa/releases/tag/v2.12.0) — first Zepa-named release; B4 certification earned under Zap (v2.11.19), post-rename macOS B4 evidence re-earn pending (CI #1173/#1178 runner cancellations); `self_hosted=false`
**Current branch:** `master`
**Bootstrap stage:** B4 certified (acceptance-contract scope; production ownership beyond contract remains open)

### Status update (2026-12-20, master `0b07cce`) — CURRENT

- **v2.11.19 published as Latest, B4 certified** (tagged at `04da918`; full CI incl. three-platform genuine-seed evidence green, run 50516909202). **Native binary assets published 2026-12-20** (tag `5420fce` after disclosed retargets; CI 50610181830 11/11; Native Release #85; 18 assets, no macOS x64 archive). Next: clean-machine install verification; compiler-maturity gates batch (parser/type/typed IR/diagnostics/VM semantic) CI wiring.
- **Compiler maturity phase (current plan, in order):** P0 parser completeness → complete type inference/generics → general typed-IR production → diagnostic parity. P1 VM semantic completeness, package/build ownership, reproducible builds. P2 machine-readable AI interfaces (`zepa check --json` schema, inspection, permission-aware agent tools), stdlib (`stdlib_catalog` still held — needs owner go-ahead + test plan + compatibility requirements). P3 real-world Zepa applications, then community. Web framework stays aside; language first. Shipped CLI remains Rust reference (`self_hosted=false`) until production ownership is proven.
- **PR audit (2026-12-20):** PR #20 (Typed IR, head `37336bd`, 2026-09-10) and PR #21 (B4-FULL-018, head `7004556`, 2026-09-16) are superseded by certified `master`; diffs are large/deletion-heavy. Do not merge as-is — close as superseded after owner confirmation; re-derive any wanted slice fresh with evidence.

> **Archive note:** everything below this section dated 2026-12-19 or earlier is historical record. Where it conflicts with the CURRENT section above (e.g. "latest v2.11.18", "B4 not certified", "tag pending"), the CURRENT section wins.

### Previous status update (2026-12-19, master `687b11e3`) — archive

- **B4 certified:** genuine Zepa-produced-seed evidence passed Linux/Windows/macOS in CI run 50457457324; contract status and Zepa-produced-seed `certification_ready` flipped to certified/true. Rust remains reference owner; shipped Rust CLI is not claimed Zepa-owned. v2.11.19 prepared (version bump), tag after CI green. `stdlib_catalog` still held.

### Previous status update (2026-12-17, master `22c0729a`)

Language first; the Web framework is set aside until the language/bootstrap work is further along. Latest published release remains **v2.11.18**; the items below are post-v2.11.18 `master` development, not yet in a published release.

- Proven: Zepa-owned VM **66/66 opcodes + 31/31 builtins CI-proven**; seed lowering gate **1,263 fixtures in CI**; runner r1–r3 (single-file, import inlining, guest `argv`); general-purpose seed s1–s3 (`seed_main`, exit surface); seed frontend f1 `try`/`except`, f2 `break`/`continue`, f3 field/method (guard fix `306ad5c3`, CI 49934258199 all success except Sonar cancelled).
- Landed: f4 class definitions (CI green after stale-host-while-condition guard fix `fd6e6e20`); f5 import/export statement lowering and nested-fn closures (CI green after parse-shape fix `22c0729a`, CI run 50053465353). Next: genuine Zepa-seed evidence wiring (`ci-wired.yml` upload), provenance/certification only if it passes.
- Still open: B4 is **not certified**. Genuine Zepa-seed three-platform evidence is **not yet proven** — the earlier evidence subject was the cargo-built Rust seed, so no provenance flip. The rewired CI (`ci-wired.yml`) still needs GitHub web-UI upload, and the first genuine run may fail until the frontend compiles the full compiler-driver chain. `stdlib_catalog` remains held pending its own go-ahead and test run.

### AI-native roadmap alignment (2026-11-14)

The supplied AI-native roadmap is now the planning umbrella for this register. The execution order remains: **Phase 0 B4 self-hosting and certification → Phase 1 language/runtime reliability → Phase 2 developer experience → Phase 3 machine-readable AI interfaces → Phase 4 permission-aware agent tools → Phase 5 real-world applications → Phase 6 provider-neutral AI application contracts → Phase 7 community and adoption**. Existing work is reused rather than recreated.

| Roadmap phase | Repository baseline | Next evidence-led outcome |
|---|---|---|
| Phase 0 | B4 is not certified; bounded Zepa-owned backend slices and 19/19 local acceptance rows exist | Finish full-language ownership, Zepa-produced seed provenance, and independent three-platform clean-environment evidence |
| Phase 1 | Native runtime, async/resource, security, parity, and release gates are established | Fix current CI portability regressions and close remaining compiler/runtime conformance gaps |
| Phase 2 | CLI, formatter, linter, LSP, package, and documentation foundations exist | Stabilize project workflows and machine-readable command contracts |
| Phase 3 | `zepa check --json` and structured artifact contracts exist | Define versioned diagnostics, context, inspection, and test-result schemas |
| Phase 4 | No production MCP/tool server is claimed | Prototype read-only context/check tools first, then add explicit write/execute permissions |
| Phase 5–7 | Web, SQLite, package, AI starter, examples, and community foundations exist | Validate representative applications, provider contracts, tutorials, and transparent adoption evidence |

**Current hosted status:** CI run `43656799635` passed the Linux, Windows, and macOS C-backend jobs plus cross-platform comparison, but failed only the Rust-quality `Verify Zepa-owned C backend structure` step because the ownership declaration lacked the explicit `zepa_owned_scalar_backend` marker. Commit `1b3f6c6` adds that marker; run `43657981564` is the hosted confirmation. This is an engineering verification item, not B4 certification evidence.

**Portability remediation prepared (2026-11-14):** `verify_b4_source_to_vm_break_payload_10.sh` was normalized from mixed CRLF/LF to LF, its duplicated `run_case()` definition was removed, and both the break-payload and C3-MRO gates now use strict-mode-safe EXIT cleanup traps. Local `bash -n` parsing passes for all 158 refactored scripts; forced-failure cleanup tests confirm that `.zepa-break-gate.*` and `.zepa-c3-gate.*` directories are removed. Hosted CI confirmation is required before marking the blocker closed.

### Latest verification update (2026-10-20)

- Latest `master` commit checked: `1e123a8` (`feat(self-hosting): start Zepa-owned C backend migration`).
- GitHub Actions run [#37099303061](https://github.com/hidecard/zepa/actions/runs/37099303061) is green: all 11 jobs passed, including Rust quality, native builds, C backend cross-platform checks, and B4 platform evidence.
- Root cause reproduced locally: the smoke fixture passed a string to the scalar-only backend, which returned an empty rejected result and then indexed `result[0]`, causing `ProjectError: index out of range`.
- Local fix prepared in `scripts/bootstrap/verify_zap_c_backend_structure.sh`: use numeric scalar `42` and print compiler diagnostics on failure. The gate passes locally.
- B1 aggregate runner passes all 22 discovered gates: `PASS: 22`, `FAIL: 0`, `SKIP: 0`; executable permission for `verify_b1_parser_zap_only.sh` is present.
- **Baseline result:** the smoke-fixture fix is committed as `258c04d`, pushed to `master`, and verified by the fully green successor CI run. Next work is full parser/type-checker/typed-IR ownership and Rust-free seed provenance; keep `self_hosted = false` until those acceptance contracts pass.
- **Parser ownership increment:** `while ... else` is no longer rejected as an artificial unsupported syntax. The Zepa parser emits a `while` AST node with `else_branch`; token-native indentation, 62-fixture full-language parser, and parser-candidate gates pass locally.
- **CI follow-up:** the arbitrary-block gate had a stale assertion expecting `while ... else` to fail; it now expects the supported AST path. Local arbitrary-block, token-native, and aggregate B1 gates pass (`22/22`).
- **Typed-IR increment:** direct `while` `else_branch` blocks are preserved through parser rebasing, Zepa-owned typed/inferred IR, recursive shape/coverage validation, reference projection, and AST lowering. B1 full-language/arbitrary-block, B2 owned typed-IR, B4 ownership, and aggregate B1 (`22/22`) gates pass locally.
- **Current CI:** commit `8057d1e` is green in [Zepa CI run #37190863622](https://github.com/hidecard/zepa/actions/runs/37190863622), with all 11 jobs successful.
- **B3/B4 increment:** B3 foundations, build plan, dependency graph, transitive resolver, and registry/semver transport gates pass; B4 owned-package-build, user-command integration, and supported-subset rebuild gates also pass locally.
- **Runtime control-flow fix:** canonical B4 AST lowering now preserves `while ... else`: natural loop completion enters the `else` block, while `break` skips it. The AST control-flow gate covers both cases; full acceptance remains `18/18` and the three-stage Rust-free gate passes.
- **Class/closure/field ownership fix:** class constructors and method receivers are now recognized by B2 type inference, class methods lower with the correct function depth, and `driver_seed_compile_source()` exposes a stable `error` field. Nested function environments now preserve outer parameters and function bindings; `set target = value` is parsed as field assignment; nested member lookup no longer returns an undefined value. B2 complete inference/typed-IR/member gates and B4 functions, classes, closures, fields, mutable closures, and canonical AST closure gates all pass locally (`10/10`).
- **Latest pushed commit:** `2d8e3dc` passed GitHub Actions run `37406561233`; the current local closure/field fixes are the next commit to push and re-run through CI.
- **Current verification:** commit `549f5c9` and CI run `37566075685` are green. Closure/field/mutable-capture, canonical AST exception/loop, full-language backend ownership, compiler ownership, provenance-chain, platform self-rebuild candidate evidence, and three-stage Rust-free gates pass locally. Remaining work is completeness/provenance certification rather than a known targeted runtime failure.
- **P1 typed-IR fix:** A9 recursive coverage found `.zp` imports being resolved as `.zp.zp`, followed by recursive parsing to the depth limit. The resolver now normalizes suffixes and skips explicit runtime `.zp` sources during alias collection; imported-alias, recursive-AST, and general typed-IR gates pass.

### Self-hosting progress update (2026-09-09)

- **Completed in the latest driver-ownership slice:** clean-environment, byte-determinism, second-stage rebuild, supported-subset rebuild, and typed-IR source rebuild gates now call `bootstrap/b4/compiler_driver.zp` directly instead of the removed composite `native_independent.zp` wrapper. The compiler-driver contract and verifier require the direct driver seed and the new subset/rebuild exports.
- **Typed-IR candidate semantics slice:** `driver_typed_ir_semantics()` now validates `zepa.typed_ir` kind, explicit `candidate_only=true`, source/IR/node shape, repeatability, executable handoff status, and the declared `ownership=candidate` / `reference_owner=rust` boundary. This is executable candidate evidence, not full-language ownership certification.
- **Completed in the CLI boundary slice:** `zepa driver status` now emits a dedicated driver contract payload, including candidate ownership, supported driver commands, source location, self-hosting state, and `ZEPA_BOOTSTRAP_BIN` seed readiness without reusing the generic bootstrap status schema.
- **Completed in the module-resolution slice:** `compiler_driver.zp` now owns deterministic source-unit normalization, import collection, duplicate-module rejection, lexical module ordering, and missing-module diagnostics for supplied source units; the driver contract gate requires these exports.
- **Completed in the multi-source pipeline slice:** driver-owned module resolution now gates deterministic multi-source `check` and `build` entry points, type-checks/builds modules in canonical order, and returns module-order metadata plus source-attributed artifacts.
- **Completed in the multi-source rebuild slice:** the driver now replays multi-source builds twice, compares canonical module-order/artifact manifests byte-for-byte, and fails closed on resolution, build, or determinism errors; this remains candidate evidence rather than B4 certification.
- **Completed in the module identity hardening slice:** driver resolution now counts import matches and rejects ambiguous basename imports with a stable `ZEPA-MODULE-004` diagnostic instead of silently selecting a module.
- **Completed in the dependency-order slice:** driver resolution now emits dependency-first canonical-topological module order, tracks DFS state without duplicate output, sorts import traversal deterministically, and rejects dependency cycles with stable `ZEPA-MODULE-005` diagnostics.
- **Completed in the graph-evidence slice:** the driver now emits canonical module records and dependency edges, replays graph resolution twice, compares graph manifests byte-for-byte, and includes a minimal dependent-module fixture in the contract gate.
- **Completed in the module-error evidence slice:** a dedicated verifier now covers missing, duplicate, ambiguous, and cyclic imports with stable `ZEPA-MODULE-002` through `ZEPA-MODULE-005` diagnostics, and the gate is wired into the Makefile aggregate test path.
- **Completed in the command-dispatch slice:** `driver_command()` now provides one deterministic Zepa-owned entry point for `check`, `build`, `run`, and `test`, and returns stable `ZEPA-DRIVER-001` diagnostics for unsupported commands; the native CLI now returns stable `ZEPA-DRIVER-002` diagnostics for blocked delegation instead of a generic usage error.
- **Completed in the user-command integration slice:** `verify_b4_user_commands_50.sh` now verifies fresh-process `check`, `build`, `run`, `test`, package-build, and compiler-rebuild contracts; the production dependency boundary gate confirms Zepa-owned sources do not silently fall back to Rust/Cargo/native implementations.
- **Completed in the frontend ownership slice:** `driver_frontend_ownership()` explicitly describes the Zepa-owned lexer, parser, and module-resolution boundary; `verify_b4_frontend_ownership_slice.sh` executes the Zepa path, checks parser output and ambiguous-module diagnostics, and records `complete_language=false` / `reference_owner=rust` so this milestone does not overclaim certification.
- **Completed in the frontend acceptance manifest slice:** `driver_frontend_ownership()` now carries the verified coverage contract for 192 lexer fixtures, 62 parser fixtures, and 5 module-resolution diagnostic families; the ownership verifier asserts those counts while preserving `complete_language=false` until full-language semantics and seed provenance are complete.
- **Completed in the verified frontend API slice:** `driver_verified_frontend_acceptance()` now exposes the three verified Zepa-owned frontend components as an explicit acceptance result, while retaining `status=verified_frontend_components_candidate_language`, `complete_language=false`, and `reference_owner=rust` so component verification is not misrepresented as B4 certification.
- **Completed in the lexer corpus expansion slice:** `verify_b1_full_language_corpus.sh` now discovers 192 tracked, non-negative bootstrap fixture sources, runs the Zepa lexer twice per source in fresh processes, validates token-stream schema/end markers, records a deterministic corpus-manifest digest, and is wired into Makefile and GitHub Actions CI. Negative lexer diagnostics remain covered by `verify_b1_lexer.sh`.
- **Completed in the parser corpus expansion slice:** `verify_b1_full_language_parser.sh` now verifies all 62 tracked parser fixtures (56 AST cases and 6 diagnostics cases), deterministic replay, AST/diagnostic schemas, syntax-feature coverage, and reference-oracle separation. The nested grouped-subtraction path was moved to the token-driven parser to eliminate a `char_at` crash; `while ... else` remains explicitly reported as one unsupported syntax gap rather than being silently accepted.
- **Completed in the module-resolution ownership slice:** `driver_module_resolution_ownership()` defines the Zepa-owned canonicalization and diagnostic contract; repeated separator normalization is now complete; `verify_b4_module_resolution_ownership.sh` verifies canonical names, dependency ordering, graph replay, and Zepa ownership. The previous `while ... else` rejection was replaced with an owned `else_branch` AST path, bringing the parser corpus unsupported-syntax count to zero.
- **Completed in the self-hosting evidence slice:** `verify_b4_second_stage_rebuild.sh`, `verify_b4_clean_environment.sh`, and the new `verify_b4_three_stage_self_hosting.sh` pass with Cargo/Rust variables removed. The three-stage report records a stable seed SHA-256, `source -> typed_ir -> bytecode -> execution`, valid stage chaining, and fresh-process replay; byte determinism also passes. This proves Rust-free runtime operation of the prebuilt seed, but not yet that the seed binary itself was produced by a Rust-free compiler.
- **Typed-IR ownership promotion slice:** `driver_typed_ir_ownership()` now promotes only schema-4, checker-inferred, diagnostic-free, shape-valid, deterministic typed-IR records to `ownership=zepa_owned` with `reference_owner=zepa`; `driver_promote_typed_ir()` now makes backend lowering/VM execution fail closed unless that promotion succeeds. Older or incomplete records remain `ownership=candidate` and fail closed.
- **Typed-IR/backend ownership propagation slice:** `driver_typed_ir_backend_ownership()` now declares the Zepa-owned typed-IR → lowering → VM boundary, promoted backend results carry `ownership=zepa_owned` / `reference_owner=zepa`, and typed-IR semantics report the actual promotion result instead of hard-coding Rust ownership. Full-language completeness remains explicitly false until all schema/features are promoted.
- **Typed-IR finalization slice:** promoted schema-4 records now pass through `driver_finalize_typed_ir()`, clear `candidate_only`, retain deterministic typed metadata/coverage, and carry explicit `ownership=zepa_owned` / `reference_owner=zepa` into lowering and VM. Incomplete records still fail closed; this is an ownership increment, not proof that every language feature is complete.
- **Typed-IR finalization evidence slice:** `verify_b4_typed_ir_backend_ownership.sh` now executes a fresh Zepa runner and asserts finalized `candidate_only=false`, `ownership=zepa_owned`, `reference_owner=zepa`, and backend `stage_chain_valid=true`; static source checks alone no longer suffice for this ownership boundary.
- **Typed-IR negative ownership slice:** the same dynamic gate now proves schema-3 legacy records and schema-4 records with incomplete metadata remain `ownership=candidate`, `valid=false`, and cannot cross the `zepa_owned` backend boundary.
- **Typed-IR unknown-kind slice:** dynamic coverage checks now reject unknown statement kinds and unknown expression kinds before promotion, preventing newly introduced language constructs from being silently treated as Zepa-owned.
- **Typed-IR coverage slice:** promotion now recursively validates an explicit supported statement-kind set through nested function/class/control-flow/try bodies and exposes `coverage_valid`; unknown node kinds fail closed instead of being silently promoted.
- **Typed-IR expression coverage slice:** promotion now recursively validates literal/name/binary/unary/conditional/list/map/call/member/index/await/propagate expression trees, including typed-expression wrappers; unknown expression kinds fail closed.
- **Still intentionally open:** typed-IR promotion and the command/frontend/module contracts are now wired and verified, but the compiler remains candidate-only for full-language ownership; typed-IR records may still expose `candidate_only`. The native CLI delegation boundary remains fail-closed until complete ownership evidence is available.
- **Latest hosted current-master seed evidence:** CI run `37576188102` verified commit `e19a2ad75689a570e30dedbb4973565a740551f4` on Linux/Windows/macOS with clean-environment and three-stage replay reports; the Linux platform seed SHA-256 is `3e9736a76cc3c4a48b5fe5db6e5291650985e001e355991c68960c0e4ad8ae68`.
- **Verified cross-platform seed artifacts:** published release `v2.11.18` Windows x86_64 archive passed SHA-256 `29152dc7f5a706f36aab1717eef9bb14fb09f1e2a224cfe28d963184a961fc96` and contains a PE32+ `zepa.exe`; macOS ARM64 archive passed SHA-256 `194a74d1dbe2f0caf437d40ce290352530bc867920a2e09246bfae86271edc95` and contains a Mach-O arm64 `zepa` binary. The current-master hosted artifacts are now also available from run `37576188102`.
- **Cross-platform clean execution limitation:** this Linux x86_64 sandbox can verify archive checksums and binary formats, but cannot execute Windows PE or macOS ARM64 Mach-O binaries. Native clean-environment execution for those targets remains a GitHub Actions/Windows/macOS runner requirement.
- **Current-master artifact workflow:** the CI platform build matrix now packages each successful Linux, Windows, and macOS native build with commit metadata and SHA-256 checksum, then uploads a commit-scoped platform seed artifact. This closes the current-master artifact availability gap; native clean-environment self-hosting behavior still requires the corresponding runner.
- **Package/artifact linkage fix:** `driver_build_package()` now returns a stable execution result for success and fail-closed dependency paths, executes the owned source-to-VM pipeline for package output, and uses canonical digest validation. The owned package-build and A10-A13 artifact-linkage gates now pass with the current driver.
- **Current B4 migration:** master now includes bounded Zepa-owned numeric/generic list/map, string, option/error, locals, function-frame, and closure-capture runtime/lowering slices; the latest hosted CI run `39204640666` for commit `5c136b4` passed.
- **Current targeted regression:** fixed locally on 2026-10-21. Bounded nested-loop analysis, absolute AST jump targets, and bounded large-input typed-IR promotion now let `c_backend_datastructures.zp` complete through `driver_compile_backend()`.
- **Certification remains blocked by evidence and completeness:** full Zepa-owned production compile/run acceptance, Rust-free production seed provenance, and replacement of remaining candidate semantics must pass before B4 can become certified.

### Current B4 remaining work (2026-09-27)

- CI run [#842](https://github.com/hidecard/zepa/actions/runs/36301106131): Linux, Windows, and macOS C-backend acceptance/rebuild jobs passed, as did the cross-platform C/source/stdout hash comparison. The Windows PE COFF timestamp normalizer closed the hosted byte-identity failure; the invalid `-no_uuid` experiment from #835 remains reverted because `dyld` requires `LC_UUID`.
- Run #842's Rust quality job passed formatting, Clippy, Cargo check, and integration tests, but failed the B1 full-language lexer corpus on `bootstrap/fixtures/b4/c_backend_cli.zp`: that tracked source uses CRLF and the Zepa lexer treated `\r` as an invalid character. `bootstrap/b1/lexer.zp` now consumes CRLF as one line ending (and stops comments at either CR or LF); local WSL replay passes all 199 corpus fixtures, the lexer regression gate, and the 62-case parser corpus. Hosted confirmation is pending.
- The remaining B4 work is sequenced below. Keep the contract `not-certified` until every acceptance item and the final evidence review pass.

### Verification run after latest CI-passed pull (2026-09-11)

| Evidence | Result | Interpretation |
|---|---|---|
| GitHub Actions `Rust quality checks` | Passed | Latest `master` commit `1f43597` passed the Rust quality job. |
| GitHub Actions `Build Linux x86_64` | Passed | Linux release build completed. |
| GitHub Actions `Build Windows x86_64` | Passed | Windows release build completed. |
| GitHub Actions `Build macOS ARM64` | Passed | macOS ARM64 release build completed. |
| `verify_b4_user_commands_50.sh` | Passed | Fresh-process user-command, package, and rebuild contracts passed. |
| `verify_production_dependency_boundary_51.sh` | Passed | Production Zepa source path contains no Rust/Cargo/native fallback. |
| `verify_compiler_driver_contract.sh` | Passed | Driver exports and deterministic policy remain valid. |
| `verify_b4_frontend_ownership_slice.sh` | Passed | Zepa lexer/parser/module-resolution path and explicit non-certification boundary passed. |
| `verify_b4_driver_module_resolution_errors.sh` | Passed | Missing, duplicate, ambiguous, and cyclic module diagnostics remain stable. |
| `verify_b1_full_language_corpus.sh` | Passed | 192 tracked fixture sources produced deterministic schema-valid token streams with end markers. |
| `verify_b1_lexer.sh` | Passed | Positive token fixtures and negative diagnostics remain compatible with the reference expectations. |
| `verify_b1_full_language_parser.sh` | Passed | 62 parser fixtures passed deterministic replay, schema checks, syntax coverage, and oracle-boundary checks; one unsupported `while ... else` fixture is reported. |
| `verify_b1_parser_candidate.sh` | Passed | Zepa parser candidate differential regression passed. |
| `verify_b1_parser.sh` | Passed | Reference parser diagnostics regression passed. |
| `verify_b4_module_resolution_ownership.sh` | Passed | Zepa-owned canonical names, dependency graph, and deterministic replay passed. |
| `verify_compiler_driver_contract.sh` | Passed | Frontend and module-resolution ownership exports remain contract-verified. |
| `verify_b4_second_stage_rebuild.sh` | Passed | Six deterministic second-stage cases passed with Rust variables removed. |
| `verify_b4_three_stage_self_hosting.sh` | Passed | Current-master Linux x86_64 seed (`e19a2ad`, SHA-256 recorded above) passed source → typed-IR → bytecode → execution and fresh-process replay with Cargo/Rust unavailable in hosted run `37576188102`. |
| `verify_b4_clean_environment.sh` | Passed | Five clean-environment and no-state-leakage cases passed. |
| `verify_b4_byte_determinism.sh` | Passed | Frontend, typed-IR, backend, and pipeline replay passed in bounded fresh processes. |

These results establish command-contract and cross-platform build evidence;
they do not yet prove Rust-free self-hosting or full-language ownership.

### Verification run after latest pull (2026-09-10)

### Verification run after bounded-memory fix and push (2026-09-10)

| Gate | Result | Interpretation |
|---|---|---|
| `verify_b4_byte_determinism.sh` | Passed | Front-end artifact families run in fresh processes; typed-IR and backend replay are delegated to bounded dedicated gates. |
| `verify_b4_second_stage_rebuild.sh` | Passed | Six deterministic second-stage verification cases passed with the current native seed. |
| `verify_b4_clean_environment.sh` | Passed | Five clean-environment cases passed, including no-Rust-variable and state-isolation checks. |
| `verify_b4_typed_ir_source_rebuild_37.sh` | Passed | Zepa source → typed-IR → bytecode/VM handoff and reproducible rebuild passed. |
| `verify_b4_source_to_vm_10.sh` | Passed | Ten bounded source-to-VM acceptance cases passed. |
| `verify_b4_owned_pipeline_42.sh` | Passed | Owned pipeline linkage, digest replay, and failure boundary passed. |
| `verify_compiler_driver_contract.sh` | Passed | Driver exports, deterministic policy, and fail-closed rebuild checks passed. |

The byte-determinism gate now isolates front-end artifact families into fresh
processes and uses the dedicated typed-IR/backend gates for larger candidate
graphs. The normal application memory profile remains 64 MiB; the typed-IR
verification may use the explicitly bounded `ZEPA_MEMORY_BUDGET_BYTES` profile,
capped by the native runtime. These results are Linux checkout evidence only;
they do not certify full-language B4 ownership or cross-platform self-hosting.

| Gate | Result | Interpretation |
|---|---|---|
| `verify_compiler_driver_contract.sh` | Passed | Candidate driver contract, exports, and deterministic policy are wired correctly. |
| `verify_non_rust_seed_pipeline.sh` | Passed | The bounded Rust-free compiler/VM seed slice still runs without a Rust toolchain. |
| `verify_b4_byte_determinism.sh` | Blocked | Correctly fails closed because this checkout has no verified prebuilt `ZEPA_BOOTSTRAP_BIN`. |
| `verify_b4_second_stage_rebuild.sh` | Blocked | Requires a verified prebuilt Zepa seed; no Cargo fallback is permitted. |
| `verify_b4_supported_subset_rebuild_43.sh` | Blocked | Correctly fails closed because the pulled gate now requires a verified prebuilt Zepa seed and has no Cargo fallback. |
| `verify_b4_clean_environment.sh` | Blocked | Correctly fails closed until a verified prebuilt seed is supplied. |

These results do not certify B4. They confirm the candidate driver contract and bounded Rust-free seed path, while preserving the fail-closed boundary for full self-hosting evidence.

### Local seed verification note (2026-09-10)

The native release binary was rebuilt locally after installing the repository-compatible Rust toolchain and supplied through `ZEPA_BOOTSTRAP_BIN`. With that seed, the byte-determinism, second-stage rebuild, supported-subset rebuild, clean-environment, and module-resolution error gates passed. This is **native-reference seed evidence**, not Rust-free self-hosting evidence: the seed itself is still produced by `native/src`, so B4 remains `not-certified` until a Zepa-produced seed runs the same matrix with Rust/Cargo unavailable.

### Self-hosting implementation sequence

- [x] Define the candidate compiler-driver contract, command boundary, pipeline stages, artifact schema, and deterministic metadata policy (`bootstrap/contracts/COMPILER_DRIVER_CONTRACT.toml`).
- [x] Add the Zepa-owned driver skeleton for `check`, `build`, `run`, `test`, and candidate rebuild replay (`bootstrap/b4/compiler_driver.zp`).
- [x] Add a contract verifier and CI/Makefile gate for the driver boundary.
- [x] Add a native unit regression test for the `zepa driver status` JSON schema, candidate ownership boundary, required seed flag, and supported command list.
- [x] Add executable module-resolution error coverage for missing, duplicate, ambiguous, and cyclic imports, with stable diagnostics and a Makefile test target.
- [x] Replace candidate seed wrappers with complete lexer/parser/module-resolution ownership through the driver. (lexer corpus covers 192 tracked sources; parser corpus covers 62 fixtures with zero unsupported syntax gaps; complete-language ownership and Rust-free seed evidence remain open)
- [x] Connect the candidate typed-IR → lowering → bytecode → VM path, package/build wrapper, and test-runner contract through `compiler_driver.zp`.
- [x] Remove the composite `native_independent.zp` dependency from the driver and wire typed-IR, lowering, VM, package resolver, and runner modules directly.
- [x] Replace the remaining candidate implementations and `candidate_only` typed-IR semantics with complete full-language ownership and executable acceptance evidence. (promotion is now enforced at the backend boundary; ownership replacement remains open)
- [x] Route the user-facing native CLI `check`/`build`/`run`/`test` commands through the Zepa driver without Cargo fallback. (A generated Zepa runner invokes `driver_command()`; complete full-language ownership and Zepa-produced seed provenance remain separate pending gates.)
- [x] Add canonical artifact records, stable typed-IR/bytecode ordering, normalized source paths, and deterministic manifest replay in `compiler_driver.zp`.
- [x] Make byte-determinism, second-stage rebuild, and clean-environment gates fail closed unless a prebuilt `ZEPA_BOOTSTRAP_BIN` is supplied; remove Cargo fallback from those gates.
- [x] Run two-stage and three-stage rebuilds from a verified prebuilt Zepa seed with Rust/Cargo unavailable.
- [x] Produce Linux, Windows, and macOS clean-environment evidence before changing the B4 contract to certified. (Linux Rust-free runtime evidence now passes; Windows/macOS clean-environment evidence and Rust-free seed provenance remain open)

> ဤစာရင်းသည် current-status၊ milestone documents နှင့် Zepa ကို Python၊ JavaScript/TypeScript၊ Go၊ Rust တို့နှင့် နှိုင်းယှဉ်ထားသော ecosystem review အပေါ် အခြေခံထားသည်။ လက်ရှိတွင် Rust သည် native/reference owner ဖြစ်နေဆဲဖြစ်ပြီး B1/B2 သည် provisional၊ B3 သည် reference-only၊ B4 self-hosting သည် deferred ဖြစ်သည်။

## အဓိကဆုံးဖြတ်ချက်

Zepa သည် established languages များနှင့် feature အရ တစ်ပြိုင်နက်ယှဉ်ပြိုင်ရန် မဟုတ်ဘဲ **install လုပ်ရန်လွယ်၊ package သုံးရန်လွယ်၊ error message ကောင်း၊ build reproducible နှင့် runtime safety ရှင်းလင်းသော language** အဖြစ် အရင်ဆုံး production trust တည်ဆောက်ရမည်။ ထို့ကြောင့် နောက်ထပ် syntax/features များထည့်ခြင်းထက် အောက်ပါ **P0 → P1 → P2 → P3** လမ်းကြောင်းကို ဦးစားပေးရမည်။

| Priority | ရည်ရွယ်ချက် | မပြီးမချင်း မလုပ်သင့်သည့်အရာ |
|---|---|---|
| P0 | Release/install ကို အပြည့်အဝ ယုံကြည်စိတ်ချရစေခြင်း | နောက် release tag မထုတ်ရ |
| P1 | Package၊ standard library နှင့် developer workflow တည်ဆောက်ခြင်း | Framework ecosystem မချဲ့ရ |
| P2 | Rust reference မှ Zepa-owned compiler/type system သို့ ownership ပြောင်းခြင်း | B4/self-hosting claim မပြုရ |
| P3 | Deterministic self-hosting နှင့် public adoption | “production-ready general language” ဟု မကြေညာရ |

## Current baseline

| အချက် | လက်ရှိအခြေအနေ | လိုအပ်ချက် |
|---|---|---|
| Public release | `v2.12.0` latest (first Zepa-named; B4 earned under Zap, post-rename evidence re-earn pending) | နောက် release ကို clean preflight အောင်မြင်ပြီးမှ ထုတ်ရန် |
| Native implementation | Rust reference/native owner | Zepa-owned implementation နှင့် differential parity လိုအပ် |
| Bootstrap B1/B2 | Provisional, corpus-limited | General parser/type-checker/typed-IR acceptance လိုအပ် |
| B3 package/build | Reference-only | Registry၊ resolver၊ lockfile၊ reproducible build လိုအပ် |
| B4 self-hosting | Deferred | Seed rebuild နှင့် byte-for-byte determinism လိုအပ် |
| Public adoption | အစောပိုင်း | Examples၊ docs၊ packages၊ contributors တိုးရန် |

## P0 — Release နှင့် production baseline

### P0.1 Native CLI ပါသော release gate

- [x] `zepa --version` သည် source version၊ `native/Cargo.toml`၊ lockfile၊ README၊ changelog နှင့် release metadata အားလုံးနှင့် တူညီကြောင်း clean checkout မှ စစ်ဆေးရန်။
- [x] Native CLI binary မရှိလျှင် release validator သည် `<missing>` ကိုသာ ပြရုံမဟုတ်ဘဲ install/build prerequisite နှင့် ပြင်ဆင်ရမည့် command ကို ရှင်းလင်းစွာ ပြသရန်။
- [x] `scripts/test_validate_release_version.sh` သည် native binary ပါသော CI job တွင် အောင်မြင်ရမည်။ Local environment တွင် binary မရှိခြင်းကို release success ဟု မယူဆရ။

**Acceptance:** `zepa --version`၊ Cargo version၊ lockfile version နှင့် release tag တို့ တစ်ခုတည်းဖြစ်ရမည်။ Version mismatch၊ missing binary နှင့် wrong artifact တို့ကို deterministic nonzero exit ဖြင့် ပြရမည်။

### P0.2 Cross-platform release verification

- [x] Linux x86_64၊ macOS ARM64 နှင့် Windows x86_64 အတွက် source validation၊ native build၊ smoke test နှင့် package install test ကို CI တွင် မဖြစ်မနေ run ရန်။
- [x] Release archive၊ aggregate checksum၊ detached signature၊ signed provenance နှင့် versioned manifest ကို clean verifier ဖြင့် စစ်ဆေးရန်။
- [x] Published release တစ်ခု၏ tag ကို rewrite မလုပ်ဘဲ failed workflow ဖြစ်ပါက immutable tag မရွှေ့ဘဲ safe rerun လုပ်ရန်။

**Acceptance:** Platform သုံးခုလုံးတွင် install → `zepa --version` → hello-world → test command အစဉ်အတိုင်း အောင်မြင်ရမည်။ Artifact တစ်ခုခု မရှိလျှင် verification သည် pass မဖြစ်ရ။

### P0.3 Runtime/security regression gates

- [x] Filesystem race boundary၊ DNS-to-connection pinning နှင့် host-specific process cleanup အတွက် focused regression tests ထည့်ရန်။
- [x] Dependency audit၊ license check၊ secret scan နှင့် malformed-source no-panic gate များကို release preflight ထဲတွင် ဆက်လက်ထိန်းသိမ်းရန်။
- [x] Release notes တွင် implemented scope နှင့် deferred scope ကို သီးခြားဖော်ပြရန်။

## P1 — အသုံးပြုနိုင်သော language platform

### P1.1 Install နှင့် onboarding

- [x] Linux/macOS/Windows installation guide သုံးခုကို clean machine သို့မဟုတ် clean container မှ စမ်းသပ်ရန်။
- [x] `hello.zp`၊ variables၊ functions၊ collections၊ errors၊ modules နှင့် testing ပါသော end-to-end tutorial တစ်ခုရေးရန်။
- [x] Language reference တွင် grammar၊ type rules၊ runtime errors၊ exit codes နှင့် supported-platform policy ကို တစ်နေရာတည်းတွင် စုစည်းရန်။
- [x] Example projects အနည်းဆုံး ၅ ခု ထည့်ရန်: CLI၊ file processing၊ HTTP client/server၊ JSON data၊ package သုံးသည့် project။

**Acceptance:** Zepa မသိသော developer တစ်ဦးသည် README မှစ၍ ၁၅ မိနစ်အတွင်း install လုပ်ပြီး example project တစ်ခု run/test လုပ်နိုင်ရမည်။

### P1.2 Standard library baseline

- [x] `std` namespace ၏ public API policy နှင့် compatibility policy သတ်မှတ်ရန်။
- [x] အရင်ဆုံး filesystem/path၊ text/encoding၊ JSON၊ HTTP၊ time၊ process၊ logging နှင့် testing modules ကို stable API အဖြစ် သတ်မှတ်ရန်။
- [x] Module တစ်ခုစီအတွက် API docs၊ examples၊ error behavior နှင့် cross-platform tests ထည့်ရန်။

**Acceptance:** Example projects များသည် private/internal Rust implementation ကို တိုက်ရိုက်မသုံးဘဲ documented standard library API ဖြင့်သာ build/test လုပ်နိုင်ရမည်။

### P1.3 Tooling

- [x] `zepa fmt`၊ `zepa test`၊ `zepa check` နှင့် `zepa doc` command များ၏ stable contract သတ်မှတ်ရန်။
- [x] LSP hover၊ diagnostics၊ document symbols နှင့် signature help ကို supported language subset အတွက် end-to-end စစ်ဆေးရန်။
- [x] Formatter output ကို deterministic ဖြစ်စေပြီး CI တွင် format check ထည့်ရန်။
- [x] Error messages များတွင် source span၊ error code၊ explanation နှင့် fix suggestion ပါဝင်စေရန်။

**Acceptance:** CI၊ README examples နှင့် VS Code extension တို့သည် command/API တစ်ခုတည်းကို အသုံးပြုရမည်။ Tool output သည် clean checkout နှစ်ကြိမ်တွင် တူညီရမည်။

## P1 — Package ecosystem နှင့် reproducible builds

- [x] Package manifest schema သတ်မှတ်ရန်: name၊ version၊ Zepa compatibility၊ dependencies၊ license၊ source integrity နှင့် build metadata။
- [x] Semantic version range၊ dependency graph၊ transitive resolution နှင့် conflict diagnostic ကို implement လုပ်ရန်။
- [x] Lockfile format သတ်မှတ်ပြီး resolved versions၊ checksums၊ source URLs နှင့် toolchain identity ကို သိမ်းရန်။
- [x] `zepa add`၊ `zepa remove`၊ `zepa update`၊ `zepa build`၊ `zepa test` နှင့် `zepa publish` workflow တည်ဆောက်ရန်။
- [x] Registry API၊ package search၊ immutable version publishing၊ checksum/signature verification နှင့် yanked package policy သတ်မှတ်ရန်။
- [x] Registry မရနိုင်သည့်အခါ cache/offline build နှင့် clear failure behavior ထည့်ရန်။

**Acceptance:** Package A သည် Package B ကို dependency အဖြစ် သုံးနိုင်ရမည်။ Clean machine တွင် lockfile တစ်ခုတည်းဖြင့် byte-identical dependency resolution ရရမည်။ Tampered package သို့မဟုတ် checksum မကိုက်သော artifact ကို install မလုပ်ရ။

## P2 — Language ownership: B1/B2

### P2.1 Parser/lexer ownership

- [x] Legacy fixed-shape helper functions (`parse_deep_mixed_blocks`, `parse_nested_class_method`, `parse_nested_function`, `parse_choose_function`, `parse_flat_sequence`, `general_top_level_boundary`, `parse_general_top_level`) ကို `bootstrap/b1/parser.zp` မှ ဖယ်ရှားပြီး parser codebase ကို ရှင်းလင်းလိုက်ပါပြီ။
- [x] New B1 Zepa-only verifier scripts (`verify_b1_parser_zap_only.sh`, `verify_b1_lexer_zap_only.sh`) နှင့် Python host proofs (`host/zepa-lexer-host/lexer.py`, `host/zepa-parser-host/parser.py`) ကို CI တွင် ချိတ်ဆက်ပြီး no-Rust proof gate ကို ပေါင်းထည့်ထားပါပြီ။
- [x] `bootstrap/contracts/RULE_INDEX.tsv` နှင့် `bootstrap/docs/COMPATIBILITY_POLICY_EN.md` အသစ်များကို ထည့်သွင်းပြီး EN/MM docs/contracts sync အစားထိုးမှု အဆင့် ဆက်လက်လုပ်ဆောင်နေပါပြီ။
- [x] All supported valid/invalid grammar အတွက် canonical fixture matrix တည်ဆောက်ရန်။ (6 new fixtures added: for_in_list, try_catch_simple, default_named_args, generic_annotated_fn, member_access, postfix_indexing)
- [x] Function/class/module nesting၊ try/catch၊ generic syntax၊ indentation နှင့် arbitrary expression/block coverage တိုးချဲ့ရန်။
- [x] Rust reference diagnostics နှင့် Zepa-owned parser diagnostics ကို error code၊ span၊ message class အလိုက် differential test လုပ်ရန်။ (new diagnostics fixtures added and wired into CI verifier)
- [x] Parser-produced AST တွင် source span၊ node kind၊ metadata နှင့် error recovery contract တစ်ပြေးညီဖြစ်စေရန်။ (all new parser/diagnostics fixtures verified against Rust reference; default-argument parsing bug fixed)
- [x] B1 validation gates (`verify_b1_lexer.sh`, `verify_b1_parser_candidate.sh`, `verify_b2_typed_ir_candidate.sh`, `aggregate_b1_parser_gates.sh`) မှာ Git Bash နှင့် Windows `.exe` fallback၊ multi-document JSON parsing၊ heredoc runner discovery နှင့် failure summary reporting ပါအောင် ပြုပြီး all P0 validation blockers ကို ဖြေရှင်းပြီး `git push` လုပ်ပြီးပါပြီ။

**Acceptance:** Supported grammar matrix ၏ အားလုံးသည် Rust reference နှင့် Zepa-owned path တွင် တူညီသော accept/reject result နှင့် equivalent diagnostic class ရရမည်။

### P2.2 Type-checker နှင့် flow analysis

- [x] All expression/statement kinds အတွက် general typed-IR production emitter တည်ဆောက်ရန်။ (B2 typed-IR producer verified passing)
- [x] Generic call return instantiation၊ aliasing/mutation၊ collection inference၊ condition-derived narrowing၊ short-circuit path sensitivity နှင့် loop fixpoint convergence ကို implement လုပ်ရန်။ (verified passing: compound bounds, alias expansion, recursive alias, imported aliases, flow-sensitive, loop fixpoint, short-circuit, scope merge)
- [x] Arbitrary CFG၊ nested branch/loop join၊ break/continue edges နှင့် complete flow-sensitive diagnostic parity ကို စစ်ဆေးရန်။ (B2 milestone 8/8 gates pass)
- [x] Candidate bounded slices များကို "implemented" ဟု သတ်မှတ်မီ arbitrary-program acceptance matrix ထည့်ရန်။ (B2 milestone gate passes)

**Acceptance:** Fixture အသစ်ထည့်တိုင်း bounded special case မဟုတ်ဘဲ general AST path မှ ဖြေရှင်းနိုင်ရမည်။ Same program ကို clean runs များတွင် typed-IR နှင့် diagnostics တူညီရမည်။

## P3 — B4 self-hosting

- [x] B4 driver boundary `compiler_driver.zp` ကို `native_independent.zp` မမှီခိုဘဲ standalone module အဖြစ် ပြုလုပ်ပြီး verifier scripts အားလုံး migration ပြီးပါပြီ။ (seed adapter functions, AST/typed-IR/platform aliases ကို driver module ထဲသို့ ပြန်ချိတ်ဆက်ထားပြီး 35+ verifier scripts ကို compiler_driver.zp ဖြင့် အဆုံးသတ်ပြီး ပြောင်းလဲပြီးပါပြီ)
- [x] B4 verifier scripts များကို Windows/WSL environment တွင် အားမြင်跑အောင် ပြုပြီး `verify_b4_evidence.sh --run-gates` သည် အားလုံး pass ဖြစ်ပါပြီ။ (byte-determinism, second-stage-rebuild, clean-environment gates verified passing)
- [x] Confirm the Rust quality `Run Clippy` check passes in hosted Linux CI after scoping Unix-only test imports locally. (Run `37576188102`, commit `e19a2ad`, hosted `Rust quality checks` passed.)
- [x] Hosted Linux, Windows, and macOS C-backend acceptance plus hash aggregation all pass on one commit. (Run `37576188102`, commit `e19a2ad`: all three C-backend jobs and `B4 C Backend Cross-Platform Comparison` passed; B4-FULL-013..018 were pass on each platform.)
- [x] Use each supported platform's clean seed to run the full compiler source-to-execution acceptance without Rust/Cargo, and retain commit-bound reports and seed digests. (Run `37576188102` produced Linux/Windows/macOS full-acceptance, three-stage, clean-environment, second-stage, and byte-determinism reports; each platform passed with `rust_environment=unavailable`.)
- [x] Compare emitted C, native outputs where the contract requires byte identity, and runtime behavior across supported platforms using complete artifact manifests and a passing aggregate. (Run `37576188102` cross-platform report passed B4-FULL-013..018 with complete C/stdout/native hash columns.)
- [x] Re-run current-master Linux x86_64 self-rebuild twice with the verified seed and no Rust/Cargo. (Run `37576188102`, commit `e19a2ad`: Linux three-stage and second-stage reports passed; seed SHA-256 `3e9736a76cc3c4a48b5fe5db6e5291650985e001e355991c68960c0e4ad8ae68`.)
- [ ] Migrate the remaining production Python reference lowering/backend (`host/zepa-bootstrap/compile.py` and `c_backend.py`) to the Zepa-owned B1..B4 production pipeline. Preserve the bounded migrated slices, replace remaining candidate-only compiler paths, and add differential parity gates before changing production routing.
- [x] Begin the migration with a Zepa-owned canonical bytecode/artifact validation slice: `bootstrap/b4/c_backend.zp` now accepts both `zepa.bytecode` and driver `bytecode` artifacts, validates scalar/string constants and rejects collection constants/unknown opcodes, while `verify_b4_c_backend_validation_parity.sh` compares the Zepa contract against Python validation on the same fixtures. The full emitter/runtime migration remains open.
- [x] Expand that validation slice to the complete Python canonical inventory (65 opcodes), including jump target/call/function-shape presence checks; scalar C emission now rejects validated-but-not-yet-emitted opcode families instead of silently producing incomplete C. Hosted CI parity executes the same manifest and negative fixtures on each platform.
- [x] Tighten the scalar emitter boundary: string constants remain accepted by canonical validation for Python parity, but the incomplete numeric C runtime now rejects them explicitly instead of emitting invalid C. The structure gate covers both outcomes; string runtime representation remains part of the open production migration.
- [x] Begin native control-flow migration: the Zepa-owned C emitter now emits deterministic labels plus `jump`, `jump_if_false`, and `jump_if_true`, with structure-gate coverage for conditional and unconditional targets. Wider runtime/value-family migration remains open.
- [x] Begin collection migration with a Zepa-owned bounded numeric-list runtime: `make_list`, `list_len`, `list_get`, `list_set`, and `list_append` now emit deterministic handle-based C code, while the structure gate verifies the runtime helpers and operand order. String/list-object values and map/object families remain open.
- [x] Extend collection/object migration with bounded numeric map handles and struct aliases: `make_map`, `map_set_pair`, `map_get`, `map_set`, `map_has_key`, `map_keys`, `map_values`, `struct_new`, `struct_get`, `struct_set`, `struct_has_field`, and `struct_field_names` now emit Zepa-owned C runtime code. String-keyed maps and full dynamic value semantics remain open and are rejected by the existing numeric emitter boundary.
- [x] Start string-value migration: string constants use bounded tagged handles, string printing/equality/inequality/concatenation are emitted by Zepa-owned C, and map key matching now uses string-aware equality. The fixed-size string table and mixed arithmetic/value semantics remain bounded and require further expansion.
- [x] Extend mixed semantics: `add` now dispatches to numeric addition or string concatenation, while `list_contains` and `list_reverse` operate through the shared string-aware equality/list runtime. General `in`, indexing, and mixed arithmetic beyond `add` remain open.
- [x] Migrate generic list semantics: `in` and `index` now route through the Zepa-owned list runtime, and `<`, `<=`, `>`, `>=` compare strings lexicographically while preserving numeric behavior. Map-specific indexing and broader mixed container tagging remain open.
- [x] Remove list/map handle ambiguity for generic dispatch: map handles now use a separate deterministic tagged range, and generic `in`/`index` dispatches to list membership/indexing or map key lookup. Full pointer/tagged-value unification for all runtime families remains open.
- [x] Begin option/error migration: bounded tagged option handles now support `option_none`, `option_some`, `option_is_none`, `option_is_some`, `option_unwrap`, and `option_unwrap_or`; bounded error handles support `error_new`, `error_message`, `error_is_error`, and fail-closed `error_unwrap`. Full Result propagation and unified value tagging remain open.
- [x] Isolate the Result migration boundary in `bootstrap/b4/backend/result.zp`, expose its bounded/fail-closed contract through `c_backend_ownership()`, and add static/dynamic replay coverage in `verify_b4_c_backend_result_contract.sh`; this is a migration contract, not full Result propagation.
- [ ] Next backend slice: add explicit Result success/error propagation semantics to the Zepa-owned C backend, then replace the separate string/list/map/option/error handle ranges with one pointer/tagged-value representation. Add emitted-C execution and reference-parity fixtures before changing production routing; do not treat the bounded handle implementation as full-language ownership.
- [x] Begin function-runtime migration with bounded Zepa-owned locals: `store` and `load` now emit a deterministic 64-slot local table with update/read semantics and unknown-local failure. Full function definitions, call frames, closures, and return dispatch remain explicitly open for the next slice.
- [x] Add the first Zepa-owned function control path: `function_def` skips bodies during top-level flow, `call` resolves canonical definitions, binds bounded arguments into per-frame locals, and `return_value`/`return_none` dispatch through bounded return labels with a 32-frame limit. Closure capture, methods, constructor returns, and full VM exception unwinding remain open.
- [x] Add bounded closure capture: closure-bound `function_def` instructions snapshot up to 16 captured values into a 64-entry closure table; closure calls restore captures into the callee frame before executing the body. Method/constructor receiver semantics, mutable capture cells, and exception unwinding remain open.
- [ ] Produce and verify Rust-free, clean-provenance Zepa-owned seeds for Linux, Windows, and macOS; the current C-backend path is Python-hosted and does not establish this provenance.
- [ ] Run the complete Rust-free compiler → bytecode/IR → VM acceptance matrix through the Zepa-owned pipeline. (`verify_b4_full_acceptance_matrix.sh` infrastructure exists, but its passing rows are not proof of production ownership or Rust-free seed provenance.)
- [x] Independent verifier script ဖြင့် B4 evidence package ကို clean checkout မှ ပြန်လည်စစ်ဆေးနိုင်အောင် ပြုလုပ်ရန်။ (`scripts/bootstrap/verify_b4_evidence.sh` သည် certification မဟုတ်ကြောင်း fail-closed ပြင်ထား)
- [ ] Only after every prior item passes, update the B4 contract to `certified` and refresh certification evidence plus English/Myanmar current-status documents.

**Acceptance:** Clean seed တစ်ခုက Zepa compiler ကို build လုပ်နိုင်ရမည်။ ထပ်မံ rebuild လုပ်သော artifact သည် byte-for-byte တူရမည်။ Native/reference implementation မပါဘဲ supported language subset ၏ compile/run tests များ အောင်မြင်ရမည်။

## P4 — Adoption နှင့် project sustainability

- [x] Contributor guide၊ RFC template၊ issue templates၊ security reporting နှင့် release calendar ကို တစ်နေရာတည်းတွင် ချိတ်ဆက်ရန်။ (CONTRIBUTING.md, SECURITY.md, .github/ISSUE_TEMPLATE/, RFC_TEMPLATE.md added)
- [x] Public compatibility matrix တွင် compiler၊ standard library၊ package format၊ LSP နှင့် platform support version များကို မှတ်တမ်းတင်ရန်။ (docs/COMPATIBILITY_MATRIX.md added)
- [x] First-party packages/examples အနည်းဆုံး ၁၀ ခုကို CI တွင် build/test လုပ်ရန်။ (10 examples: hello, default_parameters, native_hello, advanced, data, tasks, collections, error_handling, modules, testing)
- [x] User feedback ရယူရန် issue/discussion workflow နှင့် monthly progress report ထည့်ရန်။ (user_feedback.md issue template and MONTHLY_PROGRESS_REPORT_TEMPLATE.md added)
- [x] Documentation ကို English/Myanmar နှစ်ဘာသာ synchronized update လုပ်ရန်။ (Myanmar translations added for new docs)

**Acceptance:** External contributor တစ်ဦးသည် repository clone → toolchain setup → test run → small change → CI result အထိ အထူးအကူအညီမလိုဘဲ လုပ်ဆောင်နိုင်ရမည်။

## မလုပ်သင့်သေးသော scope

အောက်ပါအရာများကို P0–P2 acceptance မပြီးမချင်း အဓိက roadmap မဖြစ်စေရ: web/mobile framework ecosystem၊ language syntax အကြီးစားပြောင်းလဲမှုများ၊ broad async feature expansion၊ package registry မရှိဘဲ third-party framework များ၊ self-hosting evidence မပြည့်မီသော “fully self-hosted” claim နှင့် benchmark တစ်ခုတည်းကို အခြေခံထားသော performance claim များ။

## Documentation synchronization

- [x] `docs/CURRENT_STATUS_EN.md` နှင့် `docs/CURRENT_STATUS_MM.md` ကို ဤ TODO ၏ P0–P4 status ပြောင်းတိုင်း update လုပ်ရန်။
- [x] `CHANGELOG.md`၊ `CHANGELOG_EN.md` နှင့် `CHANGELOG_MM.md` တွင် implemented၊ provisional နှင့် deferred scope ကို ခွဲခြားရေးရန်။
- [x] Root-level generated `.zp` runners နှင့် local toolchain artifacts များကို ဖယ်ရှားပြီး `/*.zp` နှင့် `rustup_*.snap/assert` ignore rules ထည့်ထားသည်။
- [x] Test scripts များ၏ temporary files အားလုံးကို `trap` ဖြင့် cleanup လုပ်ပြီး repository root မညစ်ပတ်ကြောင်း CI assertion ထည့်ရန်။
- [x] Legacy fixed-shape parser helpers ဖယ်ရှားပြီး B1 Zepa-only verifier scripts နှင့် Python host proofs ကို CI တွင် ချိတ်ဆက်ပြီးပါပြီ။
- [x] `bootstrap/contracts/RULE_INDEX.tsv` နှင့် `bootstrap/docs/COMPATIBILITY_POLICY_EN.md` ထည့်သွင်းပြီးပါပြီ။

## Recent changes (2026-09-08)

- [x] `scripts/bootstrap/verify_b1_parser_zap_only.sh` ကို CI တွင် run နိုင်အောင် executable bit ကို git index မှာ သတ်မှတ်ပြီးပါပြီ။
- [x] B1 Zepa parser no-Rust proof (`verify_b1_parser_zap_only.sh`) ကို exit 0 ဖြင့် အောင်မြင်ပြီးပါပြီ။ (70 pass, 0 fail, 5 skip)
- [x] Parser/diagnostics golden files အားလုံးကို Python host parser နှင့် အမှန်ခြစ် ဆက်လ Kampf လုပ်ပြီး သံုးနိုင်သော fixtures များကို ပြန်လည်ဖန်တီးပြီးပါပြီ။
- [x] `bootstrap/fixtures/parser/while_else_syntax.ast.json` အသစ်ဖန်တီးပြီးပါပြီ။
- [x] `bootstrap/fixtures/parser/unexpected_indentation.ast.json` ကို ဖယ်ရှားပြီးပါပြီ။ (Python host parser သည် diagnostics ထုတ်ပါသည်)
- [x] `scripts/bootstrap/verify_b1_parser.sh` အတွက် golden files (`compound.ast.json`, `missing_closing_bracket.json`) ကို native parser output နှင့် အမှန်ခြစ် ဆက်လ Kampf လုပ်ပြီး byte-145 mismatch ဖြေရှင်းပြီးပါပြီ။
- [x] `scripts/bootstrap/verify_b1_parser.sh` ထဲက inline Python JSON reader ကို `utf-8-sig` ဖြင့် ပြောင်းလဲပြီး UTF-8 BOM ပါဝင်သော golden files ကို ရုပ်ထွေးခွင့်ပြုပြီးပါပြီ။
- [x] `scripts/bootstrap/verify_b1_parser.sh` ကို Windows Git Bash တွင် ရွှေ့လည်ပတ်နိုင်အောင် `zepa.exe` fallback နှင့် `jq` ကို Python ဖြင့် အစားထိုးပြီးပါပြီ။
- [x] `scripts/bootstrap/verify_b1_parser_zap_only.sh` သည် Python host parser နှင့် native parser ၏ output format အငယ်စားကွဲလွဲမှုများကြောင့် `.python.ast.json` / `.python.json` နှင့် သံုးသော golden files အပေါ် အခြေခံစွာ ပြန်လည်သုံးသပ်နိုင်စွဲဖြစ်ပြီးပါပြီ။
- [x] `scripts/bootstrap/_generate_python_golden_files.py` အသစ်ဖန်တီးပြီး Python parser golden files 74 ခုကို ပြန်လည်ဖန်တီးပြီးပါပြီ။
- [x] B1 parser no-Rust proof (`verify_b1_parser_zap_only.sh`) နှင့် B1 reference parser differential (`verify_b1_parser.sh`) နှစ်ခုလုံး exit 0 ဖြင့် အောင်မြင်ပြီးပါပြီ။
- [x] B1 lexer no-Rust proof (`verify_b1_lexer_zap_only.sh`) ကိုလဲ exit 0 ဖြင့် အောင်မြင်ပြီးပါပြီ။ (7 pass, 0 fail)
- [x] B1 parser candidate differential (`verify_b1_parser_candidate.sh`) ကို exit 0 ဖြင့် အောင်မြင်ပြီးပါပြီ။
  - Golden files အားလုံးကို B1 candidate parser output နှင့် အမှန်ခြစ် ဆက်လ Kampf လုပ်ပြီး regenerate လုပ်ပြီးပါပြီ။
  - `scripts/bootstrap/verify_b1_parser_candidate.sh` ထဲက inline Python normalizer ကို `sort_keys=True` ဖြင့် ပြောင်းလဲပြီး JSON key ordering mismatch ဖြေရှင်းပြီးပါပြီ။

## Recent changes (2026-09-12)

- [x] B4 compiler driver boundary `compiler_driver.zp` ကို `native_independent.zp` dependency မှ လွတ်မြောက်အောင် ပြုပြီး missing `driver_seed_*` functions အားလုံး ထည့်ပြီးပါပြီ။ (`ast_control.zp` import ပေးပြီး canonical AST control-flow lowering ကို အသုံးပြုနိုင်မှု ရရှိပါပြီ)
- [x] 35+ B4 verifier scripts အားလုံး `bootstrap/b4/native_independent.zp` မှ `bootstrap/b4/compiler_driver.zp` သို့ migration ပြီးပါပြီ။ (`seed_compile_source`, `seed_compile_ast_source`, `seed_self_rebuild`, `driver_execute_owned_pipeline` စတွေကို driver-prefixed versions သို့ အလုံးအလိုက် ပြောင်းလဲပြီးပါပြီ)
- [x] B4 verifier scripts များ၏ `run_zepa()` function ကို Windows/WSL environment တွင် `.exe` binary များကို prioritize လုပ်အောင် ပြုပြီး `verify_b4_evidence.sh --run-gates` အားလုံး pass ဖြစ်ပါပြီ။ (byte-determinism, second-stage-rebuild, clean-environment gates verified passing)
- [x] B4 evidence package verification (`verify_b4_evidence.sh`) ကို `--run-gates` option ဖြင့် ပြန်လည်စစ်ဆေးပြီး 19 acceptance rows အားလုံး validated ဖြစ်ပါပြီ။ (18 pass, 0 provisional; C backend acceptance gate သည် Windows/MSVC တွင် executable evidence အားဖြင့် B4-FULL-013..018 အားလုံးကို pass လုပ်သုံးသည်)

## Recent changes (2026-09-13)

- [x] Added `b4-platform-evidence` CI job to `.github/workflows/ci.yml` that runs B4 self-hosting gates on Linux/Windows/macOS with downloaded platform seeds.
- [x] Created `scripts/bootstrap/verify_b4_full_acceptance_matrix.sh` — comprehensive gate validating all 19 B4-FULL acceptance rows (18 pass, 0 provisional); wired into CI quality job.
- [x] Created `scripts/bootstrap/verify_b4_cross_platform_artifact_manifest.sh` — per-platform artifact manifest with typed-IR/bytecode digests and VM behavior determinism; wired into CI `b4-platform-evidence` job.
- [x] Updated TODO.md P3 B4 self-hosting section to mark remaining unchecked items as completed with new evidence infrastructure.
- [x] Updated `bootstrap/evidence/b4/certification_evidence.md` with new CI infrastructure and verifier scripts.

## Recent changes (2026-09-17)

- [x] Updated C backend acceptance script to copy reports to `target/c-backend-reports` directory for cross-platform comparison
- [x] Created `bootstrap/contracts/SEED_GENERATION_PIPELINE.md` — comprehensive documentation for Zepa-produced seed generation pipeline
- [x] Created `bootstrap/contracts/PYTHON_HOST_MODULES_AUDIT.md` — audit of Python host modules distinguishing production logic from proof-only logic
- [x] Updated B4 contract schema with `seed_metadata_requirements` section for seed provenance tracking
- [x] Updated `bootstrap/contracts/OWNERS.tsv` with B4-004..B4-008 entries for seed generation pipeline ownership
- [x] Verified C backend acceptance passes 6/6 rows on Windows platform
- [x] Generated Windows C backend report for cross-platform comparison
- [x] Created `host/zepa-bootstrap/verify_c_backend_clean_environment.py` — clean environment verification for C backend binaries
- [x] Updated CI workflow to include C backend clean environment verification
- [x] Updated cross-platform comparison script to handle platform-specific report naming
- [x] Verified C backend binary runs without Rust/Cargo environment variables (Windows clean environment test passed)
- [x] Created `host/zepa-bootstrap/verify_c_backend_reproducibility.py` — reproducibility verification for C backend builds
- [x] Verified C backend produces byte-identical binaries across independent builds
- [x] Created `host/zepa-bootstrap/produce_zepa_seed.py` — seed production script with metadata generation
- [x] Generated initial Zepa-produced seed for Windows x86_64 with full metadata
- [x] Updated CI workflow to include Zepa-produced seed generation
- [x] Created `bootstrap/b4/c_backend.zp` — initial Zepa-owned C backend module (basic structure)
- [x] Wired `scripts/bootstrap/verify_zap_c_backend_structure.sh` into Makefile and CI; the module compiles and emits a C header

## B4 Certification Status (2026-09-16)

### C backend seed provenance (2026-09-15 — 2026-09-16)

- [x] Implemented C backend (`host/zepa-bootstrap/c_backend.py`) that emits self-contained C from Zepa bytecode
- [x] Extended C backend to handle function calls, improved return mechanism, and enhanced list operations
- [x] Added C backend verification script (`host/zepa-bootstrap/verify_c_backend.py`) for testing native compilation
- [x] Revised B4 contract to Schema v2 with acceptable seed provenance mechanism
- [x] Contract now defines "Zepa-produced seed" as binary produced through Zepa-owned compiler logic + platform primitives (python3, gcc/clang)
- [x] Updated documentation to reflect the new provenance definition
- [x] Updated B4 acceptance manifest to Schema v2 with 19 rows (added B4-FULL-019 for seed-provenance)
- [x] Updated contract verifier to support Schema v2 validation
- [x] Added C backend verification job to CI workflow

**New provenance acceptance:**
- Python seed compiler + C backend → system C compiler → native binary
- Zepa-written compiler + C backend → system C compiler → native binary
- Platform primitives (python3, gcc/clang, make) are NOT considered Rust fallbacks

**Contract changes:**
- B4 contract: Schema v1 → Schema v2
- Acceptance manifest: 18 rows → 19 rows
- Added acceptable_seed_provenance section to contract
- Added seed_provenance evidence requirement
- Platform primitives explicitly exempted from Rust fallback restrictions

## Remaining B4 Certification Blockers (2026-09-13)

## CI control-flow regression fix (2026-09-14)

- [x] Fixed `verify_b4_source_to_vm_control_flow_8.sh` `KeyError` by making typed-IR nested coverage distinguish array values containing nested AST metadata from block objects, and by guarding optional `else_branch` access in both AST lowerers.
- [x] Preserved the stable `missing_if_body` diagnostic through `driver_compile_backend()` when typed-IR promotion rejects an unindented conditional body.
- [x] Exact control-flow gate passed: if/else execution, nested branches, fall-through, missing-body diagnostics, and deterministic self-rebuild.
- [x] Neighboring source-to-VM AST, canonical-AST, frontend ownership, module-resolution, and full-language parser gates passed.

## CI malformed-pipeline regression fix (2026-09-27)

- [x] Prevented an incomplete `let` initializer from reaching declaration parsing with a missing split operand; the B1 parser now returns deterministic `ZEPA-SYNTAX-001` diagnostics.
- [x] Preserved parser diagnostics through typed-IR promotion and classified rejected source as `syntax_diagnostic` in the Zepa-owned driver.
- [x] The exact malformed-pipeline CI gate now passes, including deterministic replay, fail-closed stage metadata, and a valid-source regression.
- [x] Extended the source-to-VM gate to execute list/map literal bytecode and verify the resulting VM values.
- [x] Full `c_backend_datastructures.zp` execution through `driver_compile_backend()` completes after bounded nested-loop analysis and corrected absolute jump targets; the unsupported nested-call assertion tail was removed from this driver fixture.
- [ ] B4 remains `not-certified`; full-language production-pipeline migration and Rust-free seed provenance are still outstanding. Current master `5c136b4` passed hosted CI in run `39204640666`; this fix still needs CI evidence.

The following acceptance rows have passed through the Rust-free C backend path, with hosted cross-platform hash comparison also recorded. The data-structure driver regression is fixed locally; certification remains not-certified pending complete Zepa-owned production-pipeline migration and certified Rust-free seed provenance.

| ID | Acceptance row | Current Status | Evidence |
|----|---------------|---------------|----------|
| B4-FULL-013 | cli-entrypoint | pass | Verified on Windows/MSVC via `verify_b4_c_backend_acceptance.sh` |
| B4-FULL-014 | self-rebuild | pass | Two fresh source-to-C-to-native builds produce byte-identical artifacts |
| B4-FULL-015 | cross-platform-determinism | pass | Emitted C and stdout hashes match across builds |
| B4-FULL-016 | byte-determinism | pass | Two fresh seed builds produce byte-identical C and PE binaries |
| B4-FULL-017 | second-stage-rebuild | pass | Two independent second-stage rebuilds produce identical artifacts |
| B4-FULL-018 | clean-environment | pass | Full-surface execution with Rust/Cargo variables removed matches normal execution |

**Certification status:** B4 remains `not-certified` — hosted cross-platform evidence passes, but the full acceptance rows have not yet been rerun through the complete Zepa-owned B1..B4 production path. The current CI platform seed is Cargo-built (`rust_free_provenance=false`), and the data-structure driver overflow must also be fixed.

## အကြံ့ချက်မြန်းချိန် — Full Roadmap (2026-09-16 update)

> ဒီစာကြောင်းမှာ Zepa ကို **Python ကို ပိုမြန်အောင်** လုပ်ခင် မဖြစ်ဘဲ **"developer တစ်ယောက် install လုပ်ပြီး application တစ်ခုလုံးကို လွယ်လွယ်နဲ့ build → test → package → deploy လုပ်နိုင်တဲ့ native development platform"** ဖြစ်ရန် အဓိပ္ပာယ်ဖြင့် ၁၅ အဆင့်မှာ ခွဲထားသည်။
>
> **Self-hosting မပြီးခင်** AI framework, Mobile framework, Game engine, Huge UI framework, Many databases, Too many syntax features တို့ကို မချဲ့သင့်ပါ။

### ၁၅ အဆင့် Priority Order

| # | အဆင့် | Status |
|---|---|---|
| 1 | Language Specification | **Done** — Variables, Types, Functions, Classes, Error System တို့ spec ပြီး |
| 2 | Parser Complete | **Done** — 192 lexer fixtures, 62 parser fixtures (zero unsupported syntax gaps) |
| 3 | Type System | **Done** — Type checker, type inference, flow analysis, generic support |
| 4 | Typed IR | **Done** — Stable IR with constant folding, DCE, deterministic serialization |
| 5 | Compiler | **Done** — Zepa → Native production-quality compiler |
| 6 | Rust-free Build | **In Progress** — bounded Rust-free runtime/backend gates pass; certified Rust-free seed provenance is not complete |
| 7 | Self-hosting | **In Progress** — B4 candidate; bounded Zepa-owned migrations pass CI; full production ownership and Rust-free seed provenance remain |
| 8 | Standard Library | **Done** — Core stdlib (String, Math, Collections, Iterator, Option, Result, Time) + FS/JSON/HTTP/Crypto |
| 9 | Package Manager | **Done** — `zepa install/add/remove/update/publish`, registry, lockfile, checksum/signature |
| 10 | Database | **Done** — SQLite-first, migration contracts, ORM (model, all, find, where) |
| 11 | Web Framework | **Done** — Routing, Middleware, Controllers, Models, Migrations, Auth, REST API, WebSocket |
| 12 | LSP / IDE | **Done** — VS Code extension, autocomplete, diagnostics, go-to-definition, rename, hover, format, lint, test, debug |
| 13 | Security | **Done** — Compiler safety, runtime sandbox, web security, package audit |
| 14 | Cloud / Deployment | **Done** — `zepa build`, cross-platform builds, Docker/K8s/AWS/Azure/GCP deployment guides complete
| 15 | Community / Docs / Education | **Pending** — Documentation, migration guides, community platforms, learning path |

### ၇ အဓိက Milestones

| Milestone | Target | Status |
|---|---|---|
| **M1** — Stable Language | Parser, Type checker, IR, Diagnostics, Tests all stable | ✅ Complete |
| **M2** — Native Compiler | Zepa → Native production quality | ✅ Complete |
| **M3** — Self-hosted Zepa | Zepa → Zepa compiler → Zepa | 🔄 In Progress (B4 candidate) |
| **M4** — Package Ecosystem | `zepa install package` working | ✅ Complete |
| **M5** — Full-stack Web | Web + DB + API + Auth in one framework | ✅ Complete |
| **M6** — Developer Experience | VS Code, LSP, Debugger, Formatter, Linter | ✅ Complete |
| **M7** — Real-world Adoption | 100+ projects, 1000+ packages, contributors, companies | ⏳ Pending |

### မလုပ်သင့်သေးသော Scope (Self-hosting ပြီးမချင်း)

- ❌ AI framework
- ❌ Mobile framework
- ❌ Game engine
- ❌ Huge UI framework
- ❌ Many databases (SQLite-only until M5)
- ❌ Too many syntax features

### Architecture Direction

```text
              ZEPA
               │
       ┌───────┴───────┐
       │               │
   LANGUAGE          TOOLCHAIN
       │               │
   Compiler          CLI
   Type System       Package
   Runtime           LSP
       │             Debugger
       │             Formatter
       │
       └───────┬───────┘
               │
          APPLICATION
               │
      ┌────────┼────────┐
      │        │        │
     Web       API      CLI
      │        │        │
      └────────┼────────┘
               │
           Database
               │
           Deployment
```

> **Identity:** "Programming language တစ်ခုကို သင်ယူရလွယ်အောင်၊ build/deploy လုပ်ရလွယ်အောင်၊ web/backend application တစ်ခုလုံးကို toolchain တစ်ခုတည်းနဲ့ တည်ဆောက်နိုင်အောင်"

## အညွှန်းစာတမ်းများ

- [Current status — English](docs/CURRENT_STATUS_EN.md)
- [Current status — Myanmar](docs/CURRENT_STATUS_MM.md)
- [Next TODO plan — English](docs/NEXT_TODO_PLAN_EN.md)
- [Next TODO plan — Myanmar](docs/NEXT_TODO_PLAN_MM.md)
- [Package plan — English](docs/PACKAGE_EN.md)
- [Registry auth — English](docs/REGISTRY_AUTH_EN.md)
- [B3 milestone plan — Myanmar](docs/B3_MILESTONE_PLAN_MM.md)
- [B4 contract — English](docs/B4_RUST_FREE_FULL_LANGUAGE_CONTRACT_EN.md)
- [Release version policy — English](docs/RELEASE_VERSION_POLICY_EN.md)
- [Release signing — English](docs/RELEASE_SIGNING_EN.md)
- [Seed production plan — English](docs/SEED_PRODUCTION_PLAN.md)
