# Zepa FAQ

**Purpose:** Short, honest answers to common questions about Zepa. Every answer follows the wording of the [README](../README.md) and the [canonical current-status page](CURRENT_STATUS_EN.md); if they ever disagree, those pages win.
**Navigation:** [မြန်မာ FAQ](FAQ_MM.md) · [Documentation hub](DOCUMENTATION_NAVIGATION_EN.md) · [Language Guide](LEARN_ZEPA_EN.md) · [Package guide](PACKAGE_EN.md) · [Current status](CURRENT_STATUS_EN.md)

## Why the `.zp` extension?

Zepa was formerly called **Zap**, and `.zp` is the source extension the language already used under that name. When Zap was renamed to Zepa (2026-12-22), the `.zp` extension stayed **unchanged**, so existing `.zp` source files keep working as they are. Legacy `zap.toml`/`zap.lock`, `ZAP_*` environment variables, and other pre-rename names are still read as fallbacks. A program is usually started from `main.zp`.

## What does `self_hosted=false` mean?

It means the **shipped `zepa` CLI is still the Rust reference implementation**. The Rust native CLI/runtime remains the owner of complete Zepa semantics. Zepa does **not** yet build itself end-to-end: the Zepa lexer, parser, type-checker, and typed-IR work under `bootstrap/` is still provisional and corpus-limited, and parser, type inference, typed IR, and diagnostics remain partial. Moving beyond this is the current **compiler maturity phase** (parser completeness, type inference, typed IR, diagnostics parity, then package/build reproducibility).

## What is B4?

B4 is the **bootstrap certification contract**: an acceptance contract with an evidence chain (validation parity, the Rust-free contract, artifact manifest, full acceptance matrix, three-stage self-hosting, second-stage rebuild, clean environment, and byte determinism) that a genuine Zepa-produced seed must pass on Linux, Windows, and macOS.

- It was first certified under the former Zap name on 2026-12-19 (CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324)).
- It was **re-earned under the Zepa name on 2026-12-25**: full-evidence CI #1231 on master `32e80f9` passed **20/20 jobs** (0 failed / 0 cancelled / 0 skipped), including B4 Platform Evidence on all three platforms and the cross-platform comparison.
- Fast-tier CI passes alone (B4 jobs skipped) are not B4 proof.

## What does B4 NOT mean?

B4 certification covers the B4 acceptance contract only. It does **not** mean:

- that the shipped Rust CLI is Zepa-owned — it is still the Rust reference (`self_hosted=false`);
- that Zepa is production Zepa-only or a Rust-free production language;
- that complete type inference, arbitrary-program parsing, diagnostic parity, general typed-IR production, or package/build ownership are done — those remain future roadmap work.

See the [Bootstrap Contract](BOOTSTRAP_CONTRACT_EN.md) for the detailed boundary.

## How do I install Zepa?

Download the archive for your platform from the [v2.12.0 release page](https://github.com/hidecard/zepa/releases/tag/v2.12.0) (Linux x86_64, macOS ARM64, Windows x86_64), verify its checksum and signature, extract it, and put the `zepa` executable on `PATH`. On Linux:

```bash
tar -xzf zepa-2.12.0-linux-x86_64.tar.gz
cd zepa
bash install.sh
zepa --version
```

On Windows, run `install_windows.bat` from the extracted folder. There is no macOS x64 archive in v2.12.0; Intel Mac users build from source. The [Language Guide](LEARN_ZEPA_EN.md) has platform-specific details.

## How do I run my first program?

Create `hello.zp`:

```zepa
fn greet(name: text) -> text:
    return "Hello, " + name

say greet("Zepa")
```

Run it with `zepa hello.zp` or `zepa run hello.zp`. To start a project instead, use `zepa new my_app`, then `zepa check`, `zepa test tests`, and `zepa dev` inside the new directory.

## Where do packages live?

- **Project manifest and lockfile:** `zepa.toml` and `zepa.lock` at the project root.
- **Local modules:** `use "math"` (or `use "math.zp"`) is searched relative to the main file, then `modules/`, then `lib/`.
- **Local path dependencies:** declared in `zepa.toml`, for example `local-lib = { path = "../local-lib" }`; the referenced directory must contain its own `zepa.toml`.
- **Registry packages:** only used when `ZEPA_REGISTRY_INDEX` points to a registry index (local path, `file://`, or HTTPS). Verified artifacts are cached at `.zepa/cache/<name>/<version>/<checksum>.pkg`, unless `ZEPA_CACHE_DIR` specifies another root. No network access occurs unless a registry index/source is explicitly configured.

See the [package guide](PACKAGE_EN.md) for the full workflow.
