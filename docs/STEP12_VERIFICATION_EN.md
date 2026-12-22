# Step 12 Verification — P2-02/03/04 Synchronization (M3-STDLIB-01 / M3-LSP-01 / M3-DOC-01)

**Baseline:** master `8611bc42`, release line v2.11.18 (`native/Cargo.toml` — authoritative version source)
**Date:** 2026-12-09
**Method:** static read-only comparison of repo docs against the native implementation. No gates, cargo, or Zepa scripts were run. Nothing in this note was pushed.

## Summary

| Item | Verdict |
|---|---|
| M3-STDLIB-01 — stdlib stability policy vs API | **Drift found and partly fixed** — index/policy baselines stale; catalog omits 3 implemented builtins |
| M3-LSP-01 — LSP/VS Code parity vs parser/AST | **In sync as far as static reading can prove** — catalog-driven completion confirmed at source level; version agrees |
| M3-DOC-01 — documentation split vs content | **Drift found and fixed** — checked-surfaces table had decayed; roadmap/current-status CI evidence stale |

## M3-STDLIB-01 — findings

### Checked surfaces

- `native/Cargo.toml` version `2.11.18` — authoritative.
- `native/src/stdlib_catalog.rs` (blob `3074b8da…`, machine-readable catalog, 68 builtins) vs `docs/STDLIB_INDEX_EN.md` (70 listed APIs) vs `native/src/evaluator.rs` + `native/src/stdlib.rs` (runtime dispatch).

### Drift 1 — index baseline stale (FIXED in prepared file)

`docs/STDLIB_INDEX_EN.md` said "Verified baseline: Zepa v2.11.7 development line" and "cataloged as stable for the v2.11.7 development line". The release line is v2.11.18. Fixed in the prepared `docs/STDLIB_INDEX_EN.md` (both occurrences → v2.11.18). Same staleness in `docs/STDLIB_INDEX_MM.md` — fixed mechanically (version strings only, no Burmese prose touched).

### Drift 2 — index missing a cataloged builtin (FIXED in prepared file)

The catalog lists `web_serve` (`network` domain) but the index network row did not. Added to the prepared `docs/STDLIB_INDEX_EN.md` network row. Verified `web_serve` is dispatched in `native/src/evaluator.rs` (line 3832).

### Drift 3 — catalog missing three implemented public builtins (NOT fixed in a doc — needs a code change)

The following are implemented in the native runtime and documented in the public index, but absent from the machine-readable catalog that the stability policy calls the normative source:

| Builtin | Domain (per index) | Implemented in | Semantics (from source) |
|---|---|---|---|
| `upper` | `text` | `native/src/stdlib.rs` (`unary`, `to_uppercase`) | `upper(text) -> text` |
| `get` | `collections` | `native/src/evaluator.rs` (line 870) | `get(map, text key, default) -> value` |
| `exists` | `filesystem` | `native/src/evaluator.rs` (line 1514) | `exists(text path) -> bool`, confined path, `false` outside the root |

Prepared fix: `native/stdlib_catalog.patch` adds the three `stable_builtin!` entries (domains/text→`Pure`, collections→`Pure`, filesystem→`ExternalIo` via the existing domain-default mapping). The patch was dry-applied against the master blob copy and applies cleanly. It still needs `cargo test` (catalog tests) and CI before any push — that verification was out of scope for this static task.

### Drift 4 — policy release-decision line stale (FIXED in prepared file)

`docs/STDLIB_POLICY_EN.md` "Current release decision" said "For v2.2.7, all cataloged … remain **stable**". Corrected to v2.11.18 in the prepared file. Same staleness in `docs/STDLIB_POLICY_MM.md` line 81 — fixed mechanically (version string only).

### Bootstrap builtins are a separate namespace — not drift

