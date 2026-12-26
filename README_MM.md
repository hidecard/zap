# Zepa — AI-Native Programming Language

![Zepa AI-Native Programming Language banner](assets/branding/zap-banner.png)

[![CI](https://github.com/hidecard/zepa/actions/workflows/ci.yml/badge.svg)](https://github.com/hidecard/zepa/actions/workflows/ci.yml) [![Release](https://img.shields.io/github/v/release/hidecard/zepa)](https://github.com/hidecard/zepa/releases/latest) [![License](https://img.shields.io/github/license/hidecard/zepa)](LICENSE) [![Docs](https://img.shields.io/badge/docs-EN%20%2F%20MM-blue)](https://zepalang-dev.github.io/Zepa-Docs/) [![Studio](https://img.shields.io/badge/try-Zepa%20Studio-purple)](https://zepalang-dev.github.io/zepa-studio/) [![npm](https://img.shields.io/npm/v/%40zepalang%2Fsdk?label=%40zepalang%2Fsdk)](https://www.npmjs.com/package/@zepalang/sdk) [![PyPI](https://img.shields.io/pypi/v/zepa-sdk)](https://pypi.org/project/zepa-sdk/) [![crates.io](https://img.shields.io/crates/v/zepa-sdk)](https://crates.io/crates/zepa-sdk) [![VS Code](https://img.shields.io/visual-studio-marketplace/v/ArkarYan.zaplang-support)](https://marketplace.visualstudio.com/items?itemName=ArkarYan.zaplang-support) **Community:** [Contributors](docs/CONTRIBUTORS.md) · [Roadmap](docs/ROADMAP.md)





**ဘာသာစကားရွေးချယ်ရန်:** [English README](README.md) · [မြန်မာ README](README_MM.md) · [မြန်မာ Documentation hub](docs/DOCUMENTATION_NAVIGATION_MM.md) · [Zepa Language Guide](docs/LEARN_ZEPA_MM.md) · [Rust independence အသေးစိတ် TODO](docs/RUST_INDEPENDENCE_ROADMAP_MM.md)

> **Zepa** သည် `.zp` source file၊ indentation-based block၊ optional type check၊ explicit module၊ structured error နှင့် standalone native runtime ပါဝင်သော **AI-Native general-purpose programming language** ဖြစ်ပါသည်။ လူနှင့် AI agent နှစ်မျိုးလုံးက project ကို စစ်ဆေး၊ build၊ test၊ debug နှင့် maintain လုပ်နိုင်ရန် tools နှင့် project contract များကို ရည်ရွယ်တည်ဆောက်ထားပါသည်။

Zepa သည် native executable အဖြစ် ဖြန့်ချိထားသောကြောင့် install ပြီးနောက် application runtime အတွက် Python၊ Node.js၊ Java သို့မဟုတ် Rust ထပ်မလိုပါ။ HTML၊ CSS၊ plain JavaScript သို့မဟုတ် React၊ Vue၊ Svelte စသည့် frontend tool များ၏ build output ကို project `public/` directory ထဲ ထည့်ပြီး Zepa ဖြင့် serve လုပ်နိုင်ပါသည်။

> **Renamed:** Zepa was formerly called Zap. The `.zp` extension is unchanged; legacy `zap.toml`/`zap.lock`, `ZAP_*` environment variables, and other pre-rename names are still read as fallbacks. See the changelog for details.

## AI-Native Programming Language — လက်ရှိ Release

| အချက် | အခြေအနေ |
|---|---|
| လက်ရှိ release line | `v2.12.0` |
| Source file | `.zp`၊ အများအားဖြင့် `main.zp` |
| Project manifest | `zepa.toml` |
| Lockfile | `zepa.lock` |
| Runtime | Standalone native executable |
| Platforms | Linux x86_64၊ Windows x86_64၊ macOS ARM64 |
| Bootstrap stage | **B4 certified (acceptance-contract scope, အရင် Zap အမည်ဖြင့် ရရှိထားခြင်း)** — genuine seed evidence သည် Linux, Windows, macOS သုံးခုလုံးတွင် CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324) ၌ အောင်မြင်ခဲ့ပြီး; rename နောက် evidence ကို CI တွင် ပြန်လည်ရယူနေဆဲဖြစ်ကာ post-rename full run အောင်မြင်မှသာ certified ဟု ဆိုမည်; complete semantics အတွက် Rust က reference owner အဖြစ် ဆက်ရှိသည် (`self_hosted=false`) |
| Reference implementation | Complete semantics အတွက် Rust native CLI/runtime က reference owner အဖြစ် ဆက်ရှိသည် |
| License | MIT |
| Repository | [github.com/hidecard/zepa](https://github.com/hidecard/zepa) |
| Releases | [GitHub Releases](https://github.com/hidecard/zepa/releases) |
| လက်ရှိအခြေအနေ | [Canonical current-status page](docs/CURRENT_STATUS_MM.md) |

## AI-Native Programming Language ကို Install လုပ်ခြင်း

Zepa ၏ AI-native roadmap သည် Phase 0 B4 self-hosting/certification ကို အရင်ဆုံးပြီးစီးစေပြီး၊ ထို့နောက် language/runtime reliability၊ developer experience၊ machine-readable AI interface၊ permission-aware agent tools၊ real-world application၊ provider-neutral AI contract နှင့် community/adoption အဆင့်များသို့ ဆက်သွားမည်ဖြစ်သည်။ လက်ရှိ B4 သည် မပြီးစီးသေးသောကြောင့် scaffold သို့မဟုတ် bounded backend slice ကို production-ready ဟု မယူဆရပါ။ အသေးစိတ်ကို [Roadmap](docs/ROADMAP_EN.md)၊ [TODO](TODO.md) နှင့် [လက်ရှိအခြေအနေ](docs/CURRENT_STATUS_MM.md) တွင် ကြည့်နိုင်ပါသည်။

> **v2.12.0 အမည်မှတ်ချက်:** v2.12.0 သည် **Zepa** အမည်ဖြင့် ပထမဆုံး release ဖြစ်သည် (`zepa-2.12.0-…` archive၊ `zepa` executable)။ ယခင် release v2.11.19 ကို အရင် **Zap** အမည်ဖြင့် publish လုပ်ထားသည် (`zap-2.11.19-…` / `zap`)။ အဟောင်း `zap.toml`/`ZAP_*` ကို fallback အဖြစ် ဆက်ဖတ်နိုင်သည်။ VS Code extension မှာ **ZepaLang for VS Code 0.1.1** ဖြစ်သည် (extension ID မပြောင်း)။

သင့် operating system နှင့် CPU architecture ကိုက်ညီသော archive ကို [v2.12.0 release page](https://github.com/hidecard/zepa/releases/tag/v2.12.0) မှ download လုပ်ပြီး checksum/signature verify လုပ်ကာ extract လုပ်ပါ။ Linux x86_64, macOS ARM64, Windows x86_64 အတွက် native archive များ SHA-256 checksum, detached signature, manifest, signed provenance နှင့် publish ပြီးပြီ။ v2.12.0 တွင် macOS x64 archive မပါ — Intel Mac သုံးသူများ source မှ build လုပ်ပါ (အောက်ပါ Development)။

### Linux

```bash
tar -xzf zepa-2.12.0-linux-x86_64.tar.gz
cd zepa
bash install.sh
zepa --version
```

### macOS ARM64

```bash
tar -xzf zepa-2.12.0-macos-arm64.tar.gz
cd zepa
chmod +x install.sh
./install.sh
zepa --version
```

### Windows

မျှော်မှန်းထားသော archive သည် `zepa-2.12.0-windows-x86_64.zip` ဖြစ်ပါသည်။

```bat
cd C:\Zepa
install_windows.bat
zepa.exe --version
```

Administrator access မရှိပါက executable ကို user-owned directory ထဲတွင်ထားပြီး ထို directory ကို `PATH` ထဲထည့်နိုင်ပါသည်။ Platform-specific installation အပြည့်အစုံအတွက် [မြန်မာ Language Guide](docs/LEARN_ZEPA_MM.md) ကို ဖတ်ပါ။

## Command တစ်ကြောင်းဖြင့် project ဆောက်ခြင်း

Zepa တွင် Django-style `startapp` command နှင့် hidden app registry မရှိပါ။ Project တစ်ခုလုံးကို command တစ်ကြောင်းဖြင့် စတင်ဖန်တီးပြီး နောက်ပိုင်း file/module များကို User ကိုယ်တိုင် manage လုပ်နိုင်ပါသည်။

```bash
zepa new my_app
cd my_app
zepa check
zepa build --locked
zepa test tests
zepa dev
```

Generator က အောက်ပါ structure ကို ထုတ်ပေးပါသည်။

```text
my_app/
├── zepa.toml
├── zepa.lock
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

## ပထမဆုံး Zepa program

`hello.zp` ဖန်တီးပါ။

```zepa
fn greet(name: text) -> text:
    return "Hello, " + name

say greet("Zepa")
```

```bash
zepa hello.zp
# သို့မဟုတ်
zepa run hello.zp
```

## AI-Native Developer Documentation နှင့် Language Guide

| လိုအပ်ချက် | စတင်ဖတ်ရန် |
|---|---|
| Install မှ Advanced အထိ လေ့လာရန် | [မြန်မာ Language Guide](docs/LEARN_ZEPA_MM.md) · [English Language Guide](docs/LEARN_ZEPA_EN.md) |
| Searchable syntax reference | [မြန်မာ syntax](docs/SYNTAX_GUIDE.md) · [English syntax](docs/SYNTAX_GUIDE_EN.md) |
| Normative language behavior | [မြန်မာ specification](docs/LANGUAGE_SPEC_MM.md) · [English specification](docs/LANGUAGE_SPEC_EN.md) |
| Standard library | [မြန်မာ index](docs/STDLIB_INDEX_MM.md) · [English index](docs/STDLIB_INDEX_EN.md) |
| Package/lockfile workflow | [မြန်မာ package guide](docs/PACKAGE.md) · [English package guide](docs/PACKAGE_EN.md) |
| မေးလေ့ရှိသောမေးခွန်းများ (`.zp`၊ `self_hosted=false`၊ B4) | [မြန်မာ FAQ](docs/FAQ_MM.md) · [English FAQ](docs/FAQ_EN.md) |
| Web နှင့် frontend | [မြန်မာ Web guide](docs/ZEPA_WEB_NATIVE_MM.md) · [မြန်မာ frontend guide](docs/FRONTEND_INTEGRATION_MM.md) |
| Runtime၊ memory၊ async | [Runtime state](docs/RUNTIME_STATE_MM.md) · [Memory contract](docs/MEMORY_BUDGET_OBJECT_STORE_MM.md) · [Async boundary](docs/ASYNC_BOUNDARIES_MM.md) |
| Host နှင့် deployment | [Host guide](docs/ZEPA_HOST_MM.md) · [Deployment guide](docs/DEPLOYMENT_MM.md) |
| English navigation | [Documentation hub](docs/DOCUMENTATION_NAVIGATION_EN.md) |

## CLI အခြေခံ commands

```bash
zepa file.zp                 # source file run
zepa new my_app               # user-managed Web project ဖန်တီး
zepa check .                  # Zepa project directory ကို validate လုပ်ရန်
zepa check --json .           # structured diagnostic
zepa build --locked .         # reproducible build input စစ်
zepa test tests               # Zepa test run
zepa fmt main.zp              # source format
zepa lint main.zp             # style issue ပြ
zepa lock                    # canonical lock data ထုတ်
zepa install                 # locked dependency validate
zepa update                  # manifest ပြောင်းပြီး lock ပြန်ထုတ်
zepa web check               # Web configuration validate
zepa dev                     # bounded development server စတင်
zepa --help                  # command list ပြ
```

## Frontend integration

Plain HTML၊ CSS နှင့် JavaScript သည် production တွင် JavaScript runtime မလိုဘဲ အလုပ်လုပ်နိုင်ပါသည်။

```html
<script type="module" src="/assets/app.js"></script>
```

React၊ Vue၊ Svelte သို့မဟုတ် အခြား frontend project ကို သီးခြား build လုပ်ပြီး output ကို `public/` ထဲ copy လုပ်နိုင်ပါသည်။ Deployment အချိန်တွင် Zepa သည် ထွက်လာသော file များကို serve လုပ်ပြီး npm/Node.js မလိုပါ။

## Implemented နှင့် deferred scope

လက်ရှိ stable direction တွင် `.zp` language core၊ native CLI၊ manifest/lockfile၊ typed check၊ modules၊ classes၊ Result/Option၊ JSON၊ tests၊ formatter/linter၊ structured diagnostics၊ LSP foundation၊ user-managed Web scaffold၊ bounded native Web serving နှင့် SQLite-first migration contract များ ပါဝင်ပါသည်။

### Bootstrap နှင့် self-hosting အခြေအနေ

B4 acceptance contract ကို ယခင် Zap အမည်ဖြင့် **certified** ရရှိခဲ့ပါသည် (အောက်ပါ "B4 status" ကြည့်ပါ) — genuine seed evidence သည် platform သုံးခုလုံးတွင် CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324) (head `687b11e3`) ၌ အောင်မြင်ခဲ့ပြီး validation parity, Rust-free contract, artifact manifest, full acceptance matrix, three-stage self-hosting, second-stage rebuild, clean environment, byte determinism တို့ ပါဝင်သည်။ Complete semantics အတွက် Rust native implementation က reference owner အဖြစ် ဆက်ရှိပြီး certification သည် shipped Rust CLI Zepa-owned ဖြစ်သည်ဟု မဆိုလိုပါ။

**သက်သေပြပြီးအခြေအနေ (2026-12-17၊ master `22c0729a`) —**

- Zepa-owned VM coverage သည် **opcode 66/66 + builtin 31/31** ဖြစ်ပြီး CI တွင် သက်သေပြပြီးဖြစ်သည်။ Seed lowering gate သည် CI တွင် **fixture 1,263 ခု** run ပါသည်။
- Runner slice r1–r3 များ ဝင်ပြီးဖြစ်သည် — single-file run၊ import inlining နှင့် guest `argv` တို့ ဖြစ်သည်။
- General-purpose seed slice s1–s3 များ ဝင်ပြီးဖြစ်သည် — `seed_main` entry နှင့် ၎င်း၏ exit surface တို့ ဖြစ်သည်။
- Seed frontend slice များ — f1 `try`/`except`၊ f2 `break`/`continue` နှင့် f3 field/method access တို့ land ပြီးဖြစ်သည်။ f3 guard fix (`306ad5c3`) သည် CI run [49934258199](https://github.com/hidecard/zepa/actions/runs/49934258199) ကို အောင်မြင်ခဲ့သည် (Sonar cancelled ဖြစ်သည်မှလွဲ၍ job အားလုံး success)။ f4 (class definition) သည် stale-host-while-condition guard fix (`fd6e6e20`) နောက် CI green ဖြင့် land ပြီးဖြစ်ကာ f5 (import/export statement lowering နှင့် nested-fn closure) သည် parse-shape fix (`22c0729a`) နောက် CI green ဖြင့် land ပြီးဖြစ်သည် (CI run [50053465353](https://github.com/hidecard/zepa/actions/runs/50053465353)၊ seed lowering fixture 1,263 နှင့် VM opcode coverage အပါအဝင် Rust quality checks success)။
- **B4 certified:** genuine Zepa-produced seed (cargo Rust seed မဟုတ်) သည် Linux x86_64, Windows x86_64, macOS ARM64 တို့တွင် evidence chain အပြည့် အောင်မြင်ပြီး; `certification_ready=true` နှင့် `rust_free_provenance=true` သည် Zepa-produced seed များအတွက်သာ ဖြစ်ပြီး cargo-built seed များမှာ `false` ဆက်ဖြစ်သည်။ `stdlib_catalog` update သည် သီးခြား go-ahead စောင့်ဆဲ ဖြစ်သည်။

B4 certification သည် acceptance contract နှင့် evidence chain အတွက်သာ ဖြစ်ပြီး shipped Rust CLI Zepa-owned ဖြစ်ခြင်း သို့မဟုတ် production Zepa-only ဖြစ်ခြင်းကို မဆိုလိုပါ။

Complete ORM၊ provider-neutral production migration platform၊ user-defined trait syntax၊ production async I/O reactor၊ cross-file semantic rename၊ template compiler နှင့် hidden app registry တို့ကို complete ဟု မဆိုထားသေးပါ။


### B4 status (single canonical statement)

- **Certified (Zap era):** B4 acceptance contract ကို ယခင် **Zap** အမည်ဖြင့် 2026-12-19 တွင် certified ရရှိခဲ့သည် (master `687b11e3`, CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324)) — genuine seed evidence သည် Linux, Windows, macOS သုံးခုလုံးတွင် ထို contract scope အတွင်း အောင်မြင်ခဲ့သည်။
- **Re-earned (Zepa):** 2026-12-22 Zepa အမည်ပြောင်းပြီးနောက် 2026-12-25 တွင် master `32e80f9` ပေါ် full-evidence CI #1231 သည် **20/20 job အောင် — 0 failed / 0 cancelled / 0 skipped** — B4 Platform Evidence Linux (2h59m)၊ Windows (4h14m)၊ macOS (3h37m) နှင့် cross-platform comparison အပါအဝင် အောင်မြင်သဖြင့် တူညီသော acceptance-contract scope အတွင်း Zepa အမည်ဖြင့် B4 certified ဟု ဆိုပါသည်။ Fast-tier CI pass သက်သက် (B4 job skipped) သည် B4 proof မဟုတ်သေးပါ။
- **Boundary:** certification သည် B4 acceptance contract ကိုသာဆိုလိုပြီး production Zepa-only ownership မဟုတ်ပါ။ Shipped CLI သည် Rust reference ဆက်ဖြစ်သည် (`self_hosted=false`); v2.12.0 tag သည် `b7cca68` ဖြစ်သည်။

## Development နှင့် AI-Agent Contribution Workflow

Zepa runtime ကို Rust ဖြင့် တည်ဆောက်ထားပါသည်။ Source မှ build လုပ်ရန် `rust-toolchain.toml` တွင် သတ်မှတ်ထားသော toolchain ကို install ပြီး—

```bash
cargo test --manifest-path native/Cargo.toml --all-targets
cargo build --release --manifest-path native/Cargo.toml
```

Repository ထဲရှိ hello example များကို run ပြီး မျှော်မှန်းထားသော output နှင့် ကိုက်ညီကြောင်း စစ်ဆေးရန်—

```bash
cargo test --locked --manifest-path native/Cargo.toml --test examples
```

Local validation မစတင်မီ `make doctor` ကို run လုပ်၍ environment prerequisite မရှိခြင်းနှင့် test failure ကို ခွဲခြားပါ။ ထို့နောက် Documentation၊ Web scaffold၊ release-version၊ VS Code asset နှင့် LSP parity validation များကို [မြန်မာ documentation hub](docs/DOCUMENTATION_NAVIGATION_MM.md) တွင် ဖော်ပြထားသည့်အတိုင်း run ပါ။ Repository တွင် `master` သည် integrated baseline ဖြစ်ပြီး stale merged branch များကို ၎င်းတို့၏ပြောင်းလဲမှုများ `master` ထဲရောက်ပြီးမှသာ prune လုပ်ပါသည်။ Active review branch များကို pull request အခြေအနေအတိုင်း ဆက်လက်ထိန်းသိမ်းပါသည်။ Branch merge သို့မဟုတ် delete မလုပ်မီ [branch hygiene နှင့် merge မှတ်တမ်း](docs/BRANCH_HYGIENE_MM.md) ကို ကြည့်ရှုပါ။

## Contributing (ပါဝင်ကူညီရန်)

[CONTRIBUTING.md](CONTRIBUTING.md)၊ [Code of Conduct](CODE_OF_CONDUCT.md) နှင့် [SUPPORT.md](SUPPORT.md) မှ စတင်ပါ။ မေးခွန်း/အကြံများကို [Discussions](https://github.com/hidecard/zepa/discussions) တွင် တင်ပါ; စတင်လုပ်နိုင်သော task များကို [`good first issue`](https://github.com/hidecard/zepa/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) label တပ်ထားသည်။ Security report များအတွက် [SECURITY.md](SECURITY.md) ကို လိုက်နာပါ — public issue မတင်ပါနှင့်။

## Release provenance

လက်ရှိ source baseline သည် v2.12.0 ဖြစ်သည်။ [Canonical current-status page](docs/CURRENT_STATUS_MM.md) တွင် လက်ရှိ B0 boundary နှင့် နောက်ဆုံး publish လုပ်ထားသော release ၏ signed provenance fields များကို မှတ်တမ်းတင်ထားပါသည်။ v2.3.0၊ v2.2.7 နှင့် အစောပိုင်း release record များကို [GitHub Releases](https://github.com/hidecard/zepa/releases) နှင့် bilingual `CHANGELOG` file များတွင် ဆက်လက်ကြည့်ရှုနိုင်ပါသည်။ Release artifact များကို version consistency၊ native test၊ cross-platform build၊ security check၊ documentation check နှင့် installer verification များ pass ပြီးမှသာ publish လုပ်ပါသည်။

Zepa သည် ယခု **compiler maturity phase** တွင်ရှိသည်: P0 parser completeness၊ complete type inference၊ general typed-IR production နှင့် diagnostic parity၊ ထို့နောက် P1 runtime/package reliability နှင့် reproducible build၊ P2 machine-readable AI interface နှင့် stdlib၊ P3 real-world validation နှင့် community။

## License

Zepa ကို [MIT License](LICENSE) အောက်တွင် ဖြန့်ချိထားပါသည်။

## SDK များ (v0.2.0, live)

Official SDK များသည် `zepa` CLI ကို wrap လုပ်ထားသည် (Zepa v2.12.0 ကို အရင် install လုပ်ပါ; SDK ထဲတွင် binary မပါပါ):

| Language | Install | Registry |
| --- | --- | --- |
| JavaScript / TypeScript | `npm install @zepalang/sdk` | [npm](https://www.npmjs.com/package/@zepalang/sdk) |
| Python | `pip install zepa-sdk` | [PyPI](https://pypi.org/project/zepa-sdk/) |
| Rust | `cargo add zepa-sdk` | [crates.io](https://crates.io/crates/zepa-sdk) |
| Go | `go get github.com/ZepaLang-Dev/zepa-sdk-go@v0.2.0` | [GitHub](https://github.com/ZepaLang-Dev/zepa-sdk-go/releases/tag/v0.2.0) |

Announcement: [Zepa v2.12.0 released](https://github.com/hidecard/zepa/discussions/36) · [B4 full green under the Zepa name](https://github.com/hidecard/zepa/discussions/47)။ Honest status: shipped CLI သည် Rust reference ပင် ဖြစ်သည် (`self_hosted=false`); B4 acceptance-contract certification ကို အရင် Zap အမည်ဖြင့် ရရှိခဲ့ပြီး Zepa အမည်ဖြင့် full-evidence CI #1231 (20/20, master `32e80f9`, 2026-12-25) တွင် ပြန်ရပြီးဖြစ်သည်။

## Package registry (live, 2026-12-26)

Static package registry live ဖြစ်ပြီ: [index](https://zepalang-dev.github.io/zepa-packages/index.json) ·
[repo](https://github.com/ZepaLang-Dev/zepa-packages) ·
[templates index](https://zepalang-dev.github.io/zepa-packages/templates/index.json)
(`zepa new` template ၄ ခု: `hello`, `cli`, `api`, `library`)။

Official package ပထမဆုံး ၃ ခု၊ အားလုံး **0.1.0**၊ permission မရှိ၊
dependency မရှိ၊ SHA-256 checksum ပါသော `.pkg` artifact များ
(validate workflow green):

| Package | လုပ်ဆောင်ချက် |
|---|---|
| `test` | Zepa test များအတွက် assertion helper နှင့် case runner |
| `json` | JSON helper: safe decode, dotted path lookup, merge, pretty print |
| `log` | Text နှင့် JSON line structured logging၊ permission မရှိ |

Honest status: index သည် checksum-verified ဖြစ်သည်။ Maintainer signing
(`index.json.asc`) ကျန်သေးသောကြောင့် signature verification ဟု မဆိုသေးပါ။
CLI package command များ (`zepa search` / `info` / `add` resolve + lock +
install + permission prompt / `remove` / `clean` / `publish --dry-run`၊
`.pkg` extraction နှင့် import resolution အပါအဝင်) ကို batch အဖြစ်
ပြင်ဆင်ထားသော်လည်း **released v2.12.0 binary တွင် မပါသေးပါ** — land ပြီး
release မထွက်မချင်း registry ကို ကြည့်နိုင်သော်လည်း v2.12.0 ဖြင့်
`zepa add json` မရသေးပါ။ Good-first issue
[#37–#46](https://github.com/hidecard/zepa/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)
နှင့် batch အသစ် [#49–#58](https://github.com/hidecard/zepa/issues/49)
contributor များအတွက် ဖွင့်ထားပြီး roadmap update ကို
[Discussion #28](https://github.com/hidecard/zepa/discussions/28) တွင် ကြည့်နိုင်ပါသည်။

Mega-batch 2 (master တင်ပြီးမှ): type-inference fix များ၊ diagnostics parity (CLI JSON/LSP တွင် `at L:C` အစစ်)၊ guest crypto (`sha256`၊ `hmac_sha256`၊ `base64url_*`၊ `constant_time_equals`) + SQLite (`db_open`/`db_exec`/`db_query`/`db_close`၊ capability-gated၊ workspace-confined) builtin များ။ Local verify: cargo test 402 passed၊ clippy clean။ Released v2.12.0 တွင် မပါသေး။
