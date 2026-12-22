# Security Permissions — Runtime Contract

Release line: v2.11.19 (B4 acceptance contract certified; shipped CLI
က Rust reference ဖြစ်နေဆဲ၊ `self_hosted=false`)။

## 1. Restricted mode

မယုံကြည်ရသော Zepa code ကို `ZEPA_UNTRUSTED=1` ဖြင့် run ပါ။ ဒီ mode မှာ
runtime က default အားဖြင့် ပိတ်ထားသည်:

| Capability | ဥပမာ | Diagnostic |
|---|---|---|
| filesystem access | `read_text`, `write_text` | `filesystem access is disabled in untrusted mode…` |
| environment access | `env_get` | `environment access is disabled in untrusted mode…` |
| process execution | `process_run` | `process execution is disabled in untrusted mode…` |
| network access | `http_get`, `http_request`, `http_serve_once`, `web_serve` | `network access is disabled in untrusted mode…` |
| local registry source | install မှာ `file://` index | `local registry sources are disabled in untrusted mode…` |

Pure computation (arithmetic, collections, JSON, sorting) က ဆက်သုံးလို့
ရသည်။ Denied write က file မဖန်တီးပါ။

## 2. Always-on protections

- Path confinement: `../` escape ကို trusted mode မှာလည်း reject
  လုပ်သည်; `exists` က escape ဆိုလျှင် `false` ပြန်သည်။
- SSRF: loopback/private/link-local destination reject, redirect
  ပိတ်, body/response limit နှင့် timeout များ ရှိသည်။
- Registry: `ZEPA_ALLOW_INSECURE_HTTP=1` (fixture) မဟုတ်လျှင် HTTPS
  သာ, checksum-pinned install, plain HTTP default reject။

## 3. Honest boundary

Restricted mode က runtime အတွင်း capability denial ဖြစ်ပြီး OS
sandbox **မဟုတ်ပါ**။ Multi-tenant သို့မဟုတ် download လုပ်ထားသော
untrusted code အတွက် Zepa ကို သီးခြား VM/container မှာ read-only
source mount, dedicated writable directory, minimal environment,
host egress control ဖြင့် run ပါ။

## 4. Gate

`scripts/bootstrap/verify_security_permissions.sh` က denial,
no-side-effect, trusted-mode allowance, pure-code allowance, path
escape, local-registry denial တို့ကို end to end pin ထားသည်။ Zepa
binary မရှိလျှင် FAIL ဖြစ်သည် (false-green မရှိ)၊ real network ကို
မဆက်သွယ်ပါ။

## 5. Planned

Per-project `[permissions]` manifest (filesystem roots, network,
process) default-deny နှင့် `zepa check --json` မှ machine-readable
reporting — AI agent များ code မ�runမီ permission စစ်နိုင်ရန်။
မလုပ်ရသေးပါ — အားမကိုးပါနှင့်။
