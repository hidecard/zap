**Current release line:** v2.11.19
# Zepa Usage Guide

**Verified baseline:** Zepa v2.11.18 development line

**Purpose:** This guide is a compact command and operations reference. For the complete installation-to-advanced learning path, use the [English Language Guide](LEARN_ZEPA_EN.md). Normative behavior belongs to the [language specification](LANGUAGE_SPEC_EN.md).

## Install the native runtime

Zepa is distributed as a standalone native executable. Download the archive that matches the operating system and CPU architecture, verify its checksum and signature, extract it, and place the executable on `PATH`. The v2.11.16 release will publish only the targets listed on its release page; do not infer support for an unlisted target.

| Platform | Archive pattern | Installation |
|---|---|---|
| Linux x86_64 | `zepa-<version>-linux-x86_64.tar.gz` | Extract and run `bash install.sh`. |
| macOS ARM64 | `zepa-<version>-macos-arm64.tar.gz` | Extract, run `chmod +x install.sh`, then `./install.sh`. |
| Windows x86_64 | `zepa-<version>-windows-x86_64.zip` | Extract and run `install_windows.bat` from Command Prompt. |

A release archive containing `bin/zepa` does not require Rust, Cargo, Python, Node.js, Java, or another language runtime on the application host. The installer uses a user-writable location by default; set `ZEPA_INSTALL_DIR` when a different destination is required.

## Create a project

Use the one-command, user-managed Web scaffold. Zepa deliberately has no Django-style `startapp` command and no hidden application registry.

```bash
zepa new my_app
cd my_app
zepa check
zepa build --locked
zepa test tests
zepa dev
```

The generated directories are ordinary user-owned files: `models/`, `functions/`, `ui/`, `routes/`, `middleware/`, `migrations/`, `admin/`, `public/`, and `tests/`. Add, remove, rename, and organize modules directly. The scaffold is a development/reference Web slice; it is not by itself a production server, ORM, admin UI, authentication system, or deployment supervisor.

For a small non-Web project, create a directory with `zepa.toml` and `main.zp`, or use the compatibility `zepa init <directory>` command. New documentation and new projects should prefer `zepa new` for the complete user-managed workflow.

## CLI workflow

| Command | Purpose |
|---|---|
| `zepa <file.zp>` | Run a source file. |
| `zepa run <file.zp>` | Explicit source-file execution. |
| `zepa new <dir>` | Create the complete user-managed Web scaffold. |
| `zepa check [dir]` | Validate a Zepa project directory, manifest, modules, and known types. |
| `zepa check --json [dir]` | Emit structured project diagnostics. |
| `zepa build [dir]` | Validate and prepare a project. |
| `zepa build --locked [dir]` | Require the existing lockfile and reject graph changes. |
| `zepa test [dir]` | Run `*_test.zp` files in deterministic order. |
| `zepa test --filter <value> [dir]` | Run matching tests. |
| `zepa test --fail-fast [dir]` | Stop after the first test failure. |
| `zepa test --json [dir]` | Emit machine-readable test results where supported. |
| `zepa fmt <file.zp>` | Format Zepa source. |
| `zepa lint <file.zp>` | Report formatting and style issues. |
| `zepa lock [dir]` | Generate canonical `zepa.lock`. |
| `zepa add <name> <version> [dir]` | Add a dependency and invalidate the old lockfile. |
| `zepa install [dir]` | Validate and install from the lockfile/cache. |
| `zepa install --locked [dir]` | Require a valid existing lockfile. |
| `zepa update [dir]` | Regenerate lock data after manifest changes. |
| `zepa web check [dir]` | Validate Web configuration and project structure. |
| `zepa db check [dir]` | Validate migration layout and database plan. |
| `zepa db plan [dir] --json` | Show a read-only SQLite migration plan. |
| `zepa db migrate [dir] --dry-run` | Preview migrations without applying them. |
| `zepa db migrate [dir] --check` | Fail when pending migrations exist. |
| `zepa dev [dir]` | Run the bounded native development server. |
| `zepa lsp` | Run the stdio language server. |

A normal development loop is:

```bash
zepa fmt main.zp
zepa lint main.zp
zepa check .
zepa test tests
zepa build --locked .
zepa db check .
```

## Packages and lockfiles

Declare package identity and dependencies in `zepa.toml`, commit the canonical `zepa.lock`, and use `zepa install --locked` in reproducible environments. Local path dependencies are validated recursively and dependency cycles are rejected. Registry operations enforce configured transport, checksums, signatures, cache bounds, and credential policy, but the registry foundation is not yet equivalent to the package volume and governance of npm, PyPI, crates.io, or Go modules.

## Web and frontend boundary

HTML, CSS, and JavaScript are ordinary files under `public/`. React, Vue, Svelte, Alpine, or another browser framework may be used as a separate build-time toolchain. Copy the generated output into the declared asset directory; the deployed Zepa executable serves the files and does not execute npm or Node.js at runtime. See the [frontend integration guide](FRONTEND_INTEGRATION_EN.md) and [Zepa Web guide](ZEPA_WEB_NATIVE_EN.md).

The current Web runtime provides bounded request/response and static/SPA development behavior. TLS termination, production concurrency, WebSocket, streaming uploads, session persistence, provider-neutral database drivers, ORM behavior, SSR/template compilation, cache invalidation, observability, and process supervision remain explicit host/deployment work.

## Safety boundary

Runtime limits for source size, execution depth, loops, values, collections, files, process output, HTTP requests, and tasks are reliability controls. They are not an OS sandbox. Untrusted Zepa code must run inside an operating-system isolation profile with an explicit filesystem, process, network, identity, and secret policy.

## Source development

The repository pins its Rust toolchain in `rust-toolchain.toml`. Source contributors should use the locked dependency graph and run the complete native tests, formatting, strict Clippy, documentation consistency, release-version, VS Code asset, LSP parity, framework, and release-preflight gates described in the [documentation navigation](DOCUMENTATION_NAVIGATION_EN.md).
