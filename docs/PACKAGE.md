# Zepa Package Manifest

**Verified baseline:** Zepa v2.2.3
**ရည်ရွယ်ချက်:** Manifest၊ canonical lockfile၊ local dependency၊ registry integrity နှင့် project command များအတွက် package-author reference ဖြစ်သည်။
**လမ်းညွှန်:** [Documentation hub](DOCUMENTATION_NAVIGATION_MM.md) · [လေ့လာရေး guide](LEARN_ZEPA_MM.md) · [Syntax reference](SYNTAX_GUIDE.md) · [Language specification](LANGUAGE_SPEC_MM.md) · [Stdlib reference](STDLIB_INDEX_MM.md) · [Registry/authentication contract](REGISTRY_AUTH_MM.md) · [Deployment boundaries](DEPLOYMENT_MM.md)

Zepa project တစ်ခု၏ root directory တွင် `zepa.toml` ဖိုင်ကို ထားနိုင်သည်။ Native runtime သည် manifest ကို `zepa check` command ဖြင့် validate လုပ်ပြီး main source file ရှိ/မရှိ စစ်ဆေးသည်။

## Minimal manifest

```toml
[package]
name = "hello-app"
version = "0.1.0"
main = "main.zp"
```

`main` မရေးထားပါက `main.zp` ကို default entry file အဖြစ် အသုံးပြုသည်။

## Recommended layout

```text
hello-app/
├── zepa.toml
├── zepa.lock
├── main.zp
├── modules/
│   └── math.zp
└── lib/
    └── text.zp
```

`use "math"` သို့မဟုတ် `use "math.zp"` ကို run လုပ်သောအခါ Zepa သည် main file ၏ directory၊ `modules/` directory နှင့် `lib/` directory များကို အစဉ်လိုက်ရှာသည်။

## Dependencies နှင့် Lockfile

`[dependencies]` section ထဲတွင် package name နှင့် version requirement သို့မဟုတ် local path specification များကို ရေးနိုင်သည်။ Zepa သည် dependency name များကို alphabetic order ဖြင့် စီပြီး byte-for-byte တူညီသော canonical `zepa.lock` ကို generate လုပ်သည်။

```toml
[package]
name = "hello-app"
version = "0.1.0"
main = "main.zp"

[dependencies]
web = "0.3"
json-tools = "1.2"
local-lib = { path = "../local-lib" }
```

Lockfile generate လုပ်ရန်—

```bash
zepa lock
zepa lock path/to/project
```

`zepa.lock` တွင် lockfile version၊ package identity နှင့် sorted dependencies များပါဝင်သည်။ Local path သည် သုံးစွဲသည့် project directory အပေါ်မူတည်၍ resolve လုပ်ပြီး ရည်ညွှန်းသော directory တွင် package `name` နှင့် `version` ပါသော `zepa.toml` ရှိရမည်။ Local dependency များကို lexicographic depth-first order ဖြင့် recursively စစ်ဆေးသောကြောင့် nested local package များအားလုံး မှန်ကန်မှသာ command အောင်မြင်သည်။ Active traversal stack ထဲတွင် canonical package path ထပ်ပေါ်လာပါက `dependency cycle detected: left -> right -> left` ကဲ့သို့ deterministic error ပြန်ပေးသည်။ Lockfile တွင် `local-lib = { path = "../local-lib" }` ပုံစံဖြင့် direct path ကို canonical ရေးသားသည်။ Project နှင့်အတူ lockfile ကို commit တင်ထားသင့်သည်။ Dependency ထည့်/ဖယ်ခြင်း သို့မဟုတ် package version ပြောင်းခြင်း ပြုလုပ်ပြီးတိုင်း `zepa lock` ဖြင့် regenerate လုပ်ပါ။

