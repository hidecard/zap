# Zepa — AI-Native Programming Language

![Zepa AI-Native Programming Language banner](assets/branding/zap-banner.png)

[![CI](https://github.com/hidecard/zepa/actions/workflows/ci.yml/badge.svg)](https://github.com/hidecard/zepa/actions/workflows/ci.yml) [![Release](https://img.shields.io/github/v/release/hidecard/zepa)](https://github.com/hidecard/zepa/releases/latest) [![License](https://img.shields.io/github/license/hidecard/zepa)](LICENSE) [![Docs](https://img.shields.io/badge/docs-EN%20%2F%20MM-blue)](https://zepalang-dev.github.io/Zepa-Docs/) [![Studio](https://img.shields.io/badge/try-Zepa%20Studio-purple)](https://zepalang-dev.github.io/zepa-studio/) [![npm](https://img.shields.io/npm/v/%40zepalang%2Fsdk?label=%40zepalang%2Fsdk)](https://www.npmjs.com/package/@zepalang/sdk) [![PyPI](https://img.shields.io/pypi/v/zepa-sdk)](https://pypi.org/project/zepa-sdk/) [![crates.io](https://img.shields.io/crates/v/zepa-sdk)](https://crates.io/crates/zepa-sdk) [![VS Code](https://img.shields.io/visual-studio-marketplace/v/ArkarYan.zaplang-support)](https://marketplace.visualstudio.com/items?itemName=ArkarYan.zaplang-support)  **Community:** [Contributors](docs/CONTRIBUTORS.md) · [Roadmap](docs/ROADMAP.md)





**Documentation:** [English](README.md) · [မြန်မာ](README_MM.md) · [Documentation hub](docs/DOCUMENTATION_NAVIGATION_EN.md) · [Language Guide](docs/LEARN_ZEPA_EN.md)

**VS Code:** [ZepaLang for VS Code](https://marketplace.visualstudio.com/items?itemName=ArkarYan.zaplang-support) — syntax highlighting, LSP diagnostics, run/check/format commands.

> **Zepa** is an AI-native, readable general-purpose programming language with `.zp` source files, indentation-based blocks, optional type checking, explicit modules, structured errors, and a standalone native runtime. Its tools and project contracts are designed so both people and AI agents can inspect, build, test, debug, and maintain Zepa projects reliably.

Zepa is distributed as a native executable. After Zepa is installed, a project can be created, checked, built, tested, and served without installing Python, Node.js, Java, or Rust as application runtime dependencies. HTML, CSS, plain JavaScript, or the built output of React, Vue, Svelte, and other frontend tools can be placed under the project’s `public/` directory and served by Zepa.

> **Renamed:** Zepa was formerly called Zap. The `.zp` extension is unchanged; legacy `zap.toml`/`zap.lock`, `ZAP_*` environment variables, and other pre-rename names are still read as fallbacks. See the changelog for details.

## AI-Native Programming Language — Current Release

| Item | Status |
|---|---|
| Current release line | `v2.12.0` |
| Source files | `.zp`, commonly `main.zp` |
| Project manifest | `zepa.toml` |
| Lockfile | `zepa.lock` |
| Runtime | Standalone native executable |
| Platforms | Linux x86_64, Windows x86_64, macOS ARM64 |
| Bootstrap stage | **B4 certified (acceptance-contract scope)** — first earned under the former Zap name (CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324)), re-earned under the Zepa name 2026-12-25: full-evidence CI #1231 on master `32e80f9` passed 20/20 jobs (0 failed / 0 cancelled / 0 skipped), including B4 Platform Evidence on Linux, Windows, and macOS plus the cross-platform comparison; Rust remains reference owner of complete semantics (`self_hosted=false`, see boundary below) |
| Reference implementation | Rust native CLI/runtime remains the owner of complete semantics |
| License | MIT |
| Repository | [github.com/hidecard/zepa](https://github.com/hidecard/zepa) |
| Releases | [GitHub Releases](https://github.com/hidecard/zepa/releases) |
| Current status | [Canonical current-status page](docs/CURRENT_STATUS_EN.md) |

## Install the AI-Native Programming Language

> **v2.12.0 naming note:** v2.12.0 is the first **Zepa**-named release (`zepa-2.12.0-…` archives, `zepa` executable). The previous release, v2.11.19, was published under the former **Zap** name (`zap-2.11.19-…` / `zap`). Legacy `zap.toml`/`ZAP_*` remain readable as fallbacks. The VS Code extension is **ZepaLang for VS Code 0.1.1** on the Marketplace (extension ID unchanged).

Download the archive matching your operating system and CPU architecture from the [v2.12.0 release page](https://github.com/hidecard/zepa/releases/tag/v2.12.0), verify its checksum and signature, extract it, and place the `zepa` executable on `PATH`. Native archives are published for Linux x86_64, macOS ARM64 and Windows x86_64 with SHA-256 checksums, detached signatures, a manifest and signed provenance. There is no macOS x64 archive in v2.12.0; Intel Mac users build from source (Development below).

### Linux

```bash
tar -xzf zepa-2.12.0-linux-x86_64.tar.gz
cd zepa
bash install.sh
zepa --version
```

### macOS ARM64

```bash
tar -xzf zepa-2.12.0-macos-arm64.tar.gz
cd zepa
chmod +x install.sh
./install.sh
zepa --version
```

### Windows

The expected archive is `zepa-2.12.0-windows-x86_64.zip`.

```bat
cd C:\Zepa
install_windows.bat
zepa.exe --version
```

If you do not have administrator access, keep the executable in a user-owned directory and add that directory to `PATH`. The [complete Language Guide](docs/LEARN_ZEPA_EN.md) contains platform-specific installation and verification details.

## Create an AI-Native Zepa Project

Zepa intentionally uses a simple, user-managed project workflow. There is no Django-style `startapp` command and no hidden app registry.

```bash
zepa new my_app
cd my_app
zepa check
zepa build --locked
zepa test tests
zepa dev
```

The single generator creates the following structure:

```text
my_app/
├── zepa.toml
├── zepa.lock
├── main.zp
├── web.zp
├── server.zp
├── models/
├── functions/
├── ui/
├── routes/
├── middleware/
├── migrations/
├── admin/
├── public/
└── tests/
```

These are ordinary user-owned directories. Add, remove, rename, and organize modules directly inside the project as it grows. Use `models/` for data shape and validation, `functions/` for business logic, `ui/` for browser UI metadata, `routes/` for HTTP routes, `middleware/` for request/response policy, `migrations/` for schema changes, `admin/` for optional administration registrations, `public/` for browser assets, and `tests/` for executable checks.

## First Zepa Program

Create `hello.zp`:

```zepa
fn greet(name: text) -> text:
    return "Hello, " + name

say greet("Zepa")
```

Run it with:

```bash
zepa hello.zp
# or
zepa run hello.zp
```

## Language at a Glance

```zepa
let scores: list<number> = [80, 45, 90]

fn passed(score: number) -> bool:
    return score >= 50

for score in scores:
    if passed(score):
        say "passed: " + str(score)
```

The language includes text, numbers, booleans, lists, maps, objects, functions, classes, inheritance, optional annotations, closures, explicit modules, JSON, `Result`/`Option`, default and named arguments, bounded asynchronous tasks, and deterministic diagnostics.

## AI-Native Developer Documentation

Zepa follows an AI-native development roadmap: first complete compiler correctness and B4 self-hosting, then strengthen language/runtime reliability, developer tooling, machine-readable project interfaces, permission-aware agent tools, real-world application workflows, provider-neutral AI contracts, and community adoption. The roadmap does not treat scaffolding as production readiness. See the [AI-native roadmap](docs/ROADMAP_EN.md) and [current status](docs/CURRENT_STATUS_EN.md).

| Need | Start here |
|---|---|
| Install and learn Zepa from beginner to advanced | [English Language Guide](docs/LEARN_ZEPA_EN.md) · [မြန်မာ Language Guide](docs/LEARN_ZEPA_MM.md) |
| Searchable syntax reference | [English syntax](docs/SYNTAX_GUIDE_EN.md) · [မြန်မာ syntax](docs/SYNTAX_GUIDE.md) |
| Normative language behavior | [English specification](docs/LANGUAGE_SPEC_EN.md) · [မြန်မာ specification](docs/LANGUAGE_SPEC_MM.md) |
| Standard library | [English index](docs/STDLIB_INDEX_EN.md) · [မြန်မာ index](docs/STDLIB_INDEX_MM.md) |
| Package and lockfile workflow | [English package guide](docs/PACKAGE_EN.md) · [မြန်မာ package guide](docs/PACKAGE.md) |
| Web framework and frontend integration | [Zepa Web guide](docs/ZEPA_WEB_NATIVE_EN.md) · [Frontend integration](docs/FRONTEND_INTEGRATION_EN.md) |
| Runtime, memory, and async boundaries | [Runtime state](docs/RUNTIME_STATE_EN.md) · [Memory contract](docs/MEMORY_BUDGET_OBJECT_STORE_EN.md) · [Async boundaries](docs/ASYNC_BOUNDARIES_EN.md) |
| Host adapter and deployment | [Host guide](docs/ZEPA_HOST_EN.md) · [Deployment guide](docs/DEPLOYMENT_EN.md) · [Cloud deployment guide](docs/DEPLOYMENT_CLOUD_EN.md) |
| Roadmap and planning | [Roadmap](docs/ROADMAP_EN.md) · [Repository structure](docs/REPO_STRUCTURE.md) · [B4 certification plan](docs/B4_CERTIFICATION_ACTION_PLAN.md) · [Database strategy](docs/DATABASE_PROVIDER_STRATEGY_EN.md) · [Adoption tracker](docs/M7_ADOPTION_TRACKER.md) |
| Frequently asked questions (`.zp`, `self_hosted=false`, B4) | [English FAQ](docs/FAQ_EN.md) · [မြန်မာ FAQ](docs/FAQ_MM.md) |
| Burmese documentation navigation | [မြန်မာ documentation hub](docs/DOCUMENTATION_NAVIGATION_MM.md) |

## SDKs (v0.2.0, live)

Official SDKs wrap the `zepa` CLI (install Zepa v2.12.0 first; SDKs do not bundle the binary):

| Language | Install | Registry |
| --- | --- | --- |
| JavaScript / TypeScript | `npm install @zepalang/sdk` | [npm](https://www.npmjs.com/package/@zepalang/sdk) |
| Python | `pip install zepa-sdk` | [PyPI](https://pypi.org/project/zepa-sdk/) |
| Rust | `cargo add zepa-sdk` | [crates.io](https://crates.io/crates/zepa-sdk) |
| Go | `go get github.com/ZepaLang-Dev/zepa-sdk-go@v0.2.0` | [GitHub](https://github.com/ZepaLang-Dev/zepa-sdk-go/releases/tag/v0.2.0) |

Announcements: [Zepa v2.12.0 released](https://github.com/hidecard/zepa/discussions/36) · [B4 full green under the Zepa name](https://github.com/hidecard/zepa/discussions/47). Honest status: shipped CLI is still the Rust reference (`self_hosted=false`); B4 acceptance-contract certification, first earned under the former Zap name, was re-earned under the Zepa name in full-evidence CI #1231 (20/20, master `32e80f9`, 2026-12-25).

## Package registry (live, 2026-12-26)

The static package registry is live: [index](https://zepalang-dev.github.io/zepa-packages/index.json) ·
[repo](https://github.com/ZepaLang-Dev/zepa-packages) ·
[templates index](https://zepalang-dev.github.io/zepa-packages/templates/index.json)
(the four bundled `zepa new` templates: `hello`, `cli`, `api`, `library`).

First official packages, all **0.1.0**, zero permissions, zero dependencies,
SHA-256-checksummed `.pkg` artifacts (validate workflow green):

| Package | What it does |
|---|---|
| `test` | Assertion helpers and a small case runner for Zepa tests |
| `json` | JSON helpers: safe decode, dotted path lookup, merge, pretty print |
| `log` | Leveled structured logging in text and JSON lines, no permissions |

Honest status: the index is checksum-verified; maintainer signing
(`index.json.asc`) is still pending, so signature verification is not claimed
yet. CLI package commands (`zepa search` / `info` / `add` with resolve + lock +
install and a permission prompt / `remove` / `clean` / `publish --dry-run`,
plus `.pkg` extraction and import resolution) are on master (locally verified: cargo test 402 passed, clippy clean,
`zepa add json` + import end-to-end) but are **not in the released
v2.12.0 binary yet** — they ship in the next release; from v2.12.0 the
registry is browsable only.
Good-first issues [#37–#46](https://github.com/hidecard/zepa/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)
and the new batch [#49–#58](https://github.com/hidecard/zepa/issues/49) are open
for contributors; roadmap updates are in
[Discussion #28](https://github.com/hidecard/zepa/discussions/28).

Mega-batch 2 (on master after landing): type-inference fixes (parameter scope, map inference, sound `or` narrowing), diagnostics parity (real `at L:C` spans in CLI JSON/LSP), and guest crypto (`sha256`, `hmac_sha256`, `base64url_*`, `constant_time_equals`) + SQLite (`db_open`/`db_exec`/`db_query`/`db_close`, capability-gated and workspace-confined) builtins. Locally verified: cargo test 402 passed, clippy clean. Not in released v2.12.0.

## AI-Native CLI Essentials

```bash
zepa file.zp                 # run a source file
zepa new my_app               # create a complete user-managed Web project
zepa check .                  # validate a Zepa project directory
zepa check --json .           # emit structured diagnostics
zepa build --locked .         # validate reproducible build inputs
zepa test tests               # run Zepa tests
zepa fmt main.zp              # format source
zepa lint main.zp             # report style issues
zepa lock                    # generate canonical lock data
zepa install                 # validate locked dependencies
zepa update                  # regenerate lock data after manifest changes
zepa web check               # validate Web configuration
zepa dev                     # start the bounded development server
zepa --help                  # show all commands
```

## Application and Frontend Integration

Plain HTML, CSS, and JavaScript work without a JavaScript runtime in production:

```html
<script type="module" src="/assets/app.js"></script>
```

A React, Vue, Svelte, or other frontend project may be built separately and its output copied into `public/`. Zepa serves the resulting files; it does not require npm or Node.js at deployment time. Keep API route declarations in `routes/` and browser assets in `public/` as described in the [frontend integration guide](docs/FRONTEND_INTEGRATION_EN.md).

## What Is Implemented and What Is Deferred

The current stable direction covers the `.zp` language core, native CLI, project manifests and lockfiles, typed checks, modules, classes, Result/Option, JSON, tests, formatter/linter, structured diagnostics, LSP foundations, a user-managed Web scaffold, bounded native Web serving, and SQLite-first migration contracts.

### Bootstrap and self-hosting status

The B4 acceptance contract was **certified under the former Zap name** (see "B4 status" below): genuine seed evidence passed on all three platforms in CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324) (head `687b11e3`), covering validation parity, the Rust-free contract, artifact manifest, full acceptance matrix, three-stage self-hosting, second-stage rebuild, clean environment, and byte determinism. The Rust native implementation remains the reference owner for complete semantics; certification covers the B4 acceptance contract, not a claim that the shipped Rust CLI is Zepa-owned or production Zepa-only. Current focus is the language itself; the Web framework is set aside until the language/bootstrap work is further along.

**Proven state (2026-12-19, master `687b11e3`):**

- Zepa-owned VM coverage is **66/66 opcodes + 31/31 builtins, CI-proven**, and the seed lowering gate runs **1,263 fixtures in CI**.
- Runner slices r1–r3 are in: single-file running, import inlining, and guest `argv`.
- General-purpose seed slices s1–s3 are in: `seed_main` entry and its exit surface.
- Seed frontend slices: f1 `try`/`except`, f2 `break`/`continue`, and f3 field/method access are landed; the f3 guard fix (`306ad5c3`) passed CI run [49934258199](https://github.com/hidecard/zepa/actions/runs/49934258199) (all jobs success except Sonar, which was cancelled). f4 (class definitions) is landed with CI green after the stale-host-while-condition guard fix (`fd6e6e20`), and f5 (import/export statement lowering and nested-fn closures) is landed with CI green after the parse-shape fix (`22c0729a`, CI run [50053465353](https://github.com/hidecard/zepa/actions/runs/50053465353); Rust quality checks success including seed lowering 1,263 fixtures and VM opcode coverage).
- **B4 certified:** the genuine Zepa-produced seed (not the cargo Rust seed) passed the full evidence chain on Linux x86_64, Windows x86_64, and macOS ARM64; `certification_ready=true` and `rust_free_provenance=true` now apply to Zepa-produced seeds only (cargo-built seeds remain `false`). The `stdlib_catalog` update remains held pending its own go-ahead.

B4 certification is scoped to the acceptance contract and its evidence chain; it does not mean the shipped Rust CLI is Zepa-owned or that Zepa is production Zepa-only.

Zepa is now in a **compiler maturity phase**: P0 parser completeness, complete type inference, general typed-IR production, and diagnostic parity; then P1 runtime/package reliability and reproducible builds; P2 machine-readable AI interfaces and stdlib; P3 real-world validation and community. Complete type inference, arbitrary-program parser and diagnostic parity, general typed-IR production, and package/build ownership remain future roadmap work beyond the certified B4 acceptance scope. Do not interpret certification as fully Zepa-only production ownership. The detailed boundary is maintained in the [Bootstrap Contract](docs/BOOTSTRAP_CONTRACT_EN.md), and broader product scope is tracked in the [language specification](docs/LANGUAGE_SPEC_EN.md), contracts, tests, and release notes.

A complete ORM, provider-neutral production migration platform, user-defined trait syntax, production asynchronous I/O reactor, cross-file semantic rename, template compiler, and hidden app registry are not claimed as complete. Their status is tracked in the same specification and release documentation.

### B4 status (single canonical statement)

- **Certified (Zap era):** the B4 acceptance contract was certified under the former **Zap** name on 2026-12-19 (master `687b11e3`, CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324)) — genuine seed evidence passed on Linux, Windows, and macOS within that contract scope.
- **Re-earned (Zepa):** after the 2026-12-22 rename to Zepa, full-evidence CI #1231 on master `32e80f9` (2026-12-25) passed **20/20 jobs — 0 failed / 0 cancelled / 0 skipped** — including B4 Platform Evidence on Linux (2h59m), Windows (4h14m), and macOS (3h37m) and the B4 cross-platform comparison, so B4 is claimed certified under the Zepa name within the same acceptance-contract scope. Fast-tier CI passes alone (B4 jobs skipped) are still not B4 proof.
- **Boundary:** certification covers the B4 acceptance contract, not production Zepa-only ownership. The shipped CLI is still the Rust reference (`self_hosted=false`); v2.12.0 is tagged at `b7cca68`.

## Development and AI-Agent Contribution Workflow

Zepa itself is implemented in Rust. To build the runtime from source, install the pinned toolchain described by `rust-toolchain.toml`, then run:

```bash
cargo test --manifest-path native/Cargo.toml --all-targets
cargo build --release --manifest-path native/Cargo.toml
```

To run just the smoke tests for the checked-in hello examples and their expected output:

```bash
cargo test --locked --manifest-path native/Cargo.toml --test examples
```

Before contributing, run `make doctor` to distinguish missing environment prerequisites from test failures, then run the documentation, Web scaffold, release-version, VS Code asset, and LSP parity validators described in the [documentation hub](docs/DOCUMENTATION_NAVIGATION_EN.md). The repository uses `master` as the integrated baseline; stale merged branches are pruned only after their changes are present in `master`, while active review branches remain subject to their pull requests. See the [branch hygiene and merge record](docs/BRANCH_HYGIENE_EN.md) before merging or deleting a branch.

## Contributing

Contributions are welcome — start with [CONTRIBUTING.md](CONTRIBUTING.md), the [Code of Conduct](CODE_OF_CONDUCT.md), and [SUPPORT.md](SUPPORT.md). Questions and ideas go to [Discussions](https://github.com/hidecard/zepa/discussions); starter tasks are labelled [`good first issue`](https://github.com/hidecard/zepa/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22). Security reports follow [SECURITY.md](SECURITY.md) — never a public issue.

## Release provenance

The current source baseline is v2.12.0. The [canonical current-status page](docs/CURRENT_STATUS_EN.md) records the active B0 boundary and the signed provenance fields for the latest published release. The preceding v2.3.0, v2.2.7, and earlier release records remain available in [GitHub Releases](https://github.com/hidecard/zepa/releases) and the bilingual `CHANGELOG` files. Release artifacts are published only after version consistency, native tests, cross-platform builds, security checks, documentation checks, and installer verification pass.

## License

Zepa is released under the [MIT License](LICENSE).