The Python reference `_BUILTIN_SPECS` in `host/zepa-bootstrap/c_backend.py` has 31 entries (`str`, `int`, `json`, `len_str`, `keys`, `values`, `has_key`, `contains`, `push`, `reverse`, `argv`, `argc`, `read_file`, `write_file`, `exists`, `is_error`, `error`, `error_message`, `unwrap`, `some`, `none`, `option_is_some`, `is_some`, `option_is_none`, `is_none`, `option_unwrap_or`, `async`, `await`, `join`, `diagnostic`, `equal`). These are bootstrap-layer names, not the public stdlib catalog (68 entries). `read_file`, `write_file`, and `diagnostic` exist only in the bootstrap layer — they are not native public builtins and correctly do not appear in the catalog or index. `exists` appears in both namespaces with different implementations (bootstrap `file_exists` helper vs native confined-path `exists`); the name collision is noted for the Step 5 owners, not changed here.

## M3-LSP-01 — findings

- `native/src/lsp.rs` references `stdlib_catalog` (catalog-driven completion confirmed by code search).
- `vscode-extension/package.json` version is `2.11.18` — agrees with `native/Cargo.toml`.
- `docs/ASYNC_LSP_EN.md` states M3-LSP-01 keeps editor surfaces aligned with the canonical AST, lexer spans, async facade, and stdlib catalog; no parser/AST change on master since that statement contradicts it (no parser change was in the reviewed commits `23d778c`, `b6fda4e`, `491a7379`, `b113b293`, `8611bc42`, which touch gates, builtin dispatch, and lockfiles only).
- No drift provable from reading alone. Full parity still requires running `scripts/test_lsp_semantic_parity.sh` and `scripts/test_lsp_protocol_sync.sh` — not run here (out of scope: no local gates).

## M3-DOC-01 — findings

### Drift 5 — checked-surfaces table decayed (FIXED in prepared files)

In `docs/DOCUMENTATION_NAVIGATION_EN.md` and `docs/DOCUMENTATION_NAVIGATION_MM.md`, the "M3-DOC-01 checked surfaces" table's six data rows had decayed to bare `— v2.11.18` strings with no audience, entry-point, or companion cells (confirmed by two independent reads: `get_file_contents` and code search). The prepared files rebuild the table from the "Choose a path" table in the same file (10 audience rows; entry point = first "Start here" link, canonical companion = first "Continue with" link). The original six rows' intended content could not be recovered from the repo, so the rebuild covers all ten audiences instead of guessing which six were listed.

### Drift 6 — roadmap / current-status CI evidence stale (FIXED in prepared ROADMAP_EN.md)

`docs/ROADMAP_EN.md` and `docs/CURRENT_STATUS_EN.md` cited "master `b5b5fa1`" and CI run `42849365359` (which failed the `run_zepa()` smoke). The prepared `docs/ROADMAP_EN.md` updates the evidence paragraph to master `8611bc42` and the smoke-success runs 48195734317 / 48198429451 / 48201179181, with run 48203479329 noted as in progress at check time. `CURRENT_STATUS_EN.md` was read but not prepared — it is a 19 KB status page whose CI paragraph needs the same refresh by its owner at push time (listed in PUSH_NOTES.md as remaining work).

### In sync (verified)

- `README.md`: release line and download links all v2.11.18.
- `docs/DOCUMENTATION_NAVIGATION_EN.md` header: "Verified baseline: Zepa v2.11.18".
- `docs/STDLIB_POLICY_EN.md` header/baseline: v2.11.18 (only the release-decision line was stale).

## What was NOT verified (needs execution, out of scope)

- `cargo test` for the catalog patch (catalog tests, stdlib security corpus, Clippy).
- `scripts/test_lsp_semantic_parity.sh`, `scripts/test_lsp_protocol_sync.sh`, `scripts/validate_release_version.sh`, release preflight.
- Whether the `upper`/`get`/`exists` catalog omissions break any existing test — no test run was performed.
- The Burmese (MM) translations of the rebuilt navigation table rows and the corrected index/policy lines beyond mechanical version-string changes; a Burmese-speaking reviewer should confirm the MM files before push.