`zepa check` နှင့် `zepa build` များသည် dependency ရှိသော project များတွင် `zepa.lock` မရှိခြင်း၊ stale ဖြစ်ခြင်း သို့မဟုတ် canonical format မဟုတ်ခြင်းကို error ပြန်ပေးသည်။ `ZEPA_REGISTRY_INDEX` သတ်မှတ်ထားပြီး registry dependency ပါသော project များတွင် `zepa lock` နှင့် `zepa update` သည် lockfile version 2 ကို generate လုပ်သည်။ ထို file တွင် ရွေးချယ်ထားသော registry package တစ်ခုချင်းစီ၏ version၊ source နှင့် SHA-256 checksum များကို deterministic `[resolved]` section အတွင်း မှတ်တမ်းတင်သည်။

```toml
lockfile_version = 2

[package]
name = "hello-app"
version = "0.1.0"

[dependencies]
web = "0.3"

[resolved]
web.version = "0.3.1"
web.source = "file://web.pkg"
web.checksum = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
```

`zepa install` သည် v2 resolved entries များကို exact pins အဖြစ် သတ်မှတ်သည်။ Registry index မှ graph နှင့် lockfile ထဲမှ package name၊ version၊ source၊ checksum များကို နှိုင်းယှဉ်ပြီး cache artifact တစ်ခုချင်းစီကို ပြန်လည် verify လုပ်သည်။ Source၊ version၊ dependency graph သို့မဟုတ် checksum ပြောင်းလဲပါက `zepa update` ကို အသုံးပြုရမည်။ Offline install သည် pinned artifact အားလုံး cache ထဲတွင်ရှိပြီး checksum မှန်ကန်မှသာ အောင်မြင်မည်။ ရှိပြီးသား v1 lockfile များကို compatibility အတွက် ဖတ်နိုင်သေးသည်။ Legacy lockfile ကို explicit migrate လုပ်လိုပါက project root မှာ `zepa lock-migrate` သို့မဟုတ် project directory ဖြင့် run လုပ်နိုင်သည်။

```bash
zepa lock-migrate
zepa lock-migrate path/to/project
```

ဤ command သည် conservative behavior ကို အသုံးပြုသည်။ လက်ရှိ v2 lockfile ဖြစ်ပြီးသားဆိုပါက အောင်မြင်စွာ ပြန်ထွက်ပြီး file ကို မပြင်ပါ။ Local-only legacy lockfile ဖြစ်ပါက migration မလိုကြောင်း ပြောပြသည်။ Registry-backed legacy lockfile ဖြစ်ပါက registry index၊ cache/source metadata နှင့် checksum verification ရှိမှသာ v2 သို့ ပြောင်းပေးသည်။ Resolved version သို့မဟုတ် checksum များကို မခန့်မှန်းဘဲ silent rewrite မလုပ်ပါ။ Manifest ကို ရည်ရွယ်ချက်ရှိရှိ ပြောင်းထားပါက `zepa update` ကို အသုံးပြုရမည်။

## Registry-ready package metadata

`[package]` table ထဲတွင် နောက်ပိုင်း registry publishing အတွက် optional metadata fields များ ထည့်နိုင်သည်။ `zepa lock` သို့မဟုတ် `zepa update` မလုပ်မီ root package နှင့် nested local package များအားလုံးတွင် အဆိုပါ fields များကို locally validate လုပ်သည်။

```toml
[package]
name = "hello-app"
version = "0.1.0"
description = "A small Zepa application"
authors = ["Zepa Team"]
license = "MIT"
repository = "https://github.com/hidecard/zepa"
checksum = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
```

`description`၊ `license` နှင့် `repository` တို့သည် အလွတ်မဖြစ်သော quoted string များ ဖြစ်ရမည်။ `authors` သည် အလွတ်မဖြစ်သော quoted string သို့မဟုတ် array ဖြစ်နိုင်သည်။ `checksum` ထည့်ထားပါက hexadecimal character 64 လုံးပါသော SHA-256 digest ဖြစ်ရမည်။

## Registry index နှင့် package cache

Zepa တွင် deterministic JSON registry index နှင့် content-addressed package cache foundation ပါဝင်လာပါပြီ။ Index ပုံစံမှာ—

```json
{
  "packages": [
    {
      "name": "demo",
      "version": "1.0.0",
      "source": "file://demo.pkg",
      "checksum": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
      "dependencies": {
        "http-core": "^1.2.0"
      }
    }
  ]
}
```

