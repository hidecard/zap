# Zepa v2.12.0

First **Zepa**-named release. Zepa was formerly named **Zap**; the `.zp`
source extension is unchanged.

## Highlights
- `zepa` executable and `zepa-2.12.0-…` archives (Linux x86_64,
  macOS ARM64, Windows x86_64; no macOS x64 archive).
- Legacy fallbacks kept: `zap.toml`/`zap.lock`, `ZAP_*` environment
  variables, `zap.*` schema ids, `ZAP-*` diagnostic codes,
  `X-Zap-Package-*` headers. New projects use `zepa.toml`/`zepa.lock`
  and `ZEPA_*`.
- Generic substitution bridges `result<T>` / `result<T, E>` arities
  (static + runtime).
- `while` conditions read previous-iteration assignments (host
  stale-`vars` fix) with regression test; seed `try_depth` guarded loop.
- CI false-green fixes: forced-cancellation step runs the exact test;
  B1 parser gate rejects stale-output/all-skip passes.
- Community: Discussions, roadmap, good-first issues, CONTRIBUTING/CoC
  links, PR template, SUPPORT.md. VS Code: ZepaLang for VS Code 0.1.1.

## Honest boundaries
- B4 acceptance-contract certification was earned under the Zap name
  (v2.11.19). Post-rename CI #1173 finished 18 passed / 0 failed with
  macOS B4 evidence runner-cancelled; #1178 lost macOS jobs the same
  way. A fully green post-rename run including macOS B4 evidence is
  not yet re-earned and is not claimed for v2.12.0.
- Shipped CLI is the Rust reference; `self_hosted=false`.
- Clean-machine install verification is still pending; verify the
  SHA-256 checksum and detached signature before use.

## Verify
Download the archive for your platform plus its `.sha256` and `.asc`
files and `zepa-2.12.0-release-signing-key.asc`, verify checksum and
signature, extract, and run `zepa --version` (expect `2.12.0`).
