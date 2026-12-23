# Contributing to Zepa

Thank you for your interest in Zepa — a simple, AI-native programming
language for writing, checking, and safely running AI-agent and backend
applications, built and deployed as native binaries.

## Current status (read this first)

- Latest release: **v2.12.0 — first Zepa-named release** (`zepa`
  binary; legacy `zap.toml`/`ZAP_*` fallbacks). B4 acceptance-contract
  certification was earned under the former Zap name (v2.11.19,
  Zap-named assets/binary); genuine seed evidence passed on Linux,
  Windows, macOS. Post-rename evidence is being re-earned in CI
  (macOS evidence runner-cancelled in #1173/#1178) — do not claim it
  certified until a full post-rename run passes.
- Honesty boundary: the **shipped CLI is still the Rust reference**
  (`self_hosted=false`). B4 certification is not a claim that Zepa
  already builds itself entirely; that is the next stage.
- Current phase: **compiler maturity** — parser arbitrary-program
  completeness, type inference, typed IR generalization, diagnostics
  parity, VM semantic completeness, then package/build reproducibility
  and machine-readable tooling. The web framework is deliberately aside
  until the language/compiler is mature. Please align proposals with
  this order; feature expansion ahead of correctness will be deferred.

## Quick start

```bash
git clone https://github.com/hidecard/zepa.git
cd zepa
make doctor          # check your environment first
cargo build --release --locked --manifest-path native/Cargo.toml
```

One quick check before opening a PR (fast subset):

```bash
bash scripts/bootstrap/verify_b0_artifacts.sh --release
```

Full suite (long — CI runs this; run locally when you touch compiler,
VM, bootstrap, or gates):

```bash
make test
```

## Ground rules

1. **Never weaken a gate to make it pass.** If a conformance fixture
   fails, that is a real gap: fix the implementation or report it.
   A gate that SKIPs (e.g. missing binary) is not proof — say so.
2. **Tests with every change.** New behavior needs a fixture/gate case;
   bug fixes need a regression case that failed before the fix.
3. **Docs EN/MM parity.** User-facing docs exist in English and
   Myanmar with matching sections. Update both, or say clearly in the
   PR that the MM side is pending.
4. **Diagnostics are an API.** Error codes (`ZEPA-…`) and
   `zepa check --json` fields are stable within a schema version:
   additive changes only.
5. **Small, scoped PRs.** One concern per PR, with the test evidence
   in the description (command + result, or CI link).

## Where to help

- Starter tasks: issues labelled
  [`good first issue`](https://github.com/hidecard/zepa/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)
  and [`help wanted`](https://github.com/hidecard/zepa/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22);
  questions go to [Discussions](https://github.com/hidecard/zepa/discussions).
- Compiler maturity work (parser / type inference / typed IR /
  diagnostics / VM semantics) — coordinate in an issue first; these
  areas have conformance gates that must stay green.
- Docs and translation (EN/MM), examples, and error-message quality
  are always welcome.

## Reporting bugs

Use the bug report template. Include: Zepa version (`zepa --version`),
platform/architecture, install method, a minimal `.zp` reproduction,
expected vs actual behavior, and `zepa check --json` output when the
bug is a diagnostic.

## Proposing changes

- **Language syntax/semantics, type system, runtime semantics:**
  RFC process — start from [`RFC_TEMPLATE.md`](RFC_TEMPLATE.md)
  and open a Discussion/issue to coordinate before implementing.
- **Standard library additions:** feature request issue with domain,
  proposed API signature, error behavior, and use case.
- **Everything else:** feature request issue.

## Security

See `SECURITY.md`. Do not open public issues for vulnerabilities.

## Code of conduct

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). For help choosing
where to ask, see [SUPPORT.md](SUPPORT.md).
