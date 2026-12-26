# SDK error handling — exit codes, `--json` envelope, JS + Python

**Current release line:** v2.12.0 · SDKs: npm `@zepalang/sdk` 0.2.0,
PyPI `zepa-sdk` 0.2.0

The SDKs wrap the `zepa` CLI binary; they do **not** bundle it. Errors
therefore come from two places: the CLI (exit code + JSON envelope) and
the SDK itself (it could not start or finish the CLI). Full field
reference for the envelope: [CLI_CHECK_JSON_EN.md](CLI_CHECK_JSON_EN.md).

All output below was captured verbatim from a `zepa 2.12.0 (native)`
binary built from this repository (`cargo build --release --locked
--manifest-path native/Cargo.toml`, Linux aarch64), Node v26.9.0 and
Python 3.14.9.

## 1. CLI exit codes

| Exit | Meaning | `check --json` stdout | without `--json` |
|------|---------|-----------------------|------------------|
| 0 | ok | envelope, `ok:true` | nothing |
| 1 | diagnostics (syntax/type/file errors) | envelope, `ok:false` | message on stderr |
| 2 | usage error (bad option/command) | envelope, `ZEPA-USAGE-001` | message on stderr |

The two files used below:

```zepa
# ok.zp
let name = "Zepa"
say "Hello, " + name
```

```zepa
# broken.zp — unterminated string
let name = "Zepa
say "Hello, " + name
```

## 2. The `--json` envelope

Success (exit 0):

```console
$ zepa check --json ok.zp
{"ok":true,"schema":"zepa.check","schema_version":1,"diagnostics":[],"project":"ok.zp"}
```

Failure (exit 1). Each entry in `diagnostics` has `code`, `kind`,
`severity`, `file`, `line`, `column`, `message`, `notes`, `help`,
`error`; the first diagnostic is also repeated at top level for legacy
consumers:

```console
$ zepa check --json broken.zp
{"ok":false,"schema":"zepa.check","schema_version":1,"diagnostics":[{"code":"ZEPA-SYNTAX-001","kind":"SyntaxError","severity":"error","file":"broken.zp","line":1,"column":1,"message":"unterminated string at 1:1","notes":["Check the surrounding syntax and delimiters."],"help":"Review the Zepa syntax guide for the expected form.","error":"SyntaxError at broken.zp:1:1: unterminated string at 1:1"}],"code":"ZEPA-SYNTAX-001","kind":"SyntaxError","severity":"error","file":"broken.zp","line":1,"column":1,"message":"unterminated string at 1:1","notes":["Check the surrounding syntax and delimiters."],"help":"Review the Zepa syntax guide for the expected form.","error":"SyntaxError at broken.zp:1:1: unterminated string at 1:1"}
```

A path that does not exist is also exit 1, with `ZEPA-FILE-001`:

```console
$ zepa check --json missing.zp
{"ok":false,"schema":"zepa.check","schema_version":1,"diagnostics":[{"code":"ZEPA-FILE-001","kind":"FileNotFound","severity":"error","file":"","line":0,"column":0,"message":"manifest read failed: No such file or directory (os error 2)","notes":[],"help":null,"error":"FileNotFound: manifest read failed: No such file or directory (os error 2)"}],"code":"ZEPA-FILE-001","kind":"FileNotFound","severity":"error","file":"","line":0,"column":0,"message":"manifest read failed: No such file or directory (os error 2)","notes":[],"help":null,"error":"FileNotFound: manifest read failed: No such file or directory (os error 2)"}
```

Usage error (exit 2):

```console
$ zepa check --json --bogus
{"ok":false,"schema":"zepa.check","schema_version":1,"diagnostics":[{"code":"ZEPA-USAGE-001","kind":"UsageError","severity":"error","file":"","line":0,"column":0,"message":"unknown check option: --bogus","notes":[],"help":"Usage: zepa check [--json] [dir|file.zp]","error":"UsageError: unknown check option: --bogus"}],"code":"ZEPA-USAGE-001","kind":"UsageError","severity":"error","file":"","line":0,"column":0,"message":"unknown check option: --bogus","notes":[],"help":"Usage: zepa check [--json] [dir|file.zp]","error":"UsageError: unknown check option: --bogus"}
```

Without `--json` nothing goes to stdout; the message is on stderr:

```console
$ zepa check broken.zp; echo "exit=$?"
Zepa check error: SyntaxError at broken.zp:1:1: unterminated string at 1:1
exit=1
$ zepa check --bogus; echo "exit=$?"
Zepa check usage error: unknown check option: --bogus
exit=2
```

## 3. How the SDKs surface errors

| Situation | JS (`@zepalang/sdk`) | Python (`zepa-sdk`) |
|-----------|----------------------|---------------------|
| exit 0 / 1 from `check()` | returns `{ok, diagnostics, exitCode, ...}` | returns `CheckResult(ok, diagnostics, exit_code, ...)` |
| exit 2 from `check()` | throws `ZepaCliError` (`code === 2`) | raises `ZepaCliError` (`code == 2`) |
| stdout is not JSON | throws `ZepaCliError` | raises `ZepaCliError` |
| binary missing / not executable | throws `ZepaCliError`, `code === null` | raises `ZepaCliError`, `code is None` |
| timeout / output cap exceeded | throws `ZepaCliError`, `code === null` | raises `ZepaCliError`, `code is None` |

Diagnostics (exit 1) are **data, not exceptions**: check `ok` /
`diagnostics`. `run()`, `fmt()`, `lint()`, `test()`, `build()` likewise
return the exit code instead of throwing; only failing to start or
finish the binary throws. `err.stdout` / `err.stderr` hold the raw CLI
output when available.

### JavaScript

```js
// check.mjs — npm install @zepalang/sdk@0.2.0
import { ZepaClient, ZepaCliError } from "@zepalang/sdk";

const zepa = new ZepaClient(); // finds `zepa` on PATH; pass { binary } to override
try {
  const result = await zepa.check("broken.zp");
  console.log("exitCode:", result.exitCode, "ok:", result.ok);
  for (const d of result.diagnostics) {
    console.log(`${d.file}:${d.line}:${d.column} ${d.code} ${d.message}`);
  }
  process.exitCode = result.ok ? 0 : 1;
} catch (err) {
  if (!(err instanceof ZepaCliError)) throw err;
  console.error(`${err.name}: ${err.message} (code=${err.code})`);
  process.exitCode = 2;
}
```

```console
$ node check.mjs; echo "exit=$?"
exitCode: 1 ok: false
broken.zp:1:1 ZEPA-SYNTAX-001 unterminated string at 1:1
exit=1
```

### Python

```python
# check.py — pip install zepa-sdk==0.2.0
import sys

from zepa_sdk import ZepaClient, ZepaCliError

zepa = ZepaClient()  # finds `zepa` on PATH; pass binary=... to override
try:
    result = zepa.check("broken.zp")
except ZepaCliError as err:
    print(f"ZepaCliError: {err} (code={err.code})", file=sys.stderr)
    sys.exit(2)

print("exit_code:", result.exit_code, "ok:", result.ok)
for d in result.diagnostics:
    print(f"{d.file}:{d.line}:{d.column} {d.code} {d.message}")
sys.exit(0 if result.ok else 1)
```

```console
$ python check.py; echo "exit=$?"
exit_code: 1 ok: False
broken.zp:1:1 ZEPA-SYNTAX-001 unterminated string at 1:1
exit=1
```

## 4. When `zepa` is not installed

The same two scripts, run with no `zepa` on `PATH`. The SDK cannot
start the process, so it throws/raises `ZepaCliError` with no exit
code (`null` / `None`) — no envelope exists in this case:

```console
$ command -v zepa || echo "no zepa on PATH"
no zepa on PATH
$ node check.mjs; echo "exit=$?"
ZepaCliError: cannot start zepa binary 'zepa': spawn zepa ENOENT (code=null)
exit=2
$ python check.py; echo "exit=$?"
ZepaCliError: cannot start zepa binary 'zepa': [Errno 2] No such file or directory: 'zepa' (code=None)
exit=2
```

Fix: install the CLI ([README → Install](../README.md#install-the-ai-native-programming-language)) or point the
client at it: `new ZepaClient({ binary: "/path/to/zepa" })` /
`ZepaClient(binary="/path/to/zepa")`.

See also: [AGENT_SDK_EN.md](AGENT_SDK_EN.md),
[DIAGNOSTIC_MODEL_EN.md](DIAGNOSTIC_MODEL_EN.md).