Index ကို `zepa registry check path/to/index.json` ဖြင့် validate လုပ်နိုင်သည်။ Package ကို `name` နှင့် `version` တိတိကျကျကိုက်ညီမှသာ ရွေးချယ်ပြီး missing သို့မဟုတ် duplicate entry များကို reject လုပ်သည်။ `file://` source များကို index file ၏ directory အပေါ်မူတည်၍ resolve လုပ်ကာ cache ထဲသို့ copy ပြီး SHA-256 checksum ကိုစစ်ဆေးသည်။ Default cache layout သည် `.zepa/cache/<name>/<version>/<checksum>.pkg` ဖြစ်ပြီး `ZEPA_CACHE_DIR` ဖြင့် အခြား cache root သတ်မှတ်နိုင်သည်။

Project dependency များအတွက် `ZEPA_REGISTRY_INDEX` ကို local path၊ `file://` URL သို့မဟုတ် HTTPS URL ဖြင့် သတ်မှတ်နိုင်သည်။ Remote index ကို project resolution မလုပ်မီ `zepa registry fetch <index-url>` ဖြင့် validate လုပ်နိုင်သည်။ `zepa install` သည် cache entry ရှိ/မရှိနှင့် checksum မှန်/မမှန် စစ်ဆေးပြီး local သို့မဟုတ် HTTPS source မှ artifact မရှိသေးပါက cache ထဲသို့ ထည့်ပေးသည်။ Registry package record တွင် `dependencies` object ပါနိုင်ပြီး ထိုအတွင်းရှိ version requirements များကို direct နှင့် transitive graph အဖြစ် lexical order ဖြင့် recursively resolve လုပ်သည်။ Compatible version များထဲမှ အမြင့်ဆုံး version ကို ရွေးပြီး package အားလုံးကို cache/checksum စစ်ဆေးသည်။ HTTP non-2xx index သို့မဟုတ် artifact response များကို `registry HTTP fetch failed with HTTP <status>` ဖြင့် normalize လုပ်သည်။ Malformed JSON ကို `registry index JSON is invalid: <details>` ဖြင့်ပြပြီး publish service ၏ non-2xx response ကို `registry publish failed with HTTP <status>` ဖြင့်ပြသည်။ Remote fetch များသည် ပုံမှန် partial socket read နှင့် HTTP chunked transfer body များကို လက်ခံပြီး response ကို 16 MiB အထိသာ ကန့်သတ်သည်။ Invalid သို့မဟုတ် truncated `Content-Length` body များကို JSON/package လက်ခံခြင်းမပြုမီ reject လုပ်ပြီး slow response read ကို five-second client transport deadline အောက်တွင် `registry response read timed out` အဖြစ် normalize လုပ်သည်။ `ZEPA_OFFLINE=1` သတ်မှတ်ထားပါက download အသစ် မပြုလုပ်ဘဲ transitive dependency အားလုံး cache ထဲတွင်ရှိပြီး checksum မှန်သောအခါသာ အောင်မြင်နိုင်သည်။ Transitive artifact ပျောက်ပါက `registry package is not cached in offline mode: <name> <version>`၊ cache artifact ပြင်ဆင်ခံထားရပါက `cached package checksum mismatch for <name> <version>` ဟူသော stable diagnostic များကို ပြသည်။ မပြည့်စုံသော သို့မဟုတ် canonical မဟုတ်သော v2 lockfile ကို `zepa.lock: out of date or non-canonical; run `zepa lock` to regenerate it` ဖြင့် reject လုပ်သည်။ Plain HTTP ကို ပုံမှန်အားဖြင့် ပိတ်ထားပြီး local fixture အတွက်သာ `ZEPA_ALLOW_INSECURE_HTTP=1` ဖြင့် ခွင့်ပြုနိုင်သည်။

Remote publishing အတွက် archive ကို အရင် SHA-256 စစ်ပြီး HTTPS endpoint သို့ `X-Zepa-Package-*` headers များနှင့် ပို့ပေးသည်။ Bearer authentication အတွက် `ZEPA_REGISTRY_TOKEN` ကို သတ်မှတ်နိုင်သည်။

