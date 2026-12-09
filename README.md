# Zap — AI-Native Programming Language

![Zap AI-Native Programming Language banner](assets/branding/zap-banner.png)

[![Zap CI](https://github.com/hidecard/zap/actions/workflows/ci.yml/badge.svg)](https://github.com/hidecard/zap/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/hidecard/zap?display_name=tag&sort=semver&color=2ea44f)](https://github.com/hidecard/zap/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20Windows%20%7C%20macOS-lightgrey.svg)](https://github.com/hidecard/zap/actions)
[![Source: .zp](https://img.shields.io/badge/source-.zp-8A2BE2.svg)](README.md)

**Documentation:** [English](README.md) · [မြန်မာ](README_MM.md) · [Documentation hub](docs/DOCUMENTATION_NAVIGATION_EN.md) · [Language Guide](docs/LEARN_ZAP_EN.md)

> **Zap** is an AI-native, readable general-purpose programming language with `.zp` source files, indentation-based blocks, optional type checking, explicit modules, structured errors, and a standalone native runtime. Its tools and project contracts are designed so both people and AI agents can inspect, build, test, debug, and maintain Zap projects reliably.

Zap is distributed as a native executable. After Zap is installed, a project can be created, checked, built, tested, and served without installing Python, Node.js, Java, or Rust as application runtime dependencies. HTML, CSS, plain JavaScript, or the built output of React, Vue, Svelte, and other frontend tools can be placed under the project’s `public/` directory and served by Zap.

## AI-Native Programming Language — Current Release

| Item | Status |
|---|---|
| Current release line | `v2.11.18` |
| Source files | `.zp`, commonly `main.zp` |
| Project manifest | `zap.toml` |
| Lockfile | `zap.lock` |
| Runtime | Standalone native executable |
| Platforms | Linux x86_64, Windows x86_64, macOS ARM64 |
| Bootstrap stage | **B4 candidate / not certified** — bounded Zap-owned C backend slices and three-platform C-backend evidence exist; full-language production ownership and certified Rust-free seed provenance remain pending |
| Reference implementation | Rust native CLI/runtime remains the owner of complete semantics |
| License | MIT |
| Repository | [github.com/hidecard/zap](https://github.com/hidecard/zap) |
| Releases | [GitHub Releases](https://github.com/hidecard/zap/releases) |
| Current status | [Canonical current-status page](docs/CURRENT_STATUS_EN.md) |

## Install the AI-Native Programming Language

Download the archive matching your operating system and CPU architecture from the [v2.11.18 release page](https://github.com/hidecard/zap/releases/tag/v2.11.18), verify its checksum and signature, extract it, and place the `zap` executable on `PATH`.

### Linux

```bash
tar -xzf zap-2.11.18-linux-x86_64.tar.gz
cd zap
bash install.sh
zap --version
```

### macOS ARM64

```bash
tar -xzf zap-2.11.18-macos-arm64.tar.gz
cd zap
chmod +x install.sh
./install.sh
zap --version
```

### Windows

The expected archive is `zap-2.11.18-windows-x86_64.zip`.

```bat
cd C:\Zap
install_windows.bat
zap.exe --version
```

If you do not have administrator access, keep the executable in a user-owned directory and add that directory to `PATH`. The [complete Language Guide](docs/LEARN_ZAP_EN.md) contains platform-specific installation and verification details.

## Create an AI-Native Zap Project

Zap intentionally uses a simple, user-managed project workflow. There is no Django-style `startapp` command and no hidden app registry.

```bash
zap new my_app
cd my_app
zap check
zap build --locked
zap test tests
zap dev
```

The single generator creates the following structure:

```text
my_app/
├── zap.toml
├── zap.lock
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

## First Zap Program

Create `hello.zp`:

```zap
fn greet(name: text) -> text:
    return "Hello, " + name

say greet("Zap")
```

Run it with:

```bash
zap hello.zp
# or
zap run hello.zp
```

## Language at a Glance

```zap
let scores: list<number> = [80, 45, 90]

fn passed(score: number) -> bool:
    return score >= 50

for score in scores:
    if passed(score):
        say "passed: " + str(score)
```

The language includes text, numbers, booleans, lists, maps, objects, functions, classes, inheritance, optional annotations, closures, explicit modules, JSON, `Result`/`Option`, default and named arguments, bounded asynchronous tasks, and deterministic diagnostics.

## AI-Native Developer Documentation

Zap follows an AI-native development roadmap: first complete compiler correctness and B4 self-hosting, then strengthen language/runtime reliability, developer tooling, machine-readable project interfaces, permission-aware agent tools, real-world application workflows, provider-neutral AI contracts, and community adoption. The roadmap does not treat scaffolding as production readiness. See the [AI-native roadmap](docs/ROADMAP_EN.md), [remaining implementation plan](TODO_REMAINING_PLAN.md), and [current status](docs/CURRENT_STATUS_EN.md).

| Need | Start here |
|---|---|
| Install and learn Zap from beginner to advanced | [English Language Guide](docs/LEARN_ZAP_EN.md) · [မြန်မာ Language Guide](docs/LEARN_ZAP_MM.md) |
| Searchable syntax reference | [English syntax](docs/SYNTAX_GUIDE_EN.md) · [မြန်မာ syntax](docs/SYNTAX_GUIDE.md) |
| Normative language behavior | [English specification](docs/LANGUAGE_SPEC_EN.md) · [မြန်မာ specification](docs/LANGUAGE_SPEC_MM.md) |
| Standard library | [English index](docs/STDLIB_INDEX_EN.md) · [မြန်မာ index](docs/STDLIB_INDEX_MM.md) |
| Package and lockfile workflow | [English package guide](docs/PACKAGE_EN.md) · [မြန်မာ package guide](docs/PACKAGE.md) |
| Web framework and frontend integration | [Zap Web guide](docs/ZAP_WEB_NATIVE_EN.md) · [Frontend integration](docs/FRONTEND_INTEGRATION_EN.md) |
| Runtime, memory, and async boundaries | [Runtime state](docs/RUNTIME_STATE_EN.md) · [Memory contract](docs/MEMORY_BUDGET_OBJECT_STORE_EN.md) · [Async boundaries](docs/ASYNC_BOUNDARIES_EN.md) |
| Host adapter and deployment | [Host guide](docs/ZAP_HOST_EN.md) · [Deployment guide](docs/DEPLOYMENT_EN.md) · [Cloud deployment guide](docs/DEPLOYMENT_CLOUD_EN.md) |
| Roadmap and planning | [Roadmap](docs/ROADMAP_EN.md) · [Repository structure](docs/REPO_STRUCTURE.md) · [B4 certification plan](docs/B4_CERTIFICATION_ACTION_PLAN.md) · [Database strategy](docs/DATABASE_PROVIDER_STRATEGY_EN.md) · [Adoption tracker](docs/M7_ADOPTION_TRACKER.md) |
| Burmese documentation navigation | [မြန်မာ documentation hub](docs/DOCUMENTATION_NAVIGATION_MM.md) |

## AI-Native CLI Essentials

```bash
zap file.zp                 # run a source file
zap new my_app               # create a complete user-managed Web project
zap check .                  # validate a Zap project directory
zap check --json .           # emit structured diagnostics
zap build --locked .         # validate reproducible build inputs
zap test tests               # run Zap tests
zap fmt main.zp              # format source
zap lint main.zp             # report style issues
zap lock                    # generate canonical lock data
zap install                 # validate locked dependencies
zap update                  # regenerate lock data after manifest changes
zap web check               # validate Web configuration
zap dev                     # start the bounded development server
zap --help                  # show all commands
```

## Application and Frontend Integration

Plain HTML, CSS, and JavaScript work without a JavaScript runtime in production:

```html
<script type="module" src="/assets/app.js"></script>
```

A React, Vue, Svelte, or other frontend project may be built separately and its output copied into `public/`. Zap serves the resulting files; it does not require npm or Node.js at deployment time. Keep API route declarations in `routes/` and browser assets in `public/` as described in the [frontend integration guide](docs/FRONTEND_INTEGRATION_EN.md).

## What Is Implemented and What Is Deferred

The current stable direction covers the `.zp` language core, native CLI, project manifests and lockfiles, typed checks, modules, classes, Result/Option, JSON, tests, formatter/linter, structured diagnostics, LSP foundations, a user-managed Web scaffold, bounded native Web serving, and SQLite-first migration contracts.

### Bootstrap and self-hosting status

Zap is at bootstrap stage **B4 candidate and not certified**. The Zap lexer/parser/type-checker/typed-IR work currently documented under `bootstrap/` remains **provisional and corpus-limited**: it provides differential evidence for selected fixtures, while the Rust native implementation remains the reference owner for complete semantics. Recent bounded Zap-owned backend slices cover numeric/generic collections, strings, options/errors, locals, function frames, and closure captures; these slices do not establish a general self-hosted compiler. Step 5 of the remaining plan adds Zap-owned frontend slices on top of the C backend: a tokenizer slice (`bootstrap/b4/seed_frontend.zp`), an expression-parser slice (`bootstrap/b4/seed_parser.zp`, 341 lines), and a statement-parsing/lowering slice (`bootstrap/b4/seed_lowering.zp`, 549 lines, 49 structure-gate fixtures as of 2026-12-09). The builtin-call manifest in the C backend covers 31/31 builtins, including `list_concat`.

The repository has extensive B4 verification infrastructure: a 19-row Schema v2 acceptance manifest, executable C backend fixtures, a three-platform CI matrix with emitted-C/stdout hash aggregation, a full acceptance matrix gate, artifact manifest checks, and evidence collection. As of 2026-12-09 (master `b82ae19d`), the two latest completed CI runs — [48281985678](https://github.com/hidecard/zap/actions/runs/48281985678) and [48287857702](https://github.com/hidecard/zap/actions/runs/48287857702) — are fully green (11/11 jobs), after the earlier Rust-quality `run_zap()` smoke failures were fixed (C3 MRO gate path, break/payload stderr separation), the step-6 parity blocker was fixed (opcode count 65 → 66 after `list_concat`), and the RustSec audit went green (`serde_json` 1.0.157, `url` 2.5.9). B4 remains **not-certified**: the production seed transition, a general-purpose Zap VM / runner-capable seed, and certified Rust-free seed provenance are still outstanding, so do not treat the green CI runs as self-hosting or production-ready.

Complete type inference, arbitrary-program parser and diagnostic parity, general typed-IR production, package/build ownership, VM execution ownership, and platform-seed acceptance remain future roadmap work. Do not interpret the current candidates as fully Zap-only or B4/self-hosted. The detailed boundary is maintained in the [Bootstrap Contract](docs/BOOTSTRAP_CONTRACT_EN.md), and broader product scope is tracked in the [language specification](docs/LANGUAGE_SPEC_EN.md), contracts, tests, and release notes.

A complete ORM, provider-neutral production migration platform, user-defined trait syntax, production asynchronous I/O reactor, cross-file semantic rename, template compiler, and hidden app registry are not claimed as complete. Their status is tracked in the same specification and release documentation.

## Development and AI-Agent Contribution Workflow

Zap itself is implemented in Rust. To build the runtime from source, install the pinned toolchain described by `rust-toolchain.toml`, then run:

```bash
cargo test --manifest-path native/Cargo.toml --all-targets
cargo build --release --manifest-path native/Cargo.toml
```

Before contributing, run `make doctor` to distinguish missing environment prerequisites from test failures, then run the documentation, Web scaffold, release-version, VS Code asset, and LSP parity validators described in the [documentation hub](docs/DOCUMENTATION_NAVIGATION_EN.md). The repository uses `master` as the integrated baseline; stale merged branches are pruned only after their changes are present in `master`, while active review branches remain subject to their pull requests. See the [branch hygiene and merge record](docs/BRANCH_HYGIENE_EN.md) before merging or deleting a branch.

## Release provenance

The current source baseline is v2.11.18. The [canonical current-status page](docs/CURRENT_STATUS_EN.md) records the active B0 boundary and the signed provenance fields for the latest published release. The preceding v2.3.0, v2.2.7, and earlier release records remain available in [GitHub Releases](https://github.com/hidecard/zap/releases) and the bilingual `CHANGELOG` files. Release artifacts are published only after version consistency, native tests, cross-platform builds, security checks, documentation checks, and installer verification pass.

## License

Zap is released under the [MIT License](LICENSE).
