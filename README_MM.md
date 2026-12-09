# Zap — AI-Native Programming Language

![Zap AI-Native Programming Language banner](assets/branding/zap-banner.png)

[![Zap CI](https://github.com/hidecard/zap/actions/workflows/ci.yml/badge.svg)](https://github.com/hidecard/zap/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/hidecard/zap?display_name=tag&sort=semver&color=2ea44f)](https://github.com/hidecard/zap/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20Windows%20%7C%20macOS-lightgrey.svg)](https://github.com/hidecard/zap/actions)
[![Source: .zp](https://img.shields.io/badge/source-.zp-8A2BE2.svg)](README.md)

**ဘာသာစကားရွေးချယ်ရန်:** [English README](README.md) · [မြန်မာ README](README_MM.md) · [မြန်မာ Documentation hub](docs/DOCUMENTATION_NAVIGATION_MM.md) · [Zap Language Guide](docs/LEARN_ZAP_MM.md) · [Rust independence အသေးစိတ် TODO](docs/RUST_INDEPENDENCE_ROADMAP_MM.md)

> **Zap** သည် `.zp` source file၊ indentation-based block၊ optional type check၊ explicit module၊ structured error နှင့် standalone native runtime ပါဝင်သော **AI-Native general-purpose programming language** ဖြစ်ပါသည်။ လူနှင့် AI agent နှစ်မျိုးလုံးက project ကို စစ်ဆေး၊ build၊ test၊ debug နှင့် maintain လုပ်နိုင်ရန် tools နှင့် project contract များကို ရည်ရွယ်တည်ဆောက်ထားပါသည်။

Zap သည် native executable အဖြစ် ဖြန့်ချိထားသောကြောင့် install ပြီးနောက် application runtime အတွက် Python၊ Node.js၊ Java သို့မဟုတ် Rust ထပ်မလိုပါ။ HTML၊ CSS၊ plain JavaScript သို့မဟုတ် React၊ Vue၊ Svelte စသည့် frontend tool များ၏ build output ကို project `public/` directory ထဲ ထည့်ပြီး Zap ဖြင့် serve လုပ်နိုင်ပါသည်။

## AI-Native Programming Language — လက်ရှိ Release

| အချက် | အခြေအနေ |
|---|---|
| လက်ရှိ release line | `v2.11.18` |
| Source file | `.zp`၊ အများအားဖြင့် `main.zp` |
| Project manifest | `zap.toml` |
| Lockfile | `zap.lock` |
| Runtime | Standalone native executable |
| Platforms | Linux x86_64၊ Windows x86_64၊ macOS ARM64 |
| Bootstrap stage | **B4 candidate / not certified** — bounded Zap-owned C backend slice များနှင့် platform C-backend evidence ရှိပြီး၊ full-language production ownership နှင့် certified Rust-free seed provenance များ ကျန်နေသေးသည် |
| Reference implementation | Complete semantics အတွက် Rust native CLI/runtime က reference owner အဖြစ် ဆက်ရှိသည် |
| License | MIT |
| Repository | [github.com/hidecard/zap](https://github.com/hidecard/zap) |
| Releases | [GitHub Releases](https://github.com/hidecard/zap/releases) |
| လက်ရှိအခြေအနေ | [Canonical current-status page](docs/CURRENT_STATUS_MM.md) |

## AI-Native Programming Language ကို Install လုပ်ခြင်း

Zap ၏ AI-native roadmap သည် Phase 0 B4 self-hosting/certification ကို အရင်ဆုံးပြီးစီးစေပြီး၊ ထို့နောက် language/runtime reliability၊ developer experience၊ machine-readable AI interface၊ permission-aware agent tools၊ real-world application၊ provider-neutral AI contract နှင့် community/adoption အဆင့်များသို့ ဆက်သွားမည်ဖြစ်သည်။ လက်ရှိ B4 သည် မပြီးစီးသေးသောကြောင့် scaffold သို့မဟုတ် bounded backend slice ကို production-ready ဟု မယူဆရပါ။ အသေးစိတ်ကို [Roadmap](docs/ROADMAP_EN.md)၊ [TODO](TODO.md) နှင့် [လက်ရှိအခြေအနေ](docs/CURRENT_STATUS_MM.md) တွင် ကြည့်နိုင်ပါသည်။

သင့် operating system နှင့် CPU architecture ကိုက်ညီသော archive ကို [v2.11.18 release page](https://github.com/hidecard/zap/releases/tag/v2.11.18) မှ download လုပ်ပြီး checksum/signature verify လုပ်ကာ extract လုပ်ပါ။

### Linux

```bash
tar -xzf zap-2.11.18-linux-x86_64.tar.gz
cd zap
bash install.sh
zap --version
```

### macOS ARM64

```bash
tar -xzf zap-2.11.18-macos-arm64.tar.gz
cd zap
chmod +x install.sh
./install.sh
zap --version
```

### Windows

မျှော်မှန်းထားသော archive သည် `zap-2.11.18-windows-x86_64.zip` ဖြစ်ပါသည်။

```bat
cd C:\Zap
install_windows.bat
zap.exe --version
```

Administrator access မရှိပါက executable ကို user-owned directory ထဲတွင်ထားပြီး ထို directory ကို `PATH` ထဲထည့်နိုင်ပါသည်။ Platform-specific installation အပြည့်အစုံအတွက် [မြန်မာ Language Guide](docs/LEARN_ZAP_MM.md) ကို ဖတ်ပါ။

## Command တစ်ကြောင်းဖြင့် project ဆောက်ခြင်း

Zap တွင် Django-style `startapp` command နှင့် hidden app registry မရှိပါ။ Project တစ်ခုလုံးကို command တစ်ကြောင်းဖြင့် စတင်ဖန်တီးပြီး နောက်ပိုင်း file/module များကို User ကိုယ်တိုင် manage လုပ်နိုင်ပါသည်။

```bash
zap new my_app
cd my_app
zap check
zap build --locked
zap test tests
zap dev
```

Generator က အောက်ပါ structure ကို ထုတ်ပေးပါသည်။

```text
my_app/
├── zap.toml
├── zap.lock
├── main.zp
├── web.zp
├── server.zp
├── models/
├── functions/
├── ui/
├── routes/
├── middleware/
├── migrations/
├── admin/
├── public/
└── tests/
```

ဤ directory များသည် user-owned ordinary files ဖြစ်ပါသည်။ `models/` တွင် data shape/validation၊ `functions/` တွင် business logic၊ `ui/` တွင် browser UI metadata၊ `routes/` တွင် HTTP route၊ `middleware/` တွင် request/response policy၊ `migrations/` တွင် schema change၊ `admin/` တွင် optional administration registration၊ `public/` တွင် browser assets နှင့် `tests/` တွင် executable checks များကို ထားပါ။

## ပထမဆုံး Zap program

`hello.zp` ဖန်တီးပါ။

```zap
fn greet(name: text) -> text:
    return "Hello, " + name

say greet("Zap")
```

```bash
zap hello.zp
# သို့မဟုတ်
zap run hello.zp
```

## AI-Native Developer Documentation နှင့် Language Guide

| လိုအပ်ချက် | စတင်ဖတ်ရန် |
|---|---|
| Install မှ Advanced အထိ လေ့လာရန် | [မြန်မာ Language Guide](docs/LEARN_ZAP_MM.md) · [English Language Guide](docs/LEARN_ZAP_EN.md) |
| Searchable syntax reference | [မြန်မာ syntax](docs/SYNTAX_GUIDE.md) · [English syntax](docs/SYNTAX_GUIDE_EN.md) |
| Normative language behavior | [မြန်မာ specification](docs/LANGUAGE_SPEC_MM.md) · [English specification](docs/LANGUAGE_SPEC_EN.md) |
| Standard library | [မြန်မာ index](docs/STDLIB_INDEX_MM.md) · [English index](docs/STDLIB_INDEX_EN.md) |
| Package/lockfile workflow | [မြန်မာ package guide](docs/PACKAGE.md) · [English package guide](docs/PACKAGE_EN.md) |
| Web နှင့် frontend | [မြန်မာ Web guide](docs/ZAP_WEB_NATIVE_MM.md) · [မြန်မာ frontend guide](docs/FRONTEND_INTEGRATION_MM.md) |
| Runtime၊ memory၊ async | [Runtime state](docs/RUNTIME_STATE_MM.md) · [Memory contract](docs/MEMORY_BUDGET_OBJECT_STORE_MM.md) · [Async boundary](docs/ASYNC_BOUNDARIES_MM.md) |
| Host နှင့် deployment | [Host guide](docs/ZAP_HOST_MM.md) · [Deployment guide](docs/DEPLOYMENT_MM.md) |
| English navigation | [Documentation hub](docs/DOCUMENTATION_NAVIGATION_EN.md) |

## CLI အခြေခံ commands

```bash
zap file.zp                 # source file run
zap new my_app               # user-managed Web project ဖန်တီး
zap check .                  # Zap project directory ကို validate လုပ်ရန်
zap check --json .           # structured diagnostic
zap build --locked .         # reproducible build input စစ်
zap test tests               # Zap test run
zap fmt main.zp              # source format
zap lint main.zp             # style issue ပြ
zap lock                    # canonical lock data ထုတ်
zap install                 # locked dependency validate
zap update                  # manifest ပြောင်းပြီး lock ပြန်ထုတ်
zap web check               # Web configuration validate
zap dev                     # bounded development server စတင်
zap --help                  # command list ပြ
```

## Frontend integration

Plain HTML၊ CSS နှင့် JavaScript သည် production တွင် JavaScript runtime မလိုဘဲ အလုပ်လုပ်နိုင်ပါသည်။

```html
<script type="module" src="/assets/app.js"></script>
```

React၊ Vue၊ Svelte သို့မဟုတ် အခြား frontend project ကို သီးခြား build လုပ်ပြီး output ကို `public/` ထဲ copy လုပ်နိုင်ပါသည်။ Deployment အချိန်တွင် Zap သည် ထွက်လာသော file များကို serve လုပ်ပြီး npm/Node.js မလိုပါ။

## Implemented နှင့် deferred scope

လက်ရှိ stable direction တွင် `.zp` language core၊ native CLI၊ manifest/lockfile၊ typed check၊ modules၊ classes၊ Result/Option၊ JSON၊ tests၊ formatter/linter၊ structured diagnostics၊ LSP foundation၊ user-managed Web scaffold၊ bounded native Web serving နှင့် SQLite-first migration contract များ ပါဝင်ပါသည်။

### Bootstrap နှင့် self-hosting အခြေအနေ

Zap သည် **B4 candidate** အဆင့်တွင်ပင် ရှိနေပါသည်။ `bootstrap/` အောက်ရှိ Zap lexer/parser/type-checker/typed-IR အလုပ်များသည် **provisional နှင့် corpus-limited** သာဖြစ်ပြီး fixture အချို့အတွက် differential evidence ပေးခြင်းသာ ဖြစ်ပါသည်။ Complete semantics အတွက် Rust native implementation က reference owner အဖြစ် ဆက်ရှိသည်။ B2 function fixture များသည် annotated function တစ်ခု၊ return propagation၊ compatible numeric call နှင့် stable incompatible-call diagnostic တို့ကိုသာ cover လုပ်ပြီး general self-hosted compiler ဖြစ်ကြောင်း မသက်သေပြပါ။ Step 5 အရ Zap-owned frontend slice များကို C backend အပေါ် ထပ်ဖြည့်ထားသည် — tokenizer slice (`bootstrap/b4/seed_frontend.zp`)၊ expression-parser slice (`bootstrap/b4/seed_parser.zp`၊ 341 lines) နှင့် statement-parsing/lowering slice (`bootstrap/b4/seed_lowering.zp`၊ 549 lines၊ 2026-12-09 အရ structure-gate fixture 49 ခု)။ C backend ရှိ builtin-call manifest သည် `list_concat` အပါအဝင် 31/31 ပြည့်ပြီ။

Repository တွင် extensive B4 verification infrastructure ရှိပါသည်။ 19-row Schema v2 acceptance manifest၊ executable C backend fixtures၊ Linux/Windows/macOS CI matrix နှင့် emitted-C/stdout hash aggregation၊ full acceptance matrix gate၊ artifact manifest gate နှင့် evidence collection များ ပါဝင်ပါသည်။ 2026-12-09 အရ (master `b82ae19d`) နောက်ဆုံး ပြီးသွားသော CI run ၂ ခု — [48281985678](https://github.com/hidecard/zap/actions/runs/48281985678) နှင့် [48287857702](https://github.com/hidecard/zap/actions/runs/48287857702) — သည် 11/11 job လုံး green ဖြစ်ပါသည်။ အစောပိုင်း Rust-quality `run_zap()` smoke failure များ (C3 MRO gate path၊ break/payload stderr ခွဲခြားခြင်း)၊ step-6 parity blocker (opcode count 65 → 66၊ `list_concat` နောက်) နှင့် RustSec audit (`serde_json` 1.0.157၊ `url` 2.5.9) တို့ကို ပြင်ပြီးနောက် ရလာသော အဖြေဖြစ်သည်။ B4 သည် **not-certified** အဖြစ် ဆက်ရှိပါသည် — production seed transition၊ general-purpose Zap VM / runner-capable seed နှင့် certified Rust-free seed provenance တို့ ကျန်နေသေးသောကြောင့် CI green ဖြစ်ခြင်းကို self-hosting သို့မဟုတ် production-ready ဟု မယူဆရပါ။ Boundary နှင့် next steps များကို `docs/SEED_PRODUCTION_PLAN.md`၊ `docs/B4_CONTRACT_REVISION_V2_EN.md` နှင့် `bootstrap/evidence/b4/certification_evidence.md` တွင် မှတ်တမ်းတင်ထားပါသည်။

Complete ORM၊ provider-neutral production migration platform၊ user-defined trait syntax၊ production async I/O reactor၊ cross-file semantic rename၊ template compiler နှင့် hidden app registry တို့ကို complete ဟု မဆိုထားသေးပါ။


## Development နှင့် AI-Agent Contribution Workflow

Zap runtime ကို Rust ဖြင့် တည်ဆောက်ထားပါသည်။ Source မှ build လုပ်ရန် `rust-toolchain.toml` တွင် သတ်မှတ်ထားသော toolchain ကို install ပြီး—

```bash
cargo test --manifest-path native/Cargo.toml --all-targets
cargo build --release --manifest-path native/Cargo.toml
```

Local validation မစတင်မီ `make doctor` ကို run လုပ်၍ environment prerequisite မရှိခြင်းနှင့် test failure ကို ခွဲခြားပါ။ ထို့နောက် Documentation၊ Web scaffold၊ release-version၊ VS Code asset နှင့် LSP parity validation များကို [မြန်မာ documentation hub](docs/DOCUMENTATION_NAVIGATION_MM.md) တွင် ဖော်ပြထားသည့်အတိုင်း run ပါ။ Repository တွင် `master` သည် integrated baseline ဖြစ်ပြီး stale merged branch များကို ၎င်းတို့၏ပြောင်းလဲမှုများ `master` ထဲရောက်ပြီးမှသာ prune လုပ်ပါသည်။ Active review branch များကို pull request အခြေအနေအတိုင်း ဆက်လက်ထိန်းသိမ်းပါသည်။ Branch merge သို့မဟုတ် delete မလုပ်မီ [branch hygiene နှင့် merge မှတ်တမ်း](docs/BRANCH_HYGIENE_MM.md) ကို ကြည့်ရှုပါ။

## Release provenance

လက်ရှိ source baseline သည် v2.11.18 ဖြစ်သည်။ [Canonical current-status page](docs/CURRENT_STATUS_MM.md) တွင် လက်ရှိ B0 boundary နှင့် နောက်ဆုံး publish လုပ်ထားသော release ၏ signed provenance fields များကို မှတ်တမ်းတင်ထားပါသည်။ v2.3.0၊ v2.2.7 နှင့် အစောပိုင်း release record များကို [GitHub Releases](https://github.com/hidecard/zap/releases) နှင့် bilingual `CHANGELOG` file များတွင် ဆက်လက်ကြည့်ရှုနိုင်ပါသည်။ Release artifact များကို version consistency၊ native test၊ cross-platform build၊ security check၊ documentation check နှင့် installer verification များ pass ပြီးမှသာ publish လုပ်ပါသည်။

## License

Zap ကို [MIT License](LICENSE) အောက်တွင် ဖြန့်ချိထားပါသည်။
