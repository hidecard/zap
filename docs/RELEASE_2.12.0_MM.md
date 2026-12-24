# Zepa v2.12.0

**Zepa** အမည်ဖြင့် ပထမဆုံး release ဖြစ်သည်။ Zepa ကို အရင်က **Zap** ဟု
ခေါ်ခဲ့ပြီး `.zp` source extension မပြောင်းပါ။

## အဓိကအချက်များ
- `zepa` executable နှင့် `zepa-2.12.0-…` archive များ (Linux x86_64,
  macOS ARM64, Windows x86_64; macOS x64 archive မပါ)။
- Legacy fallback များ ဆက်ရှိသည်: `zap.toml`/`zap.lock`, `ZAP_*`
  environment variable, `zap.*` schema id, `ZAP-*` diagnostic code,
  `X-Zap-Package-*` header။ Project အသစ်များတွင် `zepa.toml`/`zepa.lock`
  နှင့် `ZEPA_*` ကို သုံးသည်။
- Generic substitution တွင် `result<T>` / `result<T, E>` arity ချိတ်ဆက်မှု
  (static + runtime)။
- `while` condition သည် ယခင် iteration assignment များကို ဖတ်နိုင်ပြီ
  (host stale-`vars` ပြင်ဆင်ချက်)၊ regression test ပါဝင်သည်။
- CI false-green ပြင်ဆင်ချက်များ: forced-cancellation step သည် test
  အတိအကျကို ပြေးစေပြီး B1 parser gate သည် stale-output/all-skip pass ကို
  လက်မခံတော့ပါ။
- Community: Discussions, roadmap, good-first issue, CONTRIBUTING/CoC
  link, PR template, SUPPORT.md။ VS Code: ZepaLang for VS Code 0.1.1။

## ရိုးသားစွာ ဖော်ပြချက်
- B4 acceptance-contract certification ကို Zap အမည်ဖြင့် (v2.11.19)
  ရရှိခဲ့သည်။ အမည်ပြောင်းပြီးနောက် CI #1173 သည် 18 passed / 0 failed
  ဖြစ်သော်လည်း macOS B4 evidence runner-cancelled ဖြစ်ခဲ့ပြီး #1178
  တွင်လည်း macOS job များ ထိုနည်းတူ ဖြစ်ခဲ့သည်။ macOS B4 evidence
  အပါအဝင် post-rename full green ပြန်မရရှိသေးသဖြင့် v2.12.0 အတွက်
  ရရှိပြီဟု မဆိုပါ။
- Shipped CLI သည် Rust reference ဖြစ်သည်။ `self_hosted=false`။
- Clean-machine install verification ကျန်သေးသည်။ အသုံးမပြုမီ SHA-256
  checksum နှင့် detached signature ကို verify လုပ်ပါ။

## Verify လုပ်ရန်
သင့် platform အတွက် archive နှင့် `.sha256`, `.asc` file များ၊
`zepa-2.12.0-release-signing-key.asc` ကို download လုပ်ပြီး checksum/
signature verify လုပ်ကာ extract လုပ်ပြီး `zepa --version` ပြေးပါ
(`2.12.0` ဟု ပြရမည်)။