```bash
zepa registry publish https://registry.example/publish ./demo.pkg demo 1.0.0 <sha256>
```

Checksum မကိုက်ညီပါက network request မလုပ်မီ publish ကို reject လုပ်သည်။ Local integration နှင့် controlled development environment များအတွက် `zepa registry serve` သည် signed-index persistence boundary ပေါ်တွင် loopback-only HTTP service တစ်ခုကို စတင်ပေးသည်။ Service သည် bearer authentication အတွက် `ZEPA_REGISTRY_TOKEN` နှင့် signed-index persistence အတွက် `ZEPA_REGISTRY_SIGNING_SECRET` လိုအပ်ပြီး request header/body အရွယ်အစားကို ကန့်သတ်ကာ safe in-root GET path များကိုသာ serve လုပ်သည်။ Publish record များကို atomic အနေဖြင့် persist လုပ်ပြီး managed shutdown ကို ထောက်ပံ့သည်။ Unauthorized၊ traversal-style၊ malformed နှင့် oversized request များကို deterministic အဖြစ် reject လုပ်သည်။ M2-REG-01 transport regression များတွင် chunked body၊ partial/truncated response၊ slow peer နှင့် oversized response declaration များ ပါဝင်သည်။ Public production deployment၊ TLS termination၊ network ingress policy နှင့် external process supervision တို့သည် deployment-specific controls အဖြစ် ကျန်ရှိသည်။

## Dependency ထည့်ခြင်း

Manifest ကို တိုက်ရိုက်မပြင်ဘဲ dependency ထည့်ရန် `zepa add` ကို အသုံးပြုနိုင်သည်။

```bash
zepa add json-tools 1.2
zepa add web 0.3 path/to/project
```

`zepa add` သည် duplicate dependency name ကို reject လုပ်ပြီး dependency များကို alphabetic order ဖြင့် စီပေးသည်။ Manifest ပြောင်းလဲသွားသောကြောင့် ရှိပြီးသား `zepa.lock` ကို ဖယ်ရှားပေးပြီး `zepa lock` ဖြင့် canonical lockfile ကို ပြန်လည် generate လုပ်ရမည်။

## `zepa install` နှင့် `zepa update`

`zepa install` သည် လက်ရှိ `zepa.toml`၊ canonical `zepa.lock` နှင့် `ZEPA_REGISTRY_INDEX` သတ်မှတ်ထားပါက registry cache ကို ပြောင်းလဲခြင်းမရှိဘဲ စစ်ဆေးပေးသည်။ Missing/stale lockfile၊ missing registry entry နှင့် checksum mismatch များကို reject လုပ်သောကြောင့် CI နှင့် reproducible project validation အတွက် အသုံးပြုနိုင်သည်။ အောင်မြင်ပါက direct dependency များသာမက transitive registry package များပါဝင်သော resolved graph တစ်ခုလုံးကို `name@version` ပုံစံဖြင့် deterministic order အတိုင်း ပြသပြီး ယခင် `installed N locked dependencies` count prefix ကို ဆက်လက်ထိန်းသိမ်းထားသည်။

```bash
zepa install
zepa install path/to/project
```

Manifest ကို ရည်ရွယ်ချက်ရှိရှိ ပြောင်းလဲပြီးနောက် lockfile ကို ပြန်လည် generate လုပ်ရန် `zepa update` ကို အသုံးပြုသည်။ `zepa update` သည် manifest မှ canonical `zepa.lock` ကို deterministic အတိုင်း ပြန်ရေးပေးပြီး nested local path graph ကိုစစ်ဆေးသည်။ `ZEPA_REGISTRY_INDEX` သတ်မှတ်ထားပါက direct နှင့် transitive registry requirements များကို recursively resolve လုပ်ပြီး compatible version အမြင့်ဆုံးကို ရွေးကာ cache/download checksum ကို စစ်ဆေးသည်။ Graph တစ်ခုအတွင်း package name တစ်ခုလျှင် version တစ်ခုသာ ခွင့်ပြုပြီး မကိုက်ညီသော repeated requirements နှင့် dependency cycle များကို deterministic diagnostic ဖြင့် reject လုပ်သည်။

