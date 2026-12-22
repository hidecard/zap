# Parser fuzz corpus

Release line: v2.11.19

## 1. Contract
Source bytes ဘာပဲဖြစ်ဖြစ် `zepa check --json <project>` က မြန်မြန်
ပြီးရမယ်၊ panic/crash/hang မဖြစ်ရဘူး၊ exit code နဲ့ ကိုက်ညီတဲ့ JSON
`ok` ပြန်ရမယ် (0 = `ok:true`, 1 = message ပါတဲ့ `ok:false`)။
Malformed input ဆိုတာ diagnostic ပဲ၊ crash မဟုတ်ဘူး။

## 2. Corpus tiers
Accept pins (valid ခက်ခဲတာတွေ), reject pins (malformed),
valid program တွေကို deterministic seeded mutation (seed 20261220,
case 120), stress shapes (deep nesting, long chain, huge literal,
NUL နဲ့ invalid-UTF-8 bytes)။ Mutation/stress ရလဒ်ကို pin မထားဘူး၊
အထက်ပါ contract နဲ့ sampled mutation မှာ byte-identical repeat
output ကိုပဲ စစ်တယ်။

## 3. Running
`ZEPA_BIN` သတ်မှတ်ပြီး `scripts/bootstrap/verify_parser_fuzz.sh` run ပါ။
Local exploration အတွက် `ZEPA_FUZZ_MUTATIONS`, `ZEPA_FUZZ_TIMEOUT`,
`ZEPA_FUZZ_SEED` override လုပ်လို့ရတယ်၊ CI က default ပဲ သုံးတယ်။
Checking က mutated code ကို ဘယ်တော့မှ execute မလုပ်ဘူး။

## 4. Failures
Failure မှာ tier, case name (mutation seed နဲ့ index), contract
violation, escaped source excerpt ပါတယ် — အတိအကျ reproduce
လုပ်လို့ရတယ်။ Parser ကို ပြင်ပါ၊ ဒါမှမဟုတ် အကြောင်းပြချက်နဲ့
တမင် re-pin လုပ်ပါ၊ gate ကို တိတ်တိတ် မလျှော့ပါနဲ့။
