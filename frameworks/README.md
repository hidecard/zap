# Zepa Framework Foundation

ဤ directory သည် Web, App, IoT နှင့် AI အတွက် **run လို့ရသော contract starter များ** ပါဝင်သော Framework Foundation ဖြစ်ပါသည်။ Web ကို ယခု Framework ၏ ဦးစားပေး direction အဖြစ် Zepa ကိုယ်တိုင်ပေါ်တွင် project/app structure၊ route metadata၊ models၊ services၊ middleware၊ migrations၊ admin registration နှင့် tests များ တည်ဆောက်နိုင်ရန် ပြင်ဆင်ထားပါသည်။ Starter များသည် current Zepa v2.2.6 syntax ဖြင့်ရေးထားပြီး domain model၊ validation နှင့် deterministic output ကို ပြသပါသည်။ Zepa-native loopback development server နှင့် SQLite-first database adapter/migration workflow ကို စတင်ထားပြီး production concurrency၊ identity provider နှင့် external platform runtime များသည် explicit capability နှင့် security gates မပြည့်မီ မဖွင့်သေးပါ။

```text
frameworks/
  web/       route/request/response contract
  mobile/    app-state/navigation contract
  ai/        provider request/response contract
  iot/       telemetry/device-state contract
```

## Create a Zepa-native Web project

Django-like Web workflow ကို စတင်ရန် repository root မှ အောက်ပါအတိုင်း run ပါ။

```bash
zepa new shop
cd shop
zepa check
zepa web check
zepa db check
zepa db inspect --json
zepa db plan
zepa db migrate --dry-run
zepa db migrate --check
zepa db migrate
zepa test tests
zepa dev
```

`zepa new` သည် `zepa.toml`၊ `main.zp`၊ `server.zp`၊ `routes.zp`၊ `models/`၊ `services/`၊ `views/`၊ `public/`၊ `migrations/`၊ `middleware.zp`၊ `admin.zp` နှင့် nested `tests/` ကို ဖန်တီးပေးပါသည်။ Generated `public/` ထဲတွင် Node မလိုသော HTML/CSS/JavaScript browser fixture ရှိပြီး `/assets/*path` wildcard နှင့် `/api/tasks` JSON route ကို ပြသပါသည်။ `frameworks/web/database_adapter.zp` သည် provider-neutral parameterized query descriptor နှင့် DTO mapping contract ကို ပြသပြီး `frontend_contract.zp` သည် browser asset boundary ကို ပြသပါသည်။ `zepa web check` က `[web]` manifest path များကို စစ်ပြီး `zepa db check` က structured migration declaration နှင့် deterministic SQL plan ကို စစ်ပါသည်။ `zepa db plan` သည် pending SQL ကို read-only ပြပြီး `zepa db migrate --dry-run` သည် apply မလုပ်ဘဲ ထို plan ကို ပြပါသည်။ `zepa db migrate` သည် SQLite database ကို transaction အတွင်း apply လုပ်ကာ checksum ledger မှတ်တမ်းတင်ပါသည်။ `zepa dev` သည် bounded loopback development/reference server ကို run ပါသည်။ အသေးစိတ်ကို [Burmese Zepa-first Web guide](../docs/ZEPA_WEB_NATIVE_MM.md) နှင့် [English Zepa-first Web guide](../docs/ZEPA_WEB_NATIVE_EN.md) တွင် ဖတ်နိုင်ပါသည်။

## Run a starter

Starter တစ်ခုချင်းစီသည် `zepa.toml`, `zepa.lock` နှင့် `main.zp` ပါသော standalone project ဖြစ်ပါသည်။ Repository root မှ—

```bash
cd frameworks/web
zepa lock
zepa check
zepa build
zepa run main.zp
```

`mobile`, `iot`, `ai` directories များအတွက်လည်း command တူညီပါသည်။ Starter လေးခုလုံးသည် dependency-free ဖြစ်သောကြောင့် generated lockfile တွင် dependency သုညခုရှိပါသည်။

## Contract boundary

Framework starter သည် domain contract ကိုသာ ပိုင်ဆိုင်ပြီး platform adapter သည် အောက်ပါအရာများကို ပိုင်ဆိုင်ရမည်။

```text
Zepa core → Framework contract → zepa-host capability/DTO → platform adapter → OS/device/network/provider
```

Real adapter များတွင် capability ကို default-deny ထားရမည်။ Identity၊ input/output limit၊ deadline၊ cancellation၊ idempotency key၊ trace ID၊ redaction နှင့် typed error ကို မသိမသာ မချန်ထားရပါ။ Runtime logical budget သည် OS sandbox သို့မဟုတ် network egress policy ကို အစားမထိုးပါ။

## Starter status

| Starter | ယခုလုပ်နိုင်သည့်အရာ | မလုပ်သေးသည့်အရာ |
|---|---|---|
| Web | Route table၊ JSON API နှင့် confined HTML/CSS/JS asset boundary ကို deterministic စစ်နိုင်; Axum/Tower host adapter ကို `host/zepa-host` တွင် run/test နိုင် | TLS, binary asset streaming, real database/auth provider, shared rate-limit store, production deployment |
| App | Screen/action/state model နှင့် navigation validation | Native renderer, lifecycle, IPC, store |
| IoT | Bounded sensor records နှင့် device-state summary | MQTT, GPIO, serial, OTA, HIL |
| AI | Prompt/request/response schema နှင့် usage record | Provider API, credential, quota, model runtime |

## Development rule

Framework syntax အသစ်ကို language core ထဲသို့ အလျင်မထည့်ရပါ။ Real Web/App/IoT integration မစခင် `docs/FRAMEWORK_EN.md` နှင့် `docs/FRAMEWORK_MM.md` ထဲက capability, error, limit, replay နှင့် security contract များကို အရင်အတည်ပြုရမည်။ Zepa-first Web အတွက် လက်ရှိ project scaffold နှင့် contract validation ကို ဦးစားပေးပြီး persistent native server၊ ORM၊ session/admin UI နှင့် provider integration များကို executable contract မရှိဘဲ မဆိုရပါ။

Web contract ကို [English Web guide](../docs/WEB_FRAMEWORK_EN.md) နှင့် [Burmese Web guide](../docs/WEB_FRAMEWORK_MM.md) တွင် ဖတ်ပါ။ Zepa ကိုယ်တိုင်အပေါ် Web project တည်ဆောက်ပုံကို [English Zepa-first Web guide](../docs/ZEPA_WEB_NATIVE_EN.md) နှင့် [Burmese Zepa-first Web guide](../docs/ZEPA_WEB_NATIVE_MM.md) တွင် ဖတ်ပါ။ လက်ရှိ operational reference host ကို စတင်အသုံးပြုရန် [English zepa-host quickstart](../docs/ZEPA_HOST_QUICKSTART_EN.md) နှင့် [Burmese zepa-host quickstart](../docs/ZEPA_HOST_QUICKSTART_MM.md) ကို ကြည့်ပါ။ Framework အကျဉ်းချုပ်ကို [English Framework Guide](../docs/FRAMEWORK_EN.md) နှင့် [Burmese Framework Guide](../docs/FRAMEWORK_MM.md) တွင် ဖတ်ပါ။
