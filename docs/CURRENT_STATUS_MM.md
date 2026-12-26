# Zepa လက်ရှိအခြေအနေ

**အခြေအနေ label:** active
**နောက်ဆုံး release:** [v2.13.0](https://github.com/hidecard/zepa/releases/tag/v2.13.0) (2026-12-26 publish, tag master `f18556d`; CI #1285 15 pass / 0 fail / macOS runner cancelled ၁ / B4 skipped ၂ — full green မဟုတ်; ယခင် [v2.12.0](https://github.com/hidecard/zepa/releases/tag/v2.12.0) သည် Zepa အမည်ဖြင့် ပထမဆုံး release ဖြစ်သည် (`zepa` binary; အဟောင်း `zap.toml`/`ZAP_*` fallback)။ B4 acceptance-contract certification ကို Zepa အမည်ဖြင့် 2026-12-25 ပြန်ရပြီး (full-evidence CI #1231, 20/20, master `32e80f9`)။ Shipped CLI သည် Rust reference ဖြစ်သည် (`self_hosted=false`)။ ယခင် v2.11.19 သည် Zap အမည်ဖြင့် (2026-12-20; macOS x64 archive မပါ)။
**လက်ရှိ release line:** v2.13.0
**Bootstrap stage:** B4 certified (acceptance-contract scope; Rust က reference owner ဆက်ရှိ)
**နောက်ဆုံး update:** 2026-12-26 (master `f18556d`, v2.13.0 ထွက်ပြီး; package registry live — test/json/log/sqlite/jwt 0.1.0 (v2.13.0 binary ဖြင့် သုံးနိုင်; env/datetime/csv/http/markdown ပြင်ပြီး registry push ကျန်); B4 ကို Zepa အမည်ဖြင့် 2026-12-25 ပြန်ရပြီး, full-evidence CI #1231 20/20 on `32e80f9`)

> Zepa သည် Rust reference/native implementation ဖြစ်သည်။ `bootstrap/` အောက်ရှိ Zepa lexer၊ parser၊ type-checker နှင့် typed-IR အလုပ်များသည် provisional၊ corpus-limited ဖြစ်ဆဲဖြစ်သည်။ B4 အလုပ်များတွင် numeric/generic collection၊ string၊ option/error၊ locals၊ function frame နှင့် closure capture runtime/lowering slice များကို Zepa-owned အဖြစ် တိုးချဲ့ထားပါသည်။ `driver_compile_c_source()` လမ်းကြောင်းအသစ်သည် typed-IR promote၊ lower၊ validate နှင့် C emit ကို Zepa-owned backend ဖြင့် တိုက်ရိုက်လုပ်ဆောင်ပြီး သီးသန့် CI gate ပါဝင်လာပါသည်။ B4 ကို **acceptance-contract scope အတွင်း ယခင် certified** — re-earned under the Zepa name 2026-12-25 (full-evidence CI #1231, 20/20, master `32e80f9`) ရရှိခဲ့သည် (အောက်ပါ "B4 status" ကြည့်ပါ) — genuine seed evidence သည် Linux၊ Windows၊ macOS သုံးခုလုံးတွင် CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324) ၌ အောင်မြင်ခဲ့သည်။ Full production compiler ownership သည် ထို scope အပြင် ဆက်လက်မပြီးသေးဘဲ Rust က reference owner ဆက်ရှိသည်။

## Package registry နှင့် community (2026-12-26)

- **Registry live:** static index [https://zepalang-dev.github.io/zepa-packages/index.json](https://zepalang-dev.github.io/zepa-packages/index.json)
  (repo [ZepaLang-Dev/zepa-packages](https://github.com/ZepaLang-Dev/zepa-packages)၊
  head `f0cc351`၊ Pages main/root၊ validate workflow #1 green; templates index
  တွင် `zepa new` template ၄ ခု `hello`/`cli`/`api`/`library` ပါသည်)။
- **Official package ပထမဆုံး 0.1.0:** `test` (assertion helper + case runner)၊
  `json` (safe decode, dotted path lookup, merge, pretty print)၊ `log` (leveled
  structured logging, text + JSON lines) — permission မရှိ၊ dependency မရှိ၊
  SHA-256 checksum ပါ `.pkg` artifact၊ `zepa >=2.12.0`။
- **Signing ကျန်သေး:** index သည် checksum-verified သာ ဖြစ်သည်။ Maintainer
  `index.json.asc` signing မပြီးသေးသောကြောင့် signature verification ဟု မဆိုပါ။
- **CLI command v2.13.0 တွင် ပါပြီး:** `zepa search`/`info`/`add`
  (resolve + lock + install, permission prompt)/`remove`/`clean`/
  `publish --dry-run` နှင့် `.pkg` extraction၊ import resolution တို့
  **v2.13.0 (2026-12-26) တွင် ပါပြီး ဖြစ်သည်။** Resolver backtracking နှင့်
  `ZEPA_OFFLINE` parsing fix (`ff1aaa2`) လည်း v2.13.0 တွင် ပါပြီး။
- **Typed IR (next-14, v2.13.0 တွင် ပါ):** reference typed-IR `inferred_type` သည်
  homogeneous `list<T>`/`map<text,T>` (heterogeneous ဆို `list<any>`/
  `map<text,any>`)၊ ရှေ့ declaration၊ function return type၊ indexing၊
  conditional (`option<T>` အပါအဝင်) နှင့် bool-only `and`/`or` တို့ကို
  resolve လုပ်သည်။ Assignment တွင်လည်း `inferred_type` ပါသည်။ Owned
  `inferred_type_for` သည် name/call ကို `number` ဟု မယူတော့ဘဲ unknown
  ပြန်ပြီး map entry အားလုံးကို စစ်သည်။ Nested-block node နှင့်
  member/await inference ကျန်သေးသည်။
- **try/except runtime error (v2.13.0 တွင် ပါ):** `try` သည် runtime/builtin
  error (ဥပမာ invalid JSON တွင် `from_json`၊ division by zero၊ assert fail)
  ကိုလည်း ဖမ်းပြီး message text ကို bind လုပ်သည်။ အရင်က `raise` သာ
  ဖမ်းနိုင်သဖြင့် json package ၏ `json_is_valid`/`json_decode_or` ပျက်ခဲ့သည်။
  Internal error နှင့် resource-limit ကုန်ဆုံးမှုကတော့ ဆက် propagate ဖြစ်သည်။
  Seed-VM parity က follow-up ဖြစ်သည်။
- **Community:** good-first issue #37–#46 body ပြင်ပြီး၊ batch အသစ်
  #49–#58 ဖွင့်ပြီး (docs/examples/tests/MM translation)၊ roadmap update ကို
  [Discussion #28](https://github.com/hidecard/zepa/discussions/28) တွင် တင်ထားသည်။

## သက်သေပြပြီးအခြေအနေ (2026-12-20)

လက်ရှိအဓိကထားသည်မှာ language ကိုယ်တိုင်ဖြစ်ပြီး Web framework ကို language/bootstrap အလုပ် ပိုမိုတိုးတက်လာသည်အထိ ခဏဖယ်ထားပါသည်။ နောက်ဆုံး publish လုပ်ထားသော release သည် **v2.12.0** (Zepa အမည်ဖြင့် ပထမဆုံး၊ tag `b7cca68`; B4 certification ကို ယခင် Zap အမည်ဖြင့် ရရှိခဲ့ပြီး Zepa re-earned (CI #1231, 20/20) ) ဖြစ်သည်။ Native binary asset ၁၈ ခု publish ပြီးပြီ (Linux x86_64, macOS ARM64, Windows x86_64 archive + SHA-256 checksum, detached signature, manifest, signed provenance; macOS x64 archive မပါ)။ ယခင် v2.11.19 သည် Zap အမည်ဖြင့် `5420fce` တွင် tag လုပ်ထားသည်။ Clean-machine Linux verification 2026-12-24 အောင်မြင်ခဲ့သည်။

- **VM —** Zepa-owned VM coverage **opcode 66/66 + builtin 31/31**၊ CI တွင် သက်သေပြပြီးဖြစ်သည်။
- **Seed lowering gate —** CI တွင် **fixture 1,263 ခု** run ပါသည်။
- **Runner r1–r3 —** single-file run၊ import inlining နှင့် guest `argv` တို့ ဝင်ပြီးဖြစ်သည်။
- **General-purpose seed s1–s3 —** `seed_main` entry နှင့် ၎င်း၏ exit surface တို့ ဝင်ပြီးဖြစ်သည်။
- **Seed frontend —** f1 `try`/`except`၊ f2 `break`/`continue` နှင့် f3 field/method access တို့ land ပြီးဖြစ်သည်။ f3 guard fix (`306ad5c3`) သည် CI run [49934258199](https://github.com/hidecard/zepa/actions/runs/49934258199) ကို အောင်မြင်ခဲ့သည် (Sonar cancelled မှလွဲ၍ job အားလုံး success)။ f4 (class definition) သည် stale-host-while-condition guard fix (`fd6e6e20`) နောက် CI green ဖြင့် land ပြီးဖြစ်သည်။ f5 (import/export statement lowering နှင့် nested-fn closure) သည် parse-shape fix (`22c0729a`) နောက် CI green ဖြင့် land ပြီးဖြစ်သည် (CI run [50053465353](https://github.com/hidecard/zepa/actions/runs/50053465353)၊ seed lowering fixture 1,263 နှင့် VM opcode coverage အပါအဝင် Rust quality checks success)။
- **B4 certified:** genuine Zepa-produced-seed three-platform evidence သည် CI run 50457457324 ၌ အောင်မြင်ပြီး; `certification_ready=true` သည် Zepa-produced seed များအတွက်သာ ဖြစ်သည်။ `stdlib_catalog` update သည် go-ahead စောင့်ဆဲ ဖြစ်သည်။

## လက်ရှိ bootstrap ownership

| အပိုင်း | လက်ရှိအခြေအနေ | ကျန်တာ |
|---------|-----------------|---------|
| Parser | Partial / candidate | Full grammar ownership |
| Type inference | Partial | Arbitrary program အတွက် complete flow-sensitive inference |
| Generics | Partial | Full language-level semantics |
| Collections | Partial | Arbitrary heterogeneous collection + full integration |
| Diagnostics | Partial | Reference error matrix အပြည့် parity |
| Typed-IR | Partial | Arbitrary blocks / nested loops / complete integration |
| Package/Build | Partial | Actual compiler artifact production + ownership transfer |
| VM | Opcode 66/66 + builtin 31/31 CI-proven (2026-12-17) | Arbitrary compiler-generated bytecode / full production ownership |
| Platform seed | General-purpose seed s1–s3 (`seed_main`, exit surface) ဝင်ပြီး၊ genuine Zepa-seed evidence မသက်သေပြရသေး | Genuine Zepa-produced-seed three-platform evidence (rewired CI upload ကျန်) |
| B4 Self-hosting | **Certified (acceptance-contract scope)** | B4 contract ထက်ကျော်သော production ownership ကျန်သေး; Rust က reference owner ဆက်ရှိ |

## Release နှင့် provenance

နောက်ဆုံး publish လုပ်ထားသော release သည် v2.11.19 (B4 certified၊ အထက်ပါ disclosed retarget နောက် `5420fce` တွင် tag၊ native asset publish ပြီးပြီ) ဖြစ်သည်။ v2.11.12 tag ကို macOS ARM64 release workflow မအောင်မြင်ပြီးနောက် ထိန်းသိမ်းထားသော်လည်း public v2.11.12 release မထုတ်ဝေခဲ့ပါ။ ၎င်း၏ tag နှင့် workflow record များသည် immutable incident evidence ဖြစ်သည်။ v2.11.13 ကို source validation၊ native platform job သုံးခု၊ Publish၊ checksum/manifest/provenance check နှင့် isolated-keyring signature verification များ အောင်မြင်ပြီးမှသာ publish လုပ်ခဲ့သည်။ v2.11.14 ကိုလည်း source၊ Linux x86_64၊ macOS ARM64၊ Windows x86_64၊ Publish၊ checksum/manifest/provenance နှင့် isolated-keyring signature check များ အောင်မြင်ပြီးမှသာ publish လုပ်ခဲ့သည်။ v2.11.15 ၏ immutable-tag release workflow တွင် macOS target-native response race တစ်ကြိမ် ဖြစ်ပွားခဲ့သော်လည်း tag ကို မရွှေ့ဘဲ failed macOS job ကို safely rerun လုပ်ပြီး source validation၊ native platform job သုံးခု၊ Publish၊ checksum/manifest/provenance နှင့် isolated-keyring signature check များ အောင်မြင်ပြီးနောက် publish လုပ်ခဲ့သည်။ v2.11.18 ကို exact preflight၊ source validation၊ native platform job သုံးခု၊ Publish၊ checksum/manifest/provenance နှင့် isolated-keyring signature check များ အောင်မြင်ပြီးနောက် publish လုပ်ခဲ့သည်။ နောက် release သည် tag အသစ်ကိုသာ အသုံးပြုရမည်၊ ယခင် tag များကို rewrite မလုပ်ရ (တစ်ခုတည်းသော disclosed exception: အထက်ပါ v2.11.19 retarget၊ binary asset မရှိသေးခင်)။ Publish လုပ်ထားသော release တစ်ခုစီတွင် versioned manifest၊ aggregate checksum၊ detached signature နှင့် signed provenance asset ပါဝင်သည်။

Versioned provenance asset သည် release identity အတွက် canonical machine-readable record ဖြစ်သည်။ ၎င်းတွင် source URI၊ tag/ref၊ source commit၊ workflow run ID၊ reproducible manifest နှင့် checksum၊ signing metadata နှင့် SHA-256 digest/size ပါသော artifact subjects များကို မှတ်တမ်းတင်သည်။ Release verifier သည် downloaded archive နှင့် signature များနှင့်အတူ ဤ record ကို စစ်ဆေးသည်။

## CI release-version validator hardening (P0 follow-up)

`scripts/validate_release_version.sh` validator ကို harden လုပ်ထားပါသည်။
- `read_cargo_version` သည် sed match မလုပ်မီ trailing CR ကို `tr -d '\r'` ဖြင့် ဖယ်ရှားသည်။ ၎င်းသည် `core.autocrlf=true` Windows checkout တွင် `native/Cargo.toml` ၏ version ကို မှန်ကန်စွာ ထုတ်ယူနိုင်စေသည်။
- `read_lock_version` တွင် per-line `sub(/\\r$/, "")` ထည့်ထားပြီး lockfile CRLF ending ဖြစ်နေသောအခါ awk `name = "zepa-native"` match နှင့် `version = ` extract အလုပ်လုပ်စေသည်။ CI သည် Linux တွင် LF ဖြင့် run သောကြောင့် CI ကိုယ်တိုင် မထိခိုက်ခဲ့ပါ။
- `read_cli_version` သည် `ZEPA_CLI_BINARY` executable ဟုတ်မှသာ invoke လုပ်ပြီး cargo PATH guard + `|| true` fallback ပါသည်။ Binary သို့မဟုတ် toolchain မရှိပါက recorded `<missing>` row ဖြင့် exit 1 ပြန်ပြီး cascade fail မဖြစ်တော့ပါ။
- Native CLI binary မရှိပါက validator သည် helpful build instructions ပေးသည်: `cargo build --release --manifest-path native/Cargo.toml`, `mkdir -p bin`, နှင့် `cp native/target/release/zepa bin/zepa` (platform-specific commands)။

`scripts/test_validate_release_version.sh` တွင် CRLF regression block ထပ်ထည့်ထားပါသည်။ ၎င်းသည် CRLF-ending copy of `native/Cargo.lock` ကို generate လုပ်ပြီး awk block ကို run ကာ result သည် current Cargo version နှင့် ညီမျှကြောင်း assert လုပ်ပါသည်။ Old awk block (no CR strip) ဖြင့် result empty ဖြစ်ပြီး၊ hardened block ဖြင့် current version ကို ပြန်ပေးသည်။

CI artifact uploads အားလုံး `if-no-files-found: warn` သို့ ပြောင်းပြီးဖြစ်သည့်အတွက် evidence file မရှိခြင်းသည် gate ကို cascade fail မဖြစ်စေတော့ပါ။

`scripts/bootstrap/assert_clean_repo_root.sh` CI assertion အသစ်သည် TODO.md ၏ "temporary file cleanup via trap + CI assertion" P0 follow-up ကို ပိတ်သည်။ ၎င်းသည် bootstrap verifier အစုအလေးတစ်ခုကို success path နှင့် forced-failure path နှစ်မျိုးလုံးဖြင့် run ပြီး EXIT ပြီနောက် `$ROOT_DIR` scratch artifact ကျန်ရှိနေပါက nonzero ဖြင့် fail လုပ်သည်။ Primary subset သည် EXIT trap မပြည့်စုံသော script ၃ ခု (`verify_b1_lexer.sh`၊ `verify_b1_general_parser.sh`၊ `verify_b1_token_native_indentation.sh`) ကို အဓိက ဖုံးအုပ်သည်။ Secondary subset သည် `run_zepa()` helper သုံး refactor လုပ်ထားသော B1/B3/B4 verifier များကို end-to-end စစ်ဆေးသဖြင့် commit မလုပ်မီ in-flight portability refactor ကို cleanup-safe အဖြစ် ဆက်ထိန်းထားသည်။ Gate ကို `make test` ထဲသို `bootstrap-clean-repo-test` အဖြစ် ချိတ်ဆက်ထားသည်။ Gate သည် before/after repo-root snapshot diff ကို အသုံးပြုသဖြင့် `zepa lsp` သည် workspace root တွင် ကိုယ်ပိုင် `.zepa-*.zp` files များကို ဖန်တီးနေသော developer environment များတွင် correct ဖြစ်နေဆဲဖြစ်သည် — ၎င်း files များကို baseline တွင် ဖမ်းယူပြီး ignore လုပ်ကာ ဤ gate run မှ မိတ်ဆက်သော files များကိုသာ flag လုပ်သည်။ `scripts/bootstrap/verify_b1_lexer.sh`၊ `verify_b1_general_parser.sh` နှင့် `verify_b1_token_native_indentation.sh` တို့ကို success/abnormal exit path နှစ်မျိုးလုံးတွင် `$ROOT_DIR` `mktemp` scratch file ကို cleanup လုပ်ရန် harden လုပ်ထားသည်။

`scripts/test_validate_release_version.sh` တွင် binary-lag regression block ထည့်ထားသည်။ `ZEPA_CLI_BINARY` က `native/Cargo.toml` ထက် အဟောင်းဆန်သော version ကို report လုပ်ပါက validator သည် `zepa --version` row တွင် FAIL ကို report လုပ်ပြီး exit 1 ဖြင့် ထွက်ရမည် (binary match ဖြစ်ပါက PASS ဆက်ရှိရမည်)။ Committed `bin/zepa` သည် Cargo source version ထက် lag ဖြစ်နေသော failure mode ကို ပိတ်သည်။

`scripts/bootstrap/run_zap_refactor_smoke.sh` gate သည် `run_zepa()` portability refactor ၁၅၀ script ကို 3 phase (bash -n parse check၊ end-to-end smoke run per-script 60s timeout၊ before/after repo-root diff) ဖြင့် စစ်ဆေးပြီး `make test` ထဲသို `bootstrap-refactor-smoke-test` အဖြစ် ချိတ်ဆက်ထားသည်။ Before/after diff သည် script-induced leaks နှင့် pre-existing scratch files ကို ခွဲခြားသည်။ Open editor buffer များကို analyze လုပ်ခြင်း၏ side-effect အဖြစ် running `zepa lsp` သည် workspace root တွင် `.zepa-*.zp` files များကို ဖန်တီးနေကြောင်း တွေ့ရှိခဲ့ပြီး ထိုအချက်က before/after snapshot design ကို ဖြစ်ပေါ်စေခဲ့သည်။ Gate အသစ် နှစ်ခုလုံးကို `.github/workflows/ci.yml` ထဲသို ချိတ်ဆက်ထားသဖြင့် push နှင့် PR တိုင်းတွင် `scripts/test_validate_release_version.sh` နှင့်အတူ run လုပ်ပြီး in-flight `run_zepa()` portability refactor အတွက် cleanup-safety evidence ကို local သာမက CI အဆင့်တွင်ပါ ပေးစွမ်းသည်။

## P0 release gates ပြီးစီးခြင်း

P0 release gates အားလုံး ပြီးစီးပြီးဖြစ်သည်:
- **P0.1 Native CLI release gate**: Binary မရှိပါက helpful build instructions ပါသော enhanced version validation နှင့် CI workflow တွင် successful integration။
- **P0.2 Cross-platform release verification**: Linux x86_64၊ macOS ARM64 နှင့် Windows x86_64 အတွက် complete cross-platform builds နှင့် comprehensive release verification scripts။
- **P0.3 Runtime/security regression gates**: Filesystem race boundary၊ DNS-to-connection pinning နှင့် dependency license checking အတွက် focused regression tests အသစ်များထည့်ထားပြီး release preflight တွင် integrate လုပ်ထားသည်။

## P1 language platform ပြီးစီးခြင်း

P1 language platform tasks အားလုံး ပြီးစီးပြီးဖြစ်သည်:
- **P1.1 Install နှင့် onboarding**: ပလက်ဖောင်း installation guides၊ end-to-end tutorial၊ comprehensive language reference နှင့် example projects ၁၀ ခု။
- **P1.2 Standard library baseline**: Public API policy၊ compatibility policy နှင့် major modules အားလုံးအတွက် stable APIs ဖြင့် comprehensive documentation နှင့် tests။
- **P1.3 Tooling**: CLI commands အားလုံးအတွက် stable contracts (`zepa fmt`၊ `zepa test`၊ `zepa check`၊ `zepa doc`)၊ hover၊ diagnostics၊ document symbols နှင့် signature help ပါသော complete LSP support၊ deterministic formatter နှင့် comprehensive error messages။
- **P1 Package ecosystem**: Complete package manifest schema၊ semantic version range support၊ lockfile format၊ package management workflows အားလုံး၊ registry API implementation နှင့် offline build support။

## လက်ရှိ implementation အခြေအနေ

| နယ်ပယ် | အခြေအနေ label | လက်ရှိ boundary |
|---|---|---|
| Native compiler/runtime | active | Complete semantics နှင့် supported release target များအတွက် Rust သည် reference owner ဖြစ်နေဆဲ။ |
| B0 artifacts | completed | Canonical token၊ AST၊ diagnostic၊ metadata၊ VM နှင့် platform-seed fixture များ reproducible ဖြစ်သည်။ |
| B1 lexer/parser candidates | provisional | Candidate output သည် owned corpus အပေါ်သာ စစ်ဆေးထားပြီး Rust pipeline ကို မအစားထိုးပါ။ |
| B2 type-checker candidate | provisional | Selected declaration၊ conditional၊ function၊ call၊ bounded list-element diagnostic၊ paired nested-list index slice၊ bounded text-key map-element slice၊ bounded direct-`is_some` branch-local option-narrowing slice၊ bounded direct-`is_some` loop-body/loop-boundary restoration slice နှင့် bounded direct `is_option_none` else-body slice၊ bounded direct bool-literal annotation slice၊ bounded direct none-literal annotation slice၊ bounded exact `[1, 2]` list-literal annotation slice နှင့် published v2.11.15 release တွင် bounded exact `{"score": 7}` map-literal annotation slice ပါဝင်ပြီး published v2.11.16 release တွင် bounded exact direct `some(1)` option-constructor annotation slice ပါဝင်သည်။ v2.11.18 preparation တွင် exact numeric addition၊ text addition၊ boolean logic၊ comparison၊ result construction၊ list arithmetic နှင့် map arithmetic အတွက် A2 expression matrix ကို ထည့်ထားသည်။ လက်ရှိ A3 checkpoint တွင် Rust-backed generic `identity<T>`/`same<T>` declaration slice၊ AST metadata၊ multiple-parameter substitution၊ structural `option<T>` နှင့် `result<T>` wrapper substitution၊ generic arity diagnostic၊ inferred identity call၊ conflict diagnostic၊ runtime substitution check၊ exact malformed generic-header rejection case များနှင့် bounded structural `list<T>` wrapper pair၊ nesting-aware signature splitting ပါသော bounded structural `map<K,V>` wrapper pair နှင့် bounded cross-module exported-generic signature pair၊ explicit generic-call deferred probe၊ generic class/alias deferred probe များနှင့် bounded generic identity typed-IR metadata slice တစ်ခု၊ Rust-reference generic-function LSP hover metadata slice တစ်ခု၊ Rust-reference generic document-symbol detail slice တစ်ခုနှင့် bounded Rust-reference generic signature-help metadata slice တစ်ခုကို ထည့်ထားသည်။ |
| Typed-IR candidate | provisional | ရှိပြီးသား annotated declaration slice နှင့် exact generic `identity<T>` metadata slice တစ်ခုကိုသာ cover လုပ်ပြီး Rust သည် reference emitter အဖြစ် ဆက်ရှိသည်။ |
| Malformed-source safety | regression-gated | Invalid-source corpus အသေးတစ်ခုသည် panic သို့မဟုတ် unchecked-unwrap signature မပါဘဲ nonzero ဖြင့် fail ရမည်။ ဤသည်မှာ safety regression gate ဖြစ်ပြီး compiler ownership evidence မဟုတ်ပါ။ |
| B3 package/build foundations | reference-only | Offline/deterministic foundation check များသည် compiler ownership ကို Zepa သို့ မလွှဲပြောင်းပါ။ |
| B4 self-hosting | certified (acceptance-contract scope) | Genuine Zepa-seed evidence platform သုံးခုလုံး အောင်ပြီး 2026-12-19 (CI run 50457457324); contract ထက်ကျော်သော production ownership နှင့် `stdlib_catalog` ကျန်သေး |

Map-literal inference က entry အားလုံးကို ရေတွက်ပါတယ် (heterogeneous map က `map<text,any>`; `{}` ပဲ context value type ယူနိုင်ပါတယ်)၊ nested-map indexing က value type အပြည့်ကို ထိန်းပါတယ်။

## နောက် bounded work

v2.11.8 release တွင် text literal ဖြင့် index လုပ်သော bounded `map<text,number>` element နှင့် paired incompatible assignment ကို B2 evidence corpus ထဲသို့ ထည့်ထားသည်။ v2.11.9 release တွင် indented `if` body တစ်ခုအတွင်း tracked `option<number>` ကို direct `is_some` guard ဖြင့် narrowing လုပ်သည့် bounded case နှင့် paired incompatible payload assignment ကို ထည့်ထားသည်။ v2.11.10 release တွင် branch-hygiene audit၊ safe no-merge ဆုံးဖြတ်ချက်နှင့် superseded `fix/json-cycle-guard` history ကို ရည်ရွယ်ချက်ရှိရှိ ထိန်းသိမ်းထားမှုကို မှတ်တမ်းတင်ထားသည်။ v2.11.11 release တွင် tracked `option<number>` အတွက် bounded direct `is_some` loop-body case ကို ပြီးစီးစေပြီး loop ပြီးနောက် မူလ wrapper type ပြန်လည်ရရှိကြောင်း paired incompatible assignment ဖြင့် စစ်ဆေးထားသည်။ v2.11.12 tag attempt တွင် tracked `option<number>` အတွက် သီးခြား evidence ပါသော direct `is_option_none` else-body case တစ်ခုကိုသာ ထည့်ထားပြီး indented else body တစ်ခုနှင့် paired acceptance/rejection fixture များအတွက် ကန့်သတ်ထားသည်။ သို့သော် macOS ARM64 target-native web-server test မအောင်မြင်သဖြင့် public release မထုတ်ဝေခဲ့ပါ။ v2.11.13 corrective release တွင် အဆိုပါ bounded evidence နှင့် cross-platform test-harness fix ကို ပြီးစီးစေပြီး native release workflow နှင့် public artifact verification များ အောင်မြင်ခဲ့သည်။ Publish လုပ်ပြီးသော v2.11.14 release တွင် သီးခြား direct annotation case သုံးခုကို evidence အဖြစ် မှတ်တမ်းတင်ထားသည်။ direct `true`/`false` literal ကို `bool` သို့ assign လုပ်ပါက လက်ခံပြီး direct numeric literal ကို `bool` သို့ assign လုပ်ပါက reject လုပ်သည်။ direct `none` literal ကို `none` သို့ assign လုပ်ပါက လက်ခံပြီး direct boolean literal ကို `none` သို့ assign လုပ်ပါက reject လုပ်သည်။ exact `[1, 2]` literal ကို `list<number>` အဖြစ် လက်ခံပြီး ထို literal ကို `text` သို့ assign လုပ်ပါက reject လုပ်သည်။ Pair တစ်ခုစီတွင် stable candidate diagnostic အသုံးပြုထားသော်လည်း ၎င်းတို့သည် သက်ဆိုင်ရာ owned corpus shape များအတွင်းတွင်သာ ကန့်သတ်ထားသည်။ published v2.11.15 release တွင် exact `{"score": 7}` ကို `map<text,number>` အဖြစ် လက်ခံပြီး `text` သို့ assign လုပ်ပါက stable candidate diagnostic ဖြင့် reject လုပ်သည့် သီးခြား map-literal annotation case တစ်ခု ထည့်ထားသည်။ Native test harness သည် socket EOF ကို စောင့်မည့်အစား declared `Content-Length` အတိုင်း HTTP response ကို ဖတ်ရန် harden လုပ်ထားပြီး လက်ရှိ master-only follow-up တွင် macOS target များ၌ exact transient `400`/`zepa-1` first response တစ်ခုသာ retry လုပ်သည်။ ဤပြင်ဆင်ချက်များသည် test determinism ကိုသာ ပြင်ဆင်ခြင်းဖြစ်ကာ network သို့မဟုတ် compiler ownership ကို Zepa သို့ မလွှဲပြောင်းပါ။ published v2.11.16 release တွင် exact `some(1)` ကို `option<number>` အဖြစ် လက်ခံပြီး `text` သို့ assign လုပ်ပါက stable candidate diagnostic ဖြင့် reject လုပ်သည့် သီးခြား option-constructor case တစ်ခု ထည့်ထားသည်။ v2.11.18 preparation line တွင် Rust-confirmed incompatible pair များသာပါသော A2 exact-expression matrix (list/map arithmetic အပါအဝင်) ကို ထည့်ထားပြီး ဤ slice များကို generalize မလုပ်ဘဲ နောက်ထပ် သီးခြား B0-safe increment များကိုသာ ဆက်ရွေးချယ်ရမည်။ ဤအရာများသည် corpus-limited B0-safe increment များသာဖြစ်ပြီး broader basic-type၊ collection inference နှင့် general type-checker ownership များကို deferred ထားသည်။ ဤသည်မှာ ရှိပြီးသား corpus-limited slice များကို generalize လုပ်ခြင်း မဟုတ်ပါ။ B2 inference နှင့် diagnostic coverage ကို သီးခြား fixture evidence များဖြင့် ဆက်လက်ချဲ့ထွင်ရမည်။ Malformed-source no-panic behavior ကို regression-gated အဖြစ် ဆက်လက်ထိန်းသိမ်းမည်ဖြစ်ပြီး candidate typed-IR ထုတ်လုပ်မှုကိုလည်း ထို owned analysis တစ်ခုတည်းမှသာ တိုးချဲ့မည်။ လက်ရှိ A3 parser checkpoint တွင် empty၊ duplicate နှင့် invalid lowercase generic parameter များအတွက် exact Rust-backed rejection နှင့် bounded accepted/rejected `list<T>` နှင့် `map<K,V>` wrapper pair များ၊ bounded cross-module exported-generic signature pair၊ Rust-reference-only nested `option<list<T>>` substitution probe၊ Rust-reference-only generic declaration scope probe များ၊ explicit `identity<number>(1)` deferred probe နှင့် generic class/alias deferred probe များနှင့် bounded generic identity typed-IR metadata parity၊ bounded generic-function LSP hover metadata၊ bounded generic document-symbol detail metadata နှင့် bounded inferred generic signature-help metadata ကိုလည်း မှတ်တမ်းတင်ထားပြီး broader malformed-header parsing၊ imported-body checking၊ explicit-call syntax၊ class/alias expansion နှင့် broader collection substitution ကို deferred ထားသည်။ Nested option/list နှင့် declaration-scope probe များသည် reference-only ဖြစ်ပြီး provisional candidate က mirror မလုပ်သေးပါ။ Broader generic declaration၊ constraint၊ explicit generic call argument၊ generic class/alias၊ nested map၊ deeper nested inference၊ compound guard၊ loop mutation၊ reassignment invalidation၊ arbitrary program parsing၊ package/build ownership၊ VM ownership နှင့် platform-seed self-hosting များသည် သက်ဆိုင်ရာ acceptance criteria များ မပြည့်မချင်း deferred အဖြစ် ဆက်ရှိသည်။ ဤ bounded A3 slice သည် A3 gate ကို မပိတ်သေးပါ။

## Developer environment

Local validation မစတင်မီ `make doctor` ကို run ပါ။ ၎င်းသည် Cargo၊ Rust၊ rustup၊ Python၊ cargo-audit၊ pinned toolchain၊ host target နှင့် သတ်မှတ်ထားသော `ZEPA_BIN` သို့မဟုတ် built runtime ကို သီးခြားစီ report လုပ်ပေးသည်။ Normal mode တွင် environment မပြည့်စုံပါက report သာလုပ်ပြီး tests fail ဖြစ်သည်ဟု မဆိုပါ။ Prerequisite အားလုံးမရှိလျှင် `bash scripts/doctor.sh --strict` ကို အသုံးပြုနိုင်သည်။

## Status policy

ဤစာမျက်နှာသည် current-status index ဖြစ်သည်။ Historical release notes နှင့် changelog များသည် immutable record များဖြစ်ပြီး လက်ရှိ implementation claim အဖြစ် မဖတ်ရ။ Behavior change တစ်ခုစီတွင် သက်ဆိုင်ရာ English/Burmese contract၊ fixture၊ ownership record၊ validation gate နှင့် release documentation များကို တစ်ပြိုင်တည်း update လုပ်ရမည်။

## Compiler maturity phase (2026-12-20 မှစ၍)

B4 certification သည် bootstrap acceptance contract ကို ပိတ်ပေးသော်လည်း Zepa ကို Rust မလိုသော production language ဖြစ်စေသည်မဟုတ်ပါ။ Shipped CLI သည် Rust reference ပင် ဖြစ်ဆဲ (`self_hosted=false`) ဖြစ်ပြီး parser၊ type inference၊ typed IR နှင့် diagnostics တို့သည် partial/corpus-limited ဖြစ်ဆဲဖြစ်သည်။ Zepa သည် feature expansion မှ **compiler maturity phase** သို့ အောက်ပါအစီအစဉ်အတိုင်း ရွှေ့သည်:

- Diagnostics parity: embedded parser/lexer `at L:C` span များသည် CLI JSON/LSP line/column အဖြစ် ပေါ်လာပြီ (1:1 မဟုတ်)၊ lexer failure များ `SyntaxError`/`ZEPA-SYNTAX-001` classify လုပ်ပြီး parity gate က missing bracket၊ unterminated string၊ invalid integer၊ return mismatch၊ call arity ကို cover လုပ်သည်။
- Type inference (next-12): parameter များ call checking scope ထဲရောက်ပြီ၊ unary/comparison return infer လုပ်သည်၊ map literal entry အားလုံးမှ infer (`{}` context type ယူ)၊ nested map index type အပြည့်ဖတ်ပြီး `is_some(m) or flag` unsound narrowing ပိတ်ပြီး။
- Generic method + named argument (next-17): class registration က method type parameter များကို ထိန်းပြီး method binder က generic function ကဲ့သို့ substitute လုပ်သည် (အရင်က generic method call တိုင်း runtime fail); `export`/visibility/`async` header များ static checker မြင်ရပြီး named argument များ parameter name ဖြင့် bind လုပ်သည် (reorder generic call substitution တူ၊ default skip ရ၊ unknown/duplicate/positional-after-named/missing-required runtime wording တူ)။
- Guest builtins: crypto `sha256`/`hmac_sha256`/`hmac_sha256_base64url`/`base64url_encode`/`base64url_decode`/`constant_time_equals` (JWT HS256 အဆင်သင့်) နှင့် SQLite `db_open`/`db_exec`/`db_query`/`db_close` (capability-gated၊ workspace-confined၊ bound parameter၊ authorizer+caps၊ browser build fail-closed) — `sqlite`/`jwt` package unblock ဖြစ်ပြီ။ `stdlib_catalog` entry များ Smith go-ahead စောင့်ဆဲ။
- **P0 — Compiler correctness:** arbitrary-program parser completeness၊ complete type inference (generic semantics အပါအဝင်)၊ general typed-IR production၊ Rust reference နှင့် diagnostic parity။
  - Owned-parser nesting parity (next-11): 64-level cap သည် `bootstrap/b1/parser.zp` တွင် block (indentation) နှင့် generic type-annotation (`list<...>`) nesting ကိုပါ ဖုံးအုပ်ပြီး canonical `parse_general` entry point သည် nesting diagnostic ကို bypass မလုပ်တော့ဘဲ run သည်။ Message များသည် Rust reference နှင့် ကိုက်ညီသည် (`block nesting too deep`, `type annotation nesting too deep`)။ Expression-chain length နှင့် direct sequence/token entry point များ deferred ကျန်ရှိသည်။
  - Parser arbitrary completeness (next-15): Rust reference သည် `elif` chain များကို parse လုပ်နိုင်ပြီ (nested `if` အဖြစ် desugar, branch 256 cap, owned parser node shape နှင့် ကိုက်ညီ)။ Bare reserved keyword (`say`, `import`, `let` စသည်) နှင့် malformed unquoted import path (`import 123`) များသည် `check`-valid undefined name မဟုတ်တော့ဘဲ syntax diagnostic ဖြစ်သည်။ Postfix chain cap သည် binary chain ကဲ့သို့ link 256 အတိအကျ လက်ခံသည်။ Owned parser တွင် flat operator/postfix chain နှင့် `elif` run ကို `nesting_diagnostic` ၌ 256 cap လုပ်ပြီး comment-line filtering ကို source line တိုင်း recurse မလုပ်တော့ဘဲ iterative လုပ်ထားသည်။ Direct sequence/token entry point များ deferred ကျန်ရှိသည်။
  - Owned-parser delimiter diagnostics (next-16): `delimiter_diagnostics` stack-based ဖြစ်ပြီး mismatched pair (`([)]`, `{"a": [1}]`) နှင့် unclosed brace များ silent accept မဟုတ်ဘဲ diagnostic ဖြစ်သည်။ Span များသည် hard-coded 1:6/1:4 အစား Rust reference ကဲ့သို့ expression-relative ဖြစ်ပြီး unmatched closer များသည် `expected expression, got RBracket/RBrace/RParen` ဟု report လုပ်သည်။ Gate: `scripts/bootstrap/verify_b1_delimiter_diagnostics.sh` (CI မချိတ်ရသေး)။
  - CI #1283 B0-B2 fix: owned parser သည် `async fn` header (`is_async: true`, name မှန်) နှင့် `await` expression (kind `await`) ကို Rust reference AST နှင့် ကိုက်ညီစွာ parse လုပ်နိုင်ပြီ (ယခင် name `nc fn main`, `is_async: false`)။ Delimiter EOF span သည် trailing-newline EOF token အစား last real token end ကို သုံးသဖြင့် `missing_closing_bracket` က `expected ']' at 1:6` ပြန်ဖြစ်ပြီး B1 parser candidate gate pass ဖြစ်သည်။
  - CI #1284 B0-B2 fix: Python parser host (`host/zepa-parser-host/parser.py`) သည် owned parser နှင့် ကိုက်ညီပြီ — `await` expression ကို kind `await` အဖြစ် parse လုပ်ပြီး delimiter diagnostics သည် stack-based နှင့် expression-relative span (`expected ')' at 2:17`/`1:5`/`2:9`) ဖြစ်သည်။ B1 no-Rust proof gate 74/0 (1 skip) pass ဖြစ်သည်။
- **P1 — Runtime/package reliability:** opcode coverage အပြင် VM semantic completeness၊ package/build ownership၊ reproducible compiler build၊ v2.11.19 native release asset များ ဖြည့်ခြင်း။
- **P2 — AI-native interface နှင့် stdlib:** versioned machine-readable diagnostics (`zepa check --json` schema)၊ project inspection၊ audit log ပါသော permission-aware agent tool များ၊ `stdlib_catalog` သည် ၎င်း၏ go-ahead၊ test plan နှင့် compatibility requirement များ ပြီးမှသာ။
- **P3 — Real-world validation နှင့် community:** Zepa ဖြင့် တည်ဆောက်သော CLI/database/Web application များ၊ ထို့နောက် adoption အလုပ်။ Language အလုပ် ပိုတိုးတက်လာသည်အထိ Web framework ကို ခဏဖယ်ထားသည်။

## Open pull request audit (2026-12-20)

- **PR #20** (Typed IR candidate semantics၊ head `37336bd`၊ 2026-09-10) နှင့် **PR #21** (B4-FULL-018၊ head `7004556`၊ 2026-09-16) တို့သည် B4 certification နှင့် လက်ရှိ `master` ထက် စောပါသည်။ ၎င်းတို့၏ merge base နှင့် diff များသည် ယနေ့ tree နှင့် ယှဉ်လျှင် ကြီးမားပြီး deletion များကာ ၎င်းတို့ဖော်ပြသော B4/typed-IR အခြေအနေကို `master` ပေါ်တွင် supersede လုပ်ပြီးဖြစ်သည်။ အကြံပြုချက်: **ဒီအတိုင်း merge မလုပ်ပါနှင့်**၊ owner အတည်ပြုပြီးနောက် superseded အဖြစ် ပိတ်ပြီး လိုအပ်ဆဲ slice ရှိပါက လက်ရှိ `master` ပေါ်တွင် သီးခြား evidence ပါသော increment အသစ်အဖြစ် ပြန်ထုတ်ပါ။

**SDKs live (v0.2.0, 2026-12-24):** `npm install @zepalang/sdk` · `pip install zepa-sdk` · `cargo add zepa-sdk` · `go get github.com/ZepaLang-Dev/zepa-sdk-go@v0.2.0`. Announcement: https://github.com/hidecard/zepa/discussions/36

### B4 status (single canonical statement)

- **Certified:** B4 acceptance contract ကို ယခင် **Zap** အမည်ဖြင့် 2026-12-19 တွင် certified ရရှိပြီး (master `687b11e3`, CI run [50457457324](https://github.com/hidecard/zepa/actions/runs/50457457324)) — genuine seed evidence Linux, Windows, macOS — 2026-12-25 တွင် **Zepa** အမည်ဖြင့် ပြန်ရပြီး (master `32e80f9`, full-evidence CI #1231, 20/20).
- **Re-earned (Zepa):** 2026-12-22 Zepa အမည်ပြောင်းပြီးနောက် 2026-12-25 တွင် master `32e80f9` ပေါ် full-evidence CI #1231 သည် **20/20 job အောင် — 0 failed / 0 cancelled / 0 skipped** — B4 Platform Evidence Linux (2h59m), Windows (4h14m), macOS (3h37m) နှင့် cross-platform comparison အပါအဝင် အောင်မြင်သဖြင့် တူညီသော acceptance-contract scope အတွင်း Zepa အမည်ဖြင့် B4 certified ဟု ဆိုပါသည်။ Fast-tier CI pass သက်သက် (B4 job skipped) သည် B4 proof မဟုတ်သေးပါ။
- **Boundary:** certification သည် B4 acceptance contract ကိုသာဆိုလိုပြီး production Zepa-only ownership မဟုတ်ပါ။ Shipped CLI သည် Rust reference ဆက်ဖြစ်သည် (`self_hosted=false`); v2.12.0 tag သည် `b7cca68` ဖြစ်သည်။
