# zepa check --json — diagnostic schema

**လက်ရှိ release line:** v2.11.19

`zepa check [--json] [dir|file.zp]` သည် project directory (default `.`)
သို့မဟုတ် source file တစ်ခုတည်းကို စစ်ဆေးသည်။ `--json` ပါလျှင် JSON
object တစ်ခု (schema_version 1) ကို stdout သို့ ထုတ်သည်:

- အောင်မြင် (exit 0): `{"ok":true,"schema":"zepa.check","schema_version":1,"diagnostics":[],"project":"<name> <version> (main: <file>)"}`
- မအောင်မြင် (exit 1): `ok:false`, တူညီသော `schema`/`schema_version`,
  `diagnostics` array နှင့် ပထမ diagnostic ကို top level တွင်လည်း
  flattened အဖြစ် ပါဝင်သည်။ Diagnostic တစ်ခုချင်းစီ: `code` (stable,
  ဥပမာ `ZEPA-TYPE-001`), `kind`, `severity`, `file`, `line`, `column`,
  `message`, `notes`, `help`, `error`။
- Usage error (exit 2): code `ZEPA-USAGE-001` ဖြင့် တူညီသော envelope။

schema_version 1 အတွင်း field နှင့် code များကို ထပ်ထည့်ရုံသာ ပြုလုပ်ပြီး
အမည်ပြောင်း/ဖယ်ရှားခြင်း မပြုပါ; breaking change ဖြစ်လျှင်
`schema_version` တိုးမည်။

Single-file check က `--json` နဲ့ပဲ ရပါတယ်; success `project` field က
file path ဖြစ်ပြီး usage error က `--json` မပါရင် stderr + exit 2 ပါ။
