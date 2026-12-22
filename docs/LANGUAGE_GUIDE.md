# Zepa Language Guide

ဤဖိုင်သည် compatibility link အဖြစ်သာ ထားရှိထားသော legacy entry point ဖြစ်ပါသည်။ လက်ရှိ maintained beginner-to-advanced guide ကို အောက်ပါ bilingual documents တွင် ဖတ်ရှုပါ။

- [English Language Guide](LEARN_ZEPA_EN.md)
- [မြန်မာ Language Guide](LEARN_ZEPA_MM.md)
- [Documentation Navigation](DOCUMENTATION_NAVIGATION_MM.md)

လက်ရှိ project workflow သည် Django-style `startapp` သို့မဟုတ် အဟောင်း `zepa init` မဟုတ်ပါ။ User-managed Web project တစ်ခုလုံးကို command တစ်ကြောင်းတည်းဖြင့် ဖန်တီးရန် `zepa new <directory>` ကို အသုံးပြုပါ။

```bash
zepa new my_app
cd my_app
zepa check
zepa build --locked
zepa test tests
zepa dev
```

Legacy links များ မပျက်စေရန် ဤဖိုင်ကို ချန်ထားခြင်းဖြစ်ပြီး language semantics နှင့် command contract အတွက် canonical source သည် Language Guide၊ Language Specification နှင့် CLI help တို့ ဖြစ်ပါသည်။
