# Zepa FAQ (မေးလေ့ရှိသောမေးခွန်းများ)

**ရည်ရွယ်ချက်:** Zepa နှင့်ပတ်သက်၍ မေးလေ့ရှိသော မေးခွန်းများကို တိုတိုနှင့် ရိုးသားစွာ ဖြေထားပါသည်။ အဖြေတိုင်းသည် [README](../README_MM.md) နှင့် [canonical current-status page](CURRENT_STATUS_MM.md) ၏ wording အတိုင်း ဖြစ်ပြီး ကွဲလွဲပါက ထို page များကိုသာ အတည်ယူပါ။
**Navigation:** [English FAQ](FAQ_EN.md) · [မြန်မာ Documentation hub](DOCUMENTATION_NAVIGATION_MM.md) · [Language Guide](LEARN_ZEPA_MM.md) · [Package guide](PACKAGE.md) · [လက်ရှိအခြေအနေ](CURRENT_STATUS_MM.md)

## `.zp` extension ကို ဘာကြောင့် သုံးသလဲ?

Zepa ကို ယခင်က **Zap** ဟု ခေါ်ခဲ့ပြီး `.zp` သည် ထိုအမည်ဖြင့် ရှိစဉ်ကတည်းက အသုံးပြုခဲ့သော source extension ဖြစ်ပါသည်။ 2026-12-22 တွင် Zap မှ Zepa သို့ အမည်ပြောင်းသောအခါ `.zp` extension ကို **မပြောင်းလဲဘဲ** ထားခဲ့သဖြင့် ရှိပြီးသား `.zp` source file များ ယခင်အတိုင်း ဆက်အလုပ်လုပ်ပါသည်။ အဟောင်း `zap.toml`/`zap.lock`၊ `ZAP_*` environment variable နှင့် အခြား rename မတိုင်မီ အမည်များကို fallback အဖြစ် ဆက်ဖတ်ပါသည်။ Program ကို အများအားဖြင့် `main.zp` မှ စတင်ပါသည်။

## `self_hosted=false` ဆိုတာ ဘာကို ဆိုလိုသလဲ?

**Ship လုပ်ထားသော `zepa` CLI သည် Rust reference implementation ဆက်ဖြစ်နေသည်** ဟု ဆိုလိုပါသည်။ Complete Zepa semantics အတွက် Rust native CLI/runtime က owner အဖြစ် ဆက်ရှိပါသည်။ Zepa သည် ကိုယ့်ကိုယ်ကို end-to-end **မ build နိုင်သေးပါ** — `bootstrap/` အောက်ရှိ Zepa lexer၊ parser၊ type-checker နှင့် typed-IR အလုပ်များသည် provisional၊ corpus-limited ဖြစ်ဆဲဖြစ်ပြီး parser၊ type inference၊ typed IR နှင့် diagnostics တို့သည် partial ဖြစ်ဆဲ ဖြစ်ပါသည်။ ဤအဆင့်ကို ကျော်လွန်ရန်မှာ လက်ရှိ **compiler maturity phase** (parser completeness၊ type inference၊ typed IR၊ diagnostics parity၊ ထို့နောက် package/build reproducibility) ဖြစ်ပါသည်။

## B4 ဆိုတာ ဘာလဲ?

B4 သည် **bootstrap certification contract** ဖြစ်ပါသည် — genuine Zepa-produced seed တစ်ခုက Linux၊ Windows၊ macOS သုံးခုလုံးတွင် အောင်မြင်ရမည့် evidence chain (validation parity၊ Rust-free contract၊ artifact manifest၊ full acceptance matrix၊ three-stage self-hosting၊ second-stage rebuild၊ clean environment နှင့် byte determinism) ပါဝင်သော acceptance contract ဖြစ်ပါသည်။

- ယခင် Zap အမည်ဖြင့် 2026-12-19 တွင် ပထမဆုံး certified ရရှိခဲ့သည် (CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324))။
- **2026-12-25 တွင် Zepa အမည်ဖြင့် ပြန်ရရှိခဲ့သည်** — master `32e80f9` ပေါ် full-evidence CI #1231 သည် **20/20 job အောင်** (0 failed / 0 cancelled / 0 skipped) ပြီး platform သုံးခုလုံး၏ B4 Platform Evidence နှင့် cross-platform comparison ပါဝင်သည်။
- Fast-tier CI pass သက်သက် (B4 job skipped) သည် B4 proof မဟုတ်ပါ။

