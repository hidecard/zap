# Agent starter sample

Tool contract + resource-scoped permission + audit log, as a Zepa
reference implementation on proven surface only.

- 3 tools: `read_note` (fs.read, granted), `write_note` (fs.write,
  **denied** — no grant), `summarize` (pure).
- Deny-by-default: no covering grant → `permission_denied`, audited.
- Missing input field → structured `schema_error`, not a crash.
- Every call appends an audit event; output is deterministic
  (replay = byte-identical audit JSON).

## Limitations (honest)

Reference implementation, **not runtime enforcement**: code that
skips the SDK check can still call builtins directly. Native
enforcement (builtin-level deny, SHA-256 audit hashes, timeout
kill) is the next increment — see `docs/AGENT_SDK_EN.md`.
Timeout/retry are contract fields; step budget is caller-enforced.
