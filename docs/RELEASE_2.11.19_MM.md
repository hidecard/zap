# Zap v2.11.19 ထုတ်ဝေမှု မှတ်တမ်း

## Release အကျဉ်းချုပ်

- B4 acceptance contract certified ဖြစ်ပါပြီ: Zap ကိုယ်တိုင် ထုတ်လုပ်သော seed evidence သည် Linux x86_64၊ Windows x86_64 နှင့် macOS ARM64 တို့တွင် CI run 50457457324 ၌ အောင်မြင်ခဲ့သည်။
- Zap-owned VM coverage ပြည့်စုံပါပြီ: opcode 66/66 နှင့် builtin 31/31 ကို CI ဖြင့် သက်သေပြပြီး ဖြစ်သည်။
- Seed frontend ownership ပြည့်စုံပါပြီ (f1–f5): try/except/raise၊ break/continue၊ field/method access၊ class/constructor နှင့် nested-function closure ပါသော import/export။
- Seed lowering gate: fixture 1,263 ခုကို CI ဖြင့် သက်သေပြပြီး ဖြစ်သည်။
- Runner entry: guest `argv` support ပါသော single-file နှင့် import-inlining execution။
- Seed production မြန်ဆန်ပြီး deterministic ဖြစ်ပါပြီ: shared return dispatch နှင့် `-O0` seed C compile (seed production သည် နာရီများစွာမှ စက္ကန့်ပိုင်းသို့ ကျဆင်းခဲ့သည်)၊ macOS တွင် ad-hoc re-signing ပါသော deterministic Mach-O `LC_UUID` နှင့် Windows seed stdout အတွက် CRLF-normalized evidence comparison များ။

## Platform ထောက်ခံမှု

- Linux x86_64: စစ်ဆေးပြီး (Zap ကိုယ်တိုင် ထုတ်လုပ်သော seed evidence အောင်မြင်)
- macOS ARM64: စစ်ဆေးပြီး (Zap ကိုယ်တိုင် ထုတ်လုပ်သော seed evidence အောင်မြင်)
- Windows x86_64: စစ်ဆေးပြီး (Zap ကိုယ်တိုင် ထုတ်လုပ်သော seed evidence အောင်မြင်)

## လုံခြုံရေး

- Lockfile update များဖြင့် RustSec advisory များကို ဖြေရှင်းပြီး: `serde_json` 1.0.154 → 1.0.157 နှင့် `url` 2.5.8 → 2.5.9။
- `certification_ready=true` သည် Zap ကိုယ်တိုင် ထုတ်လုပ်သော seed များအတွက်သာ ဖြစ်သည်; cargo ဖြင့် ဆောက်သော Rust seed များသည် `certification_ready=false` အဖြစ် ဆက်ရှိနေသည်။

## Implemented scope

ဤ release တွင် ပါဝင်သော implemented features နှင့် improvements များမှာ:
- Platform သုံးခုလုံးတွင် genuine-seed evidence ဖြင့် ကျောထောက်နောက်ခံပြုထားသော B4 acceptance-contract certification (validation parity၊ rust-free checks၊ acceptance၊ three-stage self-hosting၊ second-stage rebuild၊ clean-environment နှင့် byte-determinism gate များ)
- ပြည့်စုံသော Zap-owned VM opcode နှင့် builtin coverage
- ပြည့်စုံသော Zap-owned seed frontend (try၊ break/continue၊ field/method၊ class၊ import/closure)
- `zap run <file> [args...]` နှင့် `zap --help` dispatch ပါသော general-purpose Zap-produced seed
- C seed runtime တွင် typed scalar များနှင့် real compact JSON၊ interned scalar ပါသော dynamic heap registry နှင့် `exit()` တွင် output flushing

## Deferred scope

အောက်ပါတို့သည် နောက် release များအတွက် deferred ဖြစ်သည်:
- Shipped CLI သည် Rust reference implementation အဖြစ် ဆက်ရှိနေဆဲ ဖြစ်သည် (`self_hosted=false`); Zap-owned shipped CLI သည် နောက်အဆင့် ဖြစ်သည်
- Rust သည် complete language semantics ၏ reference owner အဖြစ် ဆက်ရှိနေသည်
- `native/src/stdlib_catalog.rs` catalog ပြည့်စုံအောင် လုပ်ခြင်း (owner go-ahead စောင့်ဆိုင်းဆဲ)
- Full framework ecosystem expansion
- Package registry နှင့် လက်ရှိ bounded foundation ထက် ကျော်လွန်သော broad async feature expansion
