# Zepa VS Code Extension

ဤ extension သည် Zepa ၏ `.zp` source file များကို VS Code တွင် တိုက်ရိုက်ရေးသားနိုင်ရန် အထောက်အကူပြုပါသည်။ Zepa CLI ကို အသုံးပြုပြီး syntax highlighting၊ autocomplete၊ diagnostics နှင့် run command များကို ပေါင်းစပ်ထားပါသည်။

## ပါဝင်သောအင်္ဂါရပ်များ

| အင်္ဂါရပ် | ရှင်းလင်းချက် |
|---|---|
| `.zp` support | `.zp` file များကို Zepa language အဖြစ် အလိုအလျောက်သိရှိခြင်း |
| Syntax highlighting | keyword၊ function၊ type၊ string၊ number၊ comment နှင့် builtin များကို highlight ပြခြင်း |
| Autocomplete | Zepa LSP မှ workspace-aware symbols များနှင့် keyword၊ type၊ builtin များကို အကြံပြုခြင်း |
| Signature help | Function call ရေးနေစဉ် parameter label နှင့် လက်ရှိ active argument ကို ပြခြင်း |
| Formatting | LSP မှတစ်ဆင့် newline ကို normalize လုပ်ခြင်း၊ tab ကို space လေးခုအဖြစ် ပြောင်းခြင်းနှင့် trailing whitespace ဖြုတ်ခြင်း |
| Hover | function၊ class၊ module၊ import နှင့် binding အချက်အလက်များကို mouse hover ဖြင့် ပြခြင်း |
| Go to definition | Zepa LSP မှ top-level declaration များသို့ သွားရောက်နိုင်ခြင်း |
| Workspace symbols | VS Code symbol search မှ Zepa declaration များကို ရှာဖွေနိုင်ခြင်း |
| Rename | Parameter၊ closure၊ shadowing နှင့် import alias အပါအဝင် file-local lexical binding များကို resolve လုပ်ခြင်း၊ cross-file rename ကို မထောက်ပံ့သေးခြင်း |
| Snippets | function၊ loop၊ condition၊ `try/catch`၊ import၊ `main` နှင့် `raise` snippets များ |
| Error diagnostics | Zepa LSP `publishDiagnostics` နှင့် CLI fallback ရလဒ်များကို Problems panel တွင် ပြခြင်း |
| Run | လက်ရှိ `.zp` file ကို integrated terminal တွင် `zepa run` ဖြင့် run ခြင်း |
| Workspace check | Zepa project တစ်ခုလုံးကို command palette မှ စစ်ဆေးခြင်း |

## Marketplace မှ install ပြုလုပ်ခြင်း

Official **Zepa Language Support v2.2.0** ကို [Visual Studio Marketplace](https://marketplace.visualstudio.com/items?itemName=ArkarYan.zap-language-support) မှ ရယူနိုင်ပါသည်။ ဤ repository တွင် ဖြန့်ချိရန် canonical source သည် `vscode-extension/` directory ဖြစ်ပါသည်။ Terminal မှ install ပြုလုပ်ရန် အောက်ပါ command ကို အသုံးပြုပါ။

```bash
code --install-extension ArkarYan.zap-language-support
```

Install ပြီးပါက VS Code ကို reload ပြုလုပ်ပြီး Zepa CLI သည် `PATH` ထဲတွင် ရှိ/မရှိ စစ်ဆေးပါ။

## အသုံးပြုရန်

Zepa CLI ကို `PATH` ထဲတွင် ထည့်ထားပါ သို့မဟုတ် VS Code Settings တွင် `zepa.executable` ကို Zepa executable လမ်းကြောင်းအဖြစ် သတ်မှတ်ပါ။ Extension သည် `zepa lsp` ကို stdio JSON-RPC server အဖြစ် စတင်ပြီး ဖွင့်ထားသော `.zp` document များကို server နှင့် synchronize လုပ်ပါသည်။ Native server သည် full synchronization ကို ကြေညာပြီး standard `params.contentChanges` ကို အသုံးပြုကာ newer document version များကို track လုပ်သည်။ UTF-8/UTF-16/UTF-32 position များကို negotiate လုပ်ပြီး unsupported incremental edit များကို လုံခြုံစွာ reject လုပ်သည်။ ထို့နောက် `vscode-extension` folder ကို VS Code ဖြင့် ဖွင့်ပြီး **Developer: Install Extension from Location...** ကို ရွေးချယ်ပါ။

## Commands

Command Palette မှ **Zepa: Run Current File**၊ **Zepa: Check Workspace** နှင့် **Zepa: Restart Diagnostics** တို့ကို အသုံးပြုနိုင်ပါသည်။ `.zp` editor အတွင်းတွင် play button နှင့် right-click context menu entry ကိုလည်း ထည့်သွင်းထားပါသည်။

## Settings

```json
{
  "zepa.executable": "zepa",
  "zepa.enableLsp": true,
  "zepa.enableDiagnostics": true,
  "zepa.diagnosticDelay": 350,
  "zepa.runInTerminal": true
}
```

LSP client သည် `Content-Length` JSON-RPC framing ကို အသုံးပြုပြီး initialize၊ document open/change/close၊ completion၊ signature help၊ hover၊ definition၊ rename၊ document formatting၊ workspace symbols နှင့် publish-diagnostics notification များကို ထောက်ပံ့ပါသည်။ Signature help သည် `(` နှင့် `,` ရိုက်ပြီးနောက် အလုပ်လုပ်ပြီး document formatting ကို VS Code ၏ **Format Document** မှ အသုံးပြုနိုင်ပါသည်။ Extension သည် Zepa parser ကို သီးခြားပြန်ရေးမထားဘဲ native LSP နှင့် CLI diagnostic boundary များကို အသုံးပြုသောကြောင့် command line နှင့် editor diagnostics များ တူညီစွာ အလုပ်လုပ်ပါသည်။ Workspace indexing သည် document ၂၅၆ ခု၊ import level ၃၂ နှင့် source text ၃၂ MiB အထိ ကန့်သတ်ထားသည်။ Native LSP rename သည် file-local ဖြစ်ပြီး automated refactoring မလုပ်မီ edit ရလဒ်ကို ပြန်လည်စစ်ဆေးရမည်။
