# Zepa v2.13.0

Package-registry release ဖြစ်သည်။ အလုပ်လုပ်သော registry CLI၊ `.pkg`
extraction နှင့် import၊ ပထမဆုံး package များ ပါဝင်သော live registry
တို့ ပါဝင်ပြီး parser၊ type-inference၊ diagnostics၊ guest-builtin
လုပ်ငန်းများနှင့် Zepa အမည်ဖြင့် ပြန်ရရှိသော B4 certification တို့လည်း
ပါဝင်သည်။ 2026-12-26 တွင် ထုတ်ဝေသည်။

## အဓိကအချက်များ
- Registry CLI: `zepa search`, `info`, `add`, `remove`,
  `clean` နှင့် `publish --dry-run` (upload မလုပ်ဘဲ publish ကို
  စစ်ဆေးခြင်း)။
- `.pkg` archive များ extract/import လုပ်နိုင်ပြီဖြစ်သဖြင့် fetch
  လုပ်ထားသော package ၏ module များကို project မှ သုံးနိုင်သည်။
- Official package ငါးခု — `test`, `json`, `log`, `sqlite`, `jwt`
  (0.1.0) — ပါဝင်သော live registry ကို CLI ဖြင့် fetch လုပ်နိုင်သည်
  (`sqlite`/`jwt` သည် `zepa >=2.13.0` လိုအပ်သည်)။
- Parser nesting guard: 64-level cap သည် owned parser တွင် block
  (indentation) နှင့် generic type-annotation (`list<...>`) nesting
  ကိုပါ ဖုံးအုပ်လာပြီး Rust-reference message များ
  (`block nesting too deep`, `type annotation nesting too deep`)
  သုံးသည်။
- Type-inference ပြင်ဆင်ချက်များ: parameter များ call checking scope
  တွင် ရှိလာခြင်း၊ unary/comparison return infer ဖြစ်ခြင်း၊ map
  literal များ entry တိုင်းမှ infer လုပ်ခြင်း (`{}` သည် context type
  ယူသည်)၊ nested `map<text,map<...>>` index type အပြည့်အစုံ parse
  ဖြစ်ခြင်း၊ `is_some(m) or flag` မှ unsound narrowing မဖြစ်တော့ခြင်း။
- Diagnostics parity: parser/lexer `at L:C` span များသည် CLI JSON/LSP
  line/column အဖြစ် ပေါ်လာပြီး lexer failure များကို
  `SyntaxError`/`ZEPA-SYNTAX-001` အဖြစ် ခွဲခြားသည်။ Parity gate သည်
  missing bracket, unterminated string, invalid integer, return
  mismatch, call arity တို့ကို ဖုံးအုပ်သည်။
- Guest builtin — SQLite `db_open`/`db_exec`/`db_query`/`db_close`
  (capability-gated၊ workspace-confined၊ bound parameter၊ authorizer
  နှင့် cap များ၊ browser build တွင် fail-closed) နှင့် crypto
  `sha256`, `hmac_sha256`, `hmac_sha256_base64url`,
  `base64url_encode`, `base64url_decode`, `constant_time_equals`
  (JWT HS256 အဆင်သင့်) တို့ဖြင့် `sqlite`/`jwt` package များ unblock
  ဖြစ်လာသည်။
- Typed IR: `inferred_type` သည် homogeneous `list<T>`/`map<text,T>`၊
  ရှေ့မှ declaration များ၊ function return type များ၊ indexing နှင့်
  conditional (`option<T>` အပါအဝင်) တို့ကို resolve လုပ်လာပြီး
  assignment များတွင်ပါ ပါလာသည်။ `and`/`or` သည် bool operand
  များအတွက်သာ `bool` infer လုပ်ပြီး owned producer သည် name/call
  များကို `number` ဟု default မသတ်မှတ်တော့ပါ။ Nested-block နှင့်
  member/await inference တို့မှာ partial ဖြစ်ဆဲဖြစ်သည်။
- Parser completeness + delimiter diagnostics: Rust reference တွင် `elif` chain parse ရပြီ (branch 256 cap)။ Bare reserved keyword နှင့် malformed unquoted import path များသည် syntax diagnostic ဖြစ်သည်။ Owned parser တွင် flat-chain/`elif` cap (256) နှင့် stack-based delimiter diagnostic ပါပြီး mismatched/unclosed delimiter များကို silent accept မလုပ်တော့ပါ။
- try/except သည် `raise` သာမက runtime/builtin error (invalid JSON၊ division by zero၊ failed `assert`) ကိုပါ ဖမ်းသည်။ Resource limit များသည် ဆက်လက် propagate ဖြစ်သည်။
- Generic method များ run ရပြီ (method type parameter များကို generic function ကဲ့သို့ substitute လုပ်သည်)။ Named argument များကို static checking တွင် parameter name ဖြင့် bind လုပ်သည်။
- B4 ကို Zepa အမည်ဖြင့် ပြန်ရရှိပြီ: full-evidence CI #1231 သည်
  **20/20** အောင်မြင်ခဲ့ပြီး (0 failed / 0 cancelled / 0 skipped)
  Linux, Windows, macOS တို့တွင် B4 platform evidence ပါဝင်ကာ
  full-evidence CI #1257 သည်လည်း **20/20** ထပ်မံ အောင်မြင်ခဲ့သည်။

## ရိုးသားစွာ ဖော်ပြချက်
- B4 certification သည် B4 acceptance contract ကိုသာ ဖုံးအုပ်ပြီး
  production Zepa-only ownership ကို မဆိုလိုပါ။ Shipped CLI သည် Rust
  reference ဖြစ်သည်။ `self_hosted=false`။ Zepa သည် မိမိကိုယ်ကို
  မတည်ဆောက်နိုင်သေးပါ။
- Package signing **ကျန်သေးသည်**။ Registry package များကို
  လက်မှတ်မထိုးရသေးဘဲ ဤ release တွင် ထိုးပြီးဟု မဆိုပါ။
- Guest builtin အသစ်များအတွက် `stdlib_catalog` entry များသည်
  သီးခြား go-ahead စောင့်ဆိုင်းဆဲ ဖြစ်သည်။
- အသုံးမပြုမီ SHA-256 checksum (နှင့် publish လုပ်ထားပါက detached
  signature) ကို verify လုပ်ပါ။

## Verify လုပ်ရန်
သင့် platform အတွက် archive နှင့် `.sha256` file ကို download လုပ်ပြီး
checksum verify လုပ်ကာ extract လုပ်ပြီး `zepa --version` ပြေးပါ
(`2.13.0` ဟု ပြရမည်)။ ထို့နောက် registry ကို စမ်းပါ:
`zepa search json`, `zepa info json` နှင့် project
တစ်ခုတွင် `zepa add json`။
