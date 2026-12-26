# SDK error handling — exit code, `--json` envelope, JS + Python

**လက်ရှိ release line:** v2.12.0 · SDKs: npm `@zepalang/sdk` 0.2.0,
PyPI `zepa-sdk` 0.2.0

SDK များသည် `zepa` CLI binary ကို wrap လုပ်ထားခြင်းသာဖြစ်ပြီး binary ကို
**မပါဝင်ပါ**။ ထို့ကြောင့် error များသည် နေရာနှစ်ခုမှ လာသည်: CLI (exit code +
JSON envelope) နှင့် SDK ကိုယ်တိုင် (CLI ကို မစတင်နိုင်/မပြီးဆုံးနိုင်ခြင်း)။
Envelope field အပြည့်အစုံ: [CLI_CHECK_JSON_MM.md](CLI_CHECK_JSON_MM.md)။

အောက်ပါ output အားလုံးကို ဒီ repository မှ build လုပ်ထားသော
`zepa 2.12.0 (native)` binary (`cargo build --release --locked
--manifest-path native/Cargo.toml`, Linux aarch64)၊ Node v26.9.0 နှင့်
Python 3.14.9 ဖြင့် အမှန်တကယ် run ပြီး မပြင်ဘဲ ကူးထည့်ထားသည်။

## 1. CLI exit code များ

| Exit | အဓိပ္ပာယ် | `check --json` stdout | `--json` မပါလျှင် |
|------|---------|-----------------------|------------------|
| 0 | အောင်မြင် | envelope, `ok:true` | ဘာမှမထုတ် |
| 1 | diagnostic (syntax/type/file error) | envelope, `ok:false` | stderr တွင် message |
| 2 | usage error (option/command မှား) | envelope, `ZEPA-USAGE-001` | stderr တွင် message |

အောက်တွင် သုံးမည့် file နှစ်ခု:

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

## 2. `--json` envelope

အောင်မြင် (exit 0):

```console
$ zepa check --json ok.zp
{"ok":true,"schema":"zepa.check","schema_version":1,"diagnostics":[],"project":"ok.zp"}
```

မအောင်မြင် (exit 1)။ `diagnostics` ထဲရှိ entry တစ်ခုချင်းစီတွင် `code`,
`kind`, `severity`, `file`, `line`, `column`, `message`, `notes`, `help`,
`error` ပါသည်; legacy consumer များအတွက် ပထမ diagnostic ကို top level တွင်
ထပ်ပါသည်:

```console
$ zepa check --json broken.zp
{"ok":false,"schema":"zepa.check","schema_version":1,"diagnostics":[{"code":"ZEPA-SYNTAX-001","kind":"SyntaxError","severity":"error","file":"broken.zp","line":1,"column":1,"message":"unterminated string at 1:1","notes":["Check the surrounding syntax and delimiters."],"help":"Review the Zepa syntax guide for the expected form.","error":"SyntaxError at broken.zp:1:1: unterminated string at 1:1"}],"code":"ZEPA-SYNTAX-001","kind":"SyntaxError","severity":"error","file":"broken.zp","line":1,"column":1,"message":"unterminated string at 1:1","notes":["Check the surrounding syntax and delimiters."],"help":"Review the Zepa syntax guide for the expected form.","error":"SyntaxError at broken.zp:1:1: unterminated string at 1:1"}
```

မရှိသော path သည်လည်း `ZEPA-FILE-001` ဖြင့် exit 1 ဖြစ်သည်:

```console
$ zepa check --json missing.zp
{"ok":false,"schema":"zepa.check","schema_version":1,"diagnostics":[{"code":"ZEPA-FILE-001","kind":"FileNotFound","severity":"error","file":"","line":0,"column":0,"message":"manifest read failed: No such file or directory (os error 2)","notes":[],"help":null,"error":"FileNotFound: manifest read failed: No such file or directory (os error 2)"}],"code":"ZEPA-FILE-001","kind":"FileNotFound","severity":"error","file":"","line":0,"column":0,"message":"manifest read failed: No such file or directory (os error 2)","notes":[],"help":null,"error":"FileNotFound: manifest read failed: No such file or directory (os error 2)"}
```

