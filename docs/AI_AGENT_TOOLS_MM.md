# Zepa AI-Agent Tools — doctor, fmt, lint

AI agent နှင့် CI အတွက် machine-readable environment, formatting, style
check များ။ Command သုံးခုလုံး `--json` လက်ခံပြီး versioned envelope
ထုတ်သည်: `{"ok":bool,"schema":"zepa.doctor|zepa.fmt|zepa.lint","schema_version":1,...}`။
schema_version 1 အတွင်း field/code များ ထည့်သာထည့်ပြီး rename/remove
မလုပ်ပါ။ Exit code: 0 ok, 1 findings/failure, 2 usage။

## zepa doctor

`zepa doctor [--json] [dir]` က runtime version, platform, project
directory, `zepa.toml` manifest နှင့် manifest `main` file ရှိမရှိ စစ်သည်။
Check တစ်ခုချင်းတွင် `name`, `status` (`ok`/`warn`/`fail`), `detail`
ပါသည်။ Current directory မှာ manifest မရှိရင် warning; explicit dir
မှာ manifest မရှိ သို့မဟုတ် `main` file ပျောက်ရင် fail။ Repository
checkout အတွင်း developer build environment စစ်သော
`scripts/doctor.sh` / `make doctor` ကို ဖြည့်စွက်သည်။

## zepa fmt

`zepa fmt [--check] [--json] <file.zp>` က in place format လုပ်သည်
(tab ကို space, trailing whitespace ဖယ်)။ `--check` က ဘယ်တော့မှ
မရေးပါ: reformat လိုရင် exit 1 နှင့် `"changed":true` ပြန်သည်၊
agent/CI က file မပြောင်းဘဲ formatting စစ်နိုင်သည်။ Plain
`zepa fmt file` က legacy silent behavior အတိုင်း ဖြစ်သည်။

## zepa lint

`zepa lint [--json] <file.zp>` က style diagnostic များ report လုပ်သည်။
JSON entry တွင် `code`, `kind`, `severity`, `file`, `line`, `column`,
`message` ပါသည်။ Code များက LSP နှင့် တူသည်: `ZEPA-STYLE-001` tab,
`ZEPA-STYLE-002` trailing whitespace, `ZEPA-STYLE-003` line 120 ကျော်၊
အားလုံး warning။ `--json` မပါရင် legacy `path: line N: message`
text အတိုင်း ဖြစ်သည်။

## Errors

Usage error (unknown flag, argument ပျောက်/ပို) က JSON mode မှာ code
`ZEPA-USAGE-001` နှင့် exit 2။ File read/write error က code
`ZEPA-IO-001` နှင့် exit 1။ လက်ရှိ limit: fmt/lint single file သာ,
formatter က source parse မလုပ်, lint rule သုံးခုသာ ရှိသည်။