## B4 က ဘာကို မဆိုလိုသလဲ?

B4 certification သည် B4 acceptance contract ကိုသာ ဆိုလိုပါသည်။ အောက်ပါတို့ကို **မဆိုလိုပါ** —

- Ship လုပ်ထားသော Rust CLI သည် Zepa-owned ဖြစ်သည်ဟု — ၎င်းသည် Rust reference ဆက်ဖြစ်သည် (`self_hosted=false`)၊
- Zepa သည် production Zepa-only သို့မဟုတ် Rust-free production language ဖြစ်ပြီဟု၊
- Complete type inference၊ arbitrary-program parsing၊ diagnostic parity၊ general typed-IR production သို့မဟုတ် package/build ownership တို့ ပြီးစီးပြီဟု — ၎င်းတို့သည် နောင် roadmap အလုပ်များ ဖြစ်ဆဲဖြစ်သည်။

အသေးစိတ် boundary ကို [Bootstrap Contract](BOOTSTRAP_CONTRACT_MM.md) တွင် ကြည့်ပါ။

## Zepa ကို ဘယ်လို install လုပ်ရမလဲ?

[v2.12.0 release page](https://github.com/hidecard/zepa/releases/tag/v2.12.0) မှ သင့် platform (Linux x86_64၊ macOS ARM64၊ Windows x86_64) နှင့်ကိုက်ညီသော archive ကို download လုပ်ပြီး checksum နှင့် signature ကို စစ်ဆေး၊ extract လုပ်ကာ `zepa` executable ကို `PATH` ပေါ်တွင် ထားပါ။ Linux တွင် —

```bash
tar -xzf zepa-2.12.0-linux-x86_64.tar.gz
cd zepa
bash install.sh
zepa --version
```

Windows တွင် extract လုပ်ထားသော folder မှ `install_windows.bat` ကို run ပါ။ v2.12.0 တွင် macOS x64 archive မပါသဖြင့် Intel Mac အသုံးပြုသူများသည် source မှ build လုပ်ရပါမည်။ Platform အလိုက် အသေးစိတ်ကို [Language Guide](LEARN_ZEPA_MM.md) တွင် ကြည့်ပါ။

## ပထမဆုံး program ကို ဘယ်လို run ရမလဲ?

`hello.zp` ကို ဖန်တီးပါ —

```zepa
fn greet(name: text) -> text:
    return "Hello, " + name

say greet("Zepa")
```

`zepa hello.zp` သို့မဟုတ် `zepa run hello.zp` ဖြင့် run ပါ။ Project အသစ်စတင်လိုပါက `zepa new my_app` ကို run ပြီး directory အသစ်ထဲတွင် `zepa check`၊ `zepa test tests` နှင့် `zepa dev` ကို အသုံးပြုပါ။

## Package များ ဘယ်မှာ ရှိသလဲ?

- **Project manifest နှင့် lockfile:** project root ရှိ `zepa.toml` နှင့် `zepa.lock`။
- **Local module များ:** `use "math"` (သို့မဟုတ် `use "math.zp"`) ကို main file ၏ directory၊ ထို့နောက် `modules/`၊ ထို့နောက် `lib/` အစဉ်လိုက် ရှာပါသည်။
- **Local path dependency များ:** `zepa.toml` တွင် ကြေညာပါ — ဥပမာ `local-lib = { path = "../local-lib" }`။ ရည်ညွှန်းထားသော directory တွင် ကိုယ်ပိုင် `zepa.toml` ရှိရပါမည်။
- **Registry package များ:** `ZEPA_REGISTRY_INDEX` ကို registry index (local path၊ `file://` သို့မဟုတ် HTTPS) သို့ သတ်မှတ်ထားမှသာ အသုံးပြုပါသည်။ စစ်ဆေးပြီးသော artifact များကို `.zepa/cache/<name>/<version>/<checksum>.pkg` တွင် cache လုပ်ပြီး `ZEPA_CACHE_DIR` ဖြင့် အခြား root သတ်မှတ်နိုင်ပါသည်။ Registry index/source ကို တိကျစွာ မသတ်မှတ်ပါက network access မဖြစ်ပါ။

Workflow အပြည့်အစုံကို [package guide](PACKAGE.md) တွင် ကြည့်ပါ။