Usage error (exit 2):

```console
$ zepa check --json --bogus
{"ok":false,"schema":"zepa.check","schema_version":1,"diagnostics":[{"code":"ZEPA-USAGE-001","kind":"UsageError","severity":"error","file":"","line":0,"column":0,"message":"unknown check option: --bogus","notes":[],"help":"Usage: zepa check [--json] [dir|file.zp]","error":"UsageError: unknown check option: --bogus"}],"code":"ZEPA-USAGE-001","kind":"UsageError","severity":"error","file":"","line":0,"column":0,"message":"unknown check option: --bogus","notes":[],"help":"Usage: zepa check [--json] [dir|file.zp]","error":"UsageError: unknown check option: --bogus"}
```

`--json` မပါလျှင် stdout သို့ ဘာမှမထုတ်ဘဲ message ကို stderr တွင် ပြသည်:

```console
$ zepa check broken.zp; echo "exit=$?"
Zepa check error: SyntaxError at broken.zp:1:1: unterminated string at 1:1
exit=1
$ zepa check --bogus; echo "exit=$?"
Zepa check usage error: unknown check option: --bogus
exit=2
```

## 3. SDK များက error ကို ပြသပုံ

| အခြေအနေ | JS (`@zepalang/sdk`) | Python (`zepa-sdk`) |
|-----------|----------------------|---------------------|
| `check()` မှ exit 0 / 1 | `{ok, diagnostics, exitCode, ...}` ကို return | `CheckResult(ok, diagnostics, exit_code, ...)` ကို return |
| `check()` မှ exit 2 | `ZepaCliError` throw (`code === 2`) | `ZepaCliError` raise (`code == 2`) |
| stdout သည် JSON မဟုတ် | `ZepaCliError` throw | `ZepaCliError` raise |
| binary မရှိ / run မရ | `ZepaCliError` throw, `code === null` | `ZepaCliError` raise, `code is None` |
| timeout / output cap ကျော် | `ZepaCliError` throw, `code === null` | `ZepaCliError` raise, `code is None` |

Diagnostic (exit 1) များသည် **exception မဟုတ်ဘဲ data** ဖြစ်သည်: `ok` /
`diagnostics` ကို စစ်ပါ။ `run()`, `fmt()`, `lint()`, `test()`, `build()`
တို့သည်လည်း throw မလုပ်ဘဲ exit code ကို return ပြန်သည်; binary ကို
မစတင်နိုင်/မပြီးဆုံးနိုင်မှသာ throw လုပ်သည်။ ရနိုင်လျှင် `err.stdout` /
`err.stderr` တွင် CLI ၏ raw output ပါသည်။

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

## 4. `zepa` install မလုပ်ထားလျှင်

အထက်ပါ script နှစ်ခုကို `PATH` တွင် `zepa` မရှိဘဲ run ထားသည်။ SDK သည်
process ကို မစတင်နိုင်သဖြင့် exit code မပါသော (`null` / `None`)
`ZepaCliError` ကို throw/raise လုပ်သည် — ဤအခြေအနေတွင် envelope မရှိပါ:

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

ဖြေရှင်းရန်: CLI ကို install လုပ်ပါ ([README_MM → Install](../README_MM.md#ai-native-programming-language-ကို-install-လုပ်ခြင်း)) သို့မဟုတ်
client ကို binary path ပေးပါ: `new ZepaClient({ binary: "/path/to/zepa" })` /
`ZepaClient(binary="/path/to/zepa")`.

ဆက်စပ်: [AGENT_SDK_MM.md](AGENT_SDK_MM.md),
[DIAGNOSTIC_MODEL_MM.md](DIAGNOSTIC_MODEL_MM.md)။