```bash
zepa update
zepa update path/to/project
```

ဥပမာ direct dependency `appdep` မှ transitive package `leaf` သို့ resolve ဖြစ်ပါက output သည်—

```text
installed 2 locked dependencies: appdep@1.0.0, leaf@1.0.0
```

`zepa install` သည် validation-only command ဖြစ်ပြီး `zepa update` သည် lockfile regeneration command ဖြစ်သည်။ နှစ်ခုလုံးသည် project directory အတွင်းတွင်သာ အလုပ်လုပ်ပြီး manifest နှင့် dependency ordering rules များကို မပြောင်းလဲစေပါ။ `zepa registry serve <root> [bind]` သည် authenticated loopback registry service ကို run လုပ်သည်။ Production တွင် root ကို အရင်ပေးပြီး bind address ကို `127.0.0.1:8787` သတ်မှတ်ကာ TLS ingress နောက်တွင်သာ အသုံးပြုပါ။

## Commands

```bash
zepa check
zepa registry check path/to/index.json
zepa registry fetch https://registry.example/index.json
zepa registry cache path/to/index.json https://registry.example/team/demo.pkg demo 1.0.0 .zepa/cache
zepa registry publish https://registry.example/publish ./demo.pkg demo 1.0.0 <sha256>
zepa registry serve /var/lib/zepa-registry 127.0.0.1:8787
zepa check path/to/project
zepa lock
zepa lock path/to/project
zepa lock-migrate
zepa lock-migrate path/to/project
zepa add package-name 1.0
zepa add package-name 1.0 path/to/project
zepa install
zepa install path/to/project
zepa update
zepa update path/to/project
zepa registry gc --dry-run path/to/project
zepa registry gc path/to/project
zepa build path/to/project
zepa main.zp
zepa fmt main.zp
```

`zepa check` သည် manifest ဖတ်နိုင်ခြင်း၊ `name` နှင့် `version` ရှိခြင်း၊ dependency lockfile မှန်ကန်ခြင်း၊ entry file ရှိခြင်းနှင့် static source checks များကို စစ်ဆေးသည်။ လက်ရှိ package manager သည် deterministic local/HTTPS registry index validation၊ direct/transitive version range resolution၊ content-addressed cache၊ SHA-256 integrity enforcement၊ offline reuse၊ checksum-verified archive publishing၊ authenticated loopback registry service၊ signed-index persistence နှင့် lockfile-aware cache garbage collection foundation များကို ထောက်ပံ့သည်။ `zepa registry serve` သည် `ZEPA_REGISTRY_TOKEN` bearer authentication၊ bounded request parsing၊ safe in-root paths၊ atomic persistence နှင့် managed shutdown ကို အသုံးပြုသည်။ `zepa install` သည် lockfile၊ local dependency graph နှင့် configured registry cache ကို validate လုပ်ပြီး `zepa update` သည် lockfile ကို ပြန်လည် generate လုပ်ကာ registry source များကို validate လုပ်သည်။ `zepa registry gc --dry-run [dir]` သည် ဖယ်ရှားမည့် stale artifact နှင့် temporary file များကိုသာ lexical order ဖြင့် ပြသပြီး cache ကို မပြောင်းလဲပါ။ `--dry-run` မပါဘဲ run လုပ်ပါက အတူတူသော candidate များကို ဖယ်ရှားသည်။ Valid canonical lockfile ထဲရှိ package များကို မဖယ်ရှားဘဲ project-scoped အတိုင်းလုပ်ဆောင်သောကြောင့် `ZEPA_CACHE_DIR` shared cache အသုံးပြုလျှင် project တစ်ခုချင်းစီအတွက် သီးခြား run လုပ်ရမည်။ OS-level sandboxing၊ public-service TLS/ingress policy နှင့် external process supervision တို့မှာ deployment controls အဖြစ် ကျန်ရှိသည်။
