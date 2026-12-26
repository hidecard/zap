# Zepa Agent SDK — tool, permission, audit

SDKs v0.2.0 live: `npm install @zepalang/sdk` · `pip install zepa-sdk` · `cargo add zepa-sdk` · `go get github.com/ZepaLang-Dev/zepa-sdk-go@v0.2.0` (wrap the `zepa` v2.13.0 CLI; binary not bundled).

Error handling (exit codes, `--json` envelope, missing binary): [SDK_ERROR_HANDLING_EN.md](SDK_ERROR_HANDLING_EN.md).

Release line: v2.13.0 (B4 acceptance-contract certified;
`self_hosted=false`, shipped CLI is the Rust reference).

## 1. Tool contract

A tool is declared with name, description, input schema, output
schema, error schema, timeout, retry policy, permissions, and an
audit event. Reference shape (data today, syntax later):

```zepa
"read_note": {"description": "Read a note file",
  "input_fields": ["path"], "permission": "fs.read",
  "timeout_ms": 5000, "retry": 0}
```

Invalid input returns a structured `schema_error` naming the
missing field — never a crash the agent cannot react to.

## 2. Permission model

Resource-scoped, deny-by-default:

```text
fs.read:./data
fs.write:./data/output
net.connect:api.example.com
process.spawn:git
secret.read:OPENAI_API_KEY
```

No covering grant → denied and audited. Network is a domain
allowlist; shell needs explicit approval; destructive operations
start as dry-run/confirmation. Manifest mirror:

```toml
[permissions]
filesystem = ["./data"]
network = []
process = false
```

## 3. Agent loop

Input validation → plan → permission check → tool execution →
result validation → audit log → retry or final response. Budgets:
maximum steps, cost/time, per-tool timeout, retry limit, result
size limit, PII redaction, cancellation, replay, mock-tool mode.

## 4. Audit log schema v1

Each event: `seq`, timestamp, agent id, session id, tool name,
input hash, permission result (`allowed`/`denied`/`not_checked`),
duration, exit status, output hash, error code. Secret values are
never logged. The reference implementation records input/output
byte counts; the native runtime must record SHA-256 hashes.

## 5. Acceptance criteria

Starter uses 3 tools; missing permission fails safe; invalid input
is a schema error; timeout leaves no process; a run replays
deterministically; the audit log reconstructs the sequence.

## 6. Native enforcement increment (next, not yet landed)

Parse `[permissions]` in the manifest; check grants inside
`read_text`/`write_text`/`process_run`/network builtins so skipping
the SDK cannot bypass; SHA-256 audit hashes; timeout process kill;
deny test in CI proving the builtin itself refuses. Until then this
SDK is a reference implementation, not a sandbox.
