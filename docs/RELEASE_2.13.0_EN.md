# Zepa v2.13.0

Package-registry release: a working registry CLI, `.pkg` extraction and
import, and a live registry with its first packages — plus parser,
type-inference, diagnostics, and guest-builtin work, and B4
certification re-earned under the Zepa name. Released 2026-12-26.

## Highlights
- Registry CLI: `zepa search`, `info`, `add`, `remove`,
  `clean`, and `publish --dry-run` (validate a publish without
  uploading).
- `.pkg` archives extract and import, so a fetched package's modules
  are usable from a project.
- Live registry with five official packages — `test`, `json`, `log`,
  `sqlite`, and `jwt` (0.1.0) — fetchable through the CLI
  (`sqlite`/`jwt` require `zepa >=2.13.0`).
- Parser nesting guard: the 64-level cap now covers block
  (indentation) and generic type-annotation (`list<...>`) nesting in
  the owned parser, with Rust-reference messages
  (`block nesting too deep`, `type annotation nesting too deep`).
- Type-inference fixes: parameters in scope for call checking,
  unary/comparison returns infer, map literals infer from every entry
  (`{}` takes the context type), nested `map<text,map<...>>` index
  types parse fully, no unsound narrowing from `is_some(m) or flag`.
- Diagnostics parity: parser/lexer `at L:C` spans surface as CLI
  JSON/LSP line/column; lexer failures classify as
  `SyntaxError`/`ZEPA-SYNTAX-001`; parity gate covers missing bracket,
  unterminated string, invalid integer, return mismatch, call arity.
- Guest builtins — SQLite `db_open`/`db_exec`/`db_query`/`db_close`
  (capability-gated, workspace-confined, bound parameters, authorizer
  and caps, fail-closed in the browser build) and crypto `sha256`,
  `hmac_sha256`, `hmac_sha256_base64url`, `base64url_encode`,
  `base64url_decode`, `constant_time_equals` (JWT HS256 ready),
  unblocking the `sqlite`/`jwt` packages.
- Typed IR: `inferred_type` now resolves homogeneous
  `list<T>`/`map<text,T>`, earlier declarations, function return types,
  indexing, and conditionals (incl. `option<T>`); assignments carry it
  too, `and`/`or` infer `bool` only for bool operands, and the owned
  producer no longer defaults names/calls to `number`. Nested-block
  and member/await inference remain partial.
- Parser completeness: `elif` chains parse in the Rust reference (256-branch cap); bare reserved keywords and malformed unquoted import paths are syntax diagnostics; owned-parser flat-chain/`elif` caps and stack-based delimiter diagnostics (mismatched/unclosed delimiters are no longer silent accepts).
- try/except now catches runtime/builtin errors (invalid JSON via `from_json`, division by zero, failed `assert`), not only `raise`; resource limits still propagate. Generic methods run (method type parameters substitute like generic functions) and named arguments bind by parameter name in static checking.
- B4 re-earned under the Zepa name: full-evidence CI #1231 passed
  **20/20** (0 failed / 0 cancelled / 0 skipped) including B4 platform
  evidence on Linux, Windows, and macOS; full-evidence CI #1257 again
  passed **20/20**.

## Honest boundaries
- B4 certification covers the B4 acceptance contract, not production
  Zepa-only ownership. The shipped CLI is the Rust reference;
  `self_hosted=false`. Zepa does not yet build itself.
- Package signing is **pending**: registry packages are not yet signed,
  and this release does not claim otherwise.
- `stdlib_catalog` entries for the new guest builtins are still held
  pending their own go-ahead.
- Verify the SHA-256 checksum (and detached signature, where
  published) before use.

## Verify
Download the archive for your platform plus its `.sha256` file, verify
the checksum, extract, and run `zepa --version` (expect `2.13.0`).
Then try the registry: `zepa search json`,
`zepa info json`, and `zepa add json` in a project.
