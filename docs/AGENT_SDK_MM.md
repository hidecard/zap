# Zepa Agent SDK — tool, permission, audit

SDKs v0.2.0 live: `npm install @zepalang/sdk` · `pip install zepa-sdk` · `cargo add zepa-sdk` · `go get github.com/ZepaLang-Dev/zepa-sdk-go@v0.2.0` (wrap the `zepa` v2.13.0 CLI; binary not bundled).

Error handling (exit code, `--json` envelope, binary မရှိခြင်း): [SDK_ERROR_HANDLING_MM.md](SDK_ERROR_HANDLING_MM.md)။

Release line: v2.13.0 (B4 acceptance-contract certified;
`self_hosted=false`, shipped CLI က Rust reference ဖြစ်သည်)။

## 1. Tool contract

Tool တစ်ခုကို name, description, input schema, output schema,
error schema, timeout, retry policy, permissions, audit event
တို့ဖြင့် သတ်မှတ်သည်။ Reference shape (ယခု data, နောင် syntax) —

```zepa
"read_note": {"description": "Read a note file",
  "input_fields": ["path"], "permission": "fs.read",
  "timeout_ms": 5000, "retry": 0}
```

Input မမှန်လျှင် missing field ကို ဖော်ပြသော structured
`schema_error` ပြန်ပေးသည် — agent တုံ့ပြန်မရသော crash မဟုတ်။

## 2. Permission model

Resource အလိုက် သတ်မှတ်ပြီး default က deny ဖြစ်သည် —

```text
fs.read:./data
fs.write:./data/output
net.connect:api.example.com
process.spawn:git
secret.read:OPENAI_API_KEY
```

Covering grant မရှိလျှင် deny လုပ်ပြီး audit မှတ်သည်။ Network က
domain allowlist၊ shell က explicit approval၊ destructive
operation က dry-run/confirmation မှ စတင်သည်။ Manifest mirror —

```toml
[permissions]
filesystem = ["./data"]
network = []
process = false
```

## 3. Agent loop

Input validation → plan → permission check → tool execution →
result validation → audit log → retry သို့မဟုတ် final response။
Budget များ — maximum steps, cost/time, per-tool timeout, retry
limit, result size limit, PII redaction, cancellation, replay,
mock-tool mode။

## 4. Audit log schema v1

Event တစ်ခုစီတွင် `seq`, timestamp, agent id, session id, tool
name, input hash, permission result
(`allowed`/`denied`/`not_checked`), duration, exit status, output
hash, error code ပါဝင်သည်။ Secret value များကို log မထည့်ရ။
Reference implementation က input/output byte count မှတ်ပြီး native
runtime က SHA-256 hash မှတ်ရမည်။

## 5. Acceptance criteria

Starter က tool ၃ ခု သုံးသည်၊ permission မရှိလျှင် fail-safe၊
input မမှန်လျှင် schema error၊ timeout ဖြစ်လျှင် process
မကျန်ရ၊ run ကို deterministic replay လုပ်နိုင်ရမည်၊ audit log
မှ sequence ပြန်ဖတ်နိုင်ရမည်။

## 6. Native enforcement increment (နောက်အဆင့်၊ မတင်ရသေး)

Manifest `[permissions]` ကို parse လုပ်ရန်၊ SDK ကို ကျော်လျှင်လည်း
မလွတ်အောင် `read_text`/`write_text`/`process_run`/network builtin
အတွင်း grant စစ်ရန်၊ SHA-256 audit hash၊ timeout process kill၊
builtin ကိုယ်တိုင် ငြင်းကြောင်း CI deny test ဖြင့် သက်သေပြရန်။
အဲ့ဒီအထိ ဒီ SDK သည် reference implementation သာဖြစ်ပြီး
sandbox မဟုတ်သေးပါ။
