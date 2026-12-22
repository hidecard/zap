# Zepa Rust မမှီခိုသော ကိုယ်ပိုင် Language ဖြစ်လာရန် အသေးစိတ် TODO

ဤစာတမ်းသည် Zepa ကို လက်ရှိ Rust reference implementation အပေါ် မှီခိုနေသည့် B0 အခြေအနေမှ **Zepa source ဖြင့် မိမိ compiler/runtime/build system ကို ပြန်တည်ဆောက်နိုင်သည့် B4 self-hosted language** အဖြစ် ပြောင်းလဲရန် အစမှအဆုံး လုပ်ဆောင်ရမည့်အရာများကို အစဉ်လိုက် သတ်မှတ်ထားသည်။

ဤ roadmap ၏ ရည်ရွယ်ချက်မှာ Rust ကို repository ထဲမှ ချက်ချင်းဖျက်ရန် မဟုတ်ပါ။ ပထမအဆင့်များတွင် Rust implementation ကို reference oracle နှင့် bootstrap seed အဖြစ် အသုံးပြုနိုင်သည်။ သို့သော် B4 ပြည့်မြောက်သောအခါ user-facing compiler/build path တွင် Rust နှင့် Cargo မလိုတော့ရပါ။ လက်ရှိ B0 boundary နှင့် stage definitions ကို [B0 Baseline](../bootstrap/BASELINE_B0.md) နှင့် [Bootstrap Contract](../bootstrap/contracts/BOOTSTRAP_CONTRACT_MM.md) တို့တွင် အခြေခံထားသည်။

## လက်ရှိ master update — TODO status snapshot

ဤ snapshot သည် လက်ရှိ GitHub `master` ၏ update များနှင့် နောက်ဆုံး CI success evidence ကို စစ်ဆေးပြီး ပြန်လည်သတ်မှတ်ထားခြင်းဖြစ်သည်။ နောက်ဆုံး update များတွင် B1 lexer/parser verification gate များ၊ B2 type-check/typed-IR verifier များ၊ native-binary portability, clean-repo-root check နှင့် bootstrap smoke checks များ တိုးချဲ့ထားသည်။ ထို့အပြင် Rust-free seed pipeline နှင့် B4 Rust-free full-language contract gate သည် pass ဖြစ်ပြီး B4 acceptance matrix ၏ rows 18 ခုလုံးသည် `pass` ဖြစ်သည်။ သို့သော် legacy bootstrap contract နှင့် public release wording တွင် Zepa ကို **B0** ဟု ဆက်လက်သတ်မှတ်ထားသေးသောကြောင့် B4 evidence ကို implementation/CI certification evidence အဖြစ်သာ မှတ်တမ်းတင်ပြီး public “fully self-hosted” claim ကို documentation synchronization နှင့် release decision မပြီးမချင်း မပြုလုပ်ရ။ [1] [2] [3]

| Area | Latest evidence | TODO status |
|---|---|---|
| B1 lexer | Lexer contract, CR handling, token/indentation checks နှင့် batch verification scripts ရှိပြီး အချို့ candidate parity gates ပြီးစီးထားသည် | **Partial / provisional** — arbitrary full-language canonical ownership မရသေး |
| B1 parser | Boundary fixtures, general parser gates, control-flow/block checks, parser portability fixes နှင့် aggregate gate ရှိသည် | **Partial / provisional** — Rust reference AST/diagnostic owner မပြောင်းသေး |
| B2 type checker | Generic constraints, compound bounds, aliases, flow/dataflow, recursive alias diagnostics နှင့် verifier များ တိုးချဲ့ထားသည် | **Partial / provisional** — complete language-wide type ownership မရသေး |
| B2 typed IR | Arbitrary typed-IR, expression, generic, trait နှင့် reference-compare verification scripts တိုးလာသည် | **Partial / provisional** — Zepa compiler က full source ကို Rust မခေါ်ဘဲ typed IR ထုတ်နိုင်ကြောင်း B4-level proof မရှိသေး |
| B3 build/package/VM | Build plan, dependency graph, package metadata နှင့် VM candidate files/fixtures ရှိသည် | **Not certified** — canonical executable ownership နှင့် full runtime replacement မပြီးသေး |
| B4 self-rebuild | B4 acceptance manifest တွင် 18 pass rows; byte-determinism၊ second-stage rebuild နှင့် clean-environment gates CI တွင် run ပြီး | **not-certified** — Zepa-produced Rust-free seed binary မရှိသေးပါ |
| Rust independence | Rust-free seed pipeline သည် compiler/VM host ကို Rust VM မပါဘဲ run ပြီး B4 Rust-free contract gate က acceptance rows 18 ခုကို validate လုပ်သည် | **B4 infrastructure pass** — release/documentation ownership boundary ကို legacy B0 wording နှင့် ညှိရန် ကျန်သေး |
| CI | Latest master CI run အောင်မြင်ထားသည် | CI green သည် B4 self-hosting အောင်မြင်သည်ဟု မဆိုလို |

### ဤ update ပြီးနောက် အဓိကကျန် TODO

#### ပြီးမြောက်ထားသော evidence

- [x] B1 parser no-Rust verification ၏ Python golden-artifact mismatch 10 ခုကို ပြန်ပြင်ပြီး local result `pass=74 fail=0` ရရှိသည်။
- [x] B1 lexer verifier ၏ executable permission ပြဿနာ (`exit code 126`) ကို ပြင်ပြီး GitHub CI success ရရှိသည်။
- [x] Rust-free seed pipeline နှင့် Rust-free VM host verification ကို CI တွင် pass လုပ်ထားသည်။
- [ ] B4 Rust-free full-language contract gate နှင့် acceptance matrix rows 18 ခုလုံး `pass` ဖြစ်ပြီး contract status သည် `certified` ဖြစ်သည်။ [3]

#### P0 — Documentation နှင့် release claim ကို တစ်ပြေးညီလုပ်ခြင်း

- [ ] Legacy `bootstrap/BASELINE_B0.md` နှင့် `BOOTSTRAP_CONTRACT_MM.md` တွင် B0 သတ်မှတ်ချက်သည် historical baseline လား current gate လား ရှင်းလင်းပါ။ Current status ကို B4 evidence နှင့် မတိုက်မိအောင် migration/status note ထည့်ပါ။
- [ ] `README.md`, `README_MM.md`, documentation navigation, release notes နှင့် status pages အားလုံးတွင် B4 claim ကို တူညီသော wording ဖြင့် update လုပ်ပါ။ “B4 contract certified” နှင့် “public release fully self-hosted” ကို သီးခြားခွဲရေးပါ။
- [x] CI quality job သည် release Zepa binary ကို build ပြီး `ZEPA_BOOTSTRAP_BIN` နှင့် `ZEPA_BIN` အဖြစ် B4 byte-determinism/second-stage/clean-environment gates များမတိုင်မီ provision လုပ်ထားပါသည်။
- [ ] B4 acceptance artifacts, CI run URL/SHA, target-platform evidence, checksum/SBOM/provenance နှင့် rollback procedure များကို release evidence bundle အဖြစ် archive လုပ်ပါ။
- [x] Candidate compiler-driver အတွက် `check`, `build`, `run`, `test`, `package` နှင့် `compiler rebuild` user-command integration gate ကို fresh-process CI verification ဖြင့် ထည့်ထားပါသည်။
- [ ] `zepa build`, `zepa test`, `zepa run`, `zepa package`, `zepa compiler rebuild` command တစ်ခုချင်းစီ၏ Rust/Cargo မပါသော **production CLI** proof ကို clean-machine transcript ဖြင့် ထည့်ပါ။ Candidate driver gate သည် production executable/clean-machine proof ကို အစားမထိုးပါ။

#### P1 — Canonical Zepa ownership ကို production path အထိ ချဲ့ခြင်း

- [x] Compiler ownership manifest နှင့် CI gate ကို ထည့်ပြီး B1 lexer/parser, B2 type checker/typed IR, B3 lowerer/package/VM နှင့် B4 CLI/test-runner တို့၏ canonical Zepa source paths ကို စစ်ဆေးနိုင်စေပါသည်။ `native/src` နှင့် `host/zepa-host` ကို reference-only boundary အဖြစ် သတ်မှတ်ထားပါသည်။
- [x] `bootstrap/b4/compiler_driver.zp` အတွက် compiler-driver contract နှင့် full-language backend ownership wiring gate ကို ထည့်ပြီး candidate exports, deterministic artifact policy နှင့် B4 acceptance fixture 18 ခုကို local/CI gate ဖြင့် စစ်ဆေးနိုင်စေပါသည်။
- [ ] B1 lexer/parser candidate gate များကို fixture-only proof မဟုတ်ဘဲ canonical Zepa-owned front end အဖြစ် promote လုပ်ပြီး normal compiler path တွင် Rust fallback မခေါ်ကြောင်း prove လုပ်ပါ။ Ownership manifest သည် path/owner contract ဖြစ်ပြီး full production self-build proof ကို အစားမထိုးပါ။
- [ ] B2 type checker နှင့် typed IR ကို full supported language surface အတွက် `.zp → typed IR` Zepa-only path ဖြင့် run စေပြီး type/IR golden corpus နှင့် failure diagnostics များကို ချိတ်ပါ။
- [x] B4 typed-IR-to-VM execution, VM execution contract နှင့် owned package-build gates များကို CI ထဲ ထည့်ပြီး typed-IR artifact execution, normal/invalid VM behavior နှင့် dependency-lock/artifact-digest package path ကို စစ်ဆေးနိုင်စေပါသည်။
- [x] B4 owned source-to-VM integration gate ကို CI ထဲ ထည့်ပြီး Zepa source → inferred typed-IR → bytecode → VM, digest linkage, deterministic replay နှင့် failure boundary ကို စစ်ဆေးနိုင်စေပါသည်။
- [ ] B3 lowerer, bytecode, VM, package/build နှင့် runtime ကို sample fixture မဟုတ်ဘဲ compiler source အပြည့်အဝအတွက် run စေပြီး `zepa build/test/run/package` user-facing integration test တစ်ခုတည်းအဖြစ် စုစည်းပါ။ Owned pipeline gate သည် bounded acceptance fixture ဖြစ်ပြီး full compiler command proof ကို အစားမထိုးပါ။
- [ ] Standard library, filesystem/network/process adapters, async scheduler နှင့် resource limits များအတွက် stable ABI/permission contract နှင့် cross-platform tests ထည့်ပါ။
- [x] `bootstrap/b1`–`bootstrap/b4` Zepa production source path များတွင် `cargo`, `rustc`, `rustup`, `native/src` နှင့် `host/zepa-host` fallback မပါကြောင်း production dependency-boundary scanner နှင့် CI evidence report ထည့်ထားပါသည်။
- [ ] Rust implementation ကို `reference/` သို့မဟုတ် `legacy/` boundary သို့ အမှန်တကယ်ရွှေ့ပြီး release artifact ထဲတွင် Rust toolchain မပါကြောင်း dependency scanner ဖြင့် စစ်ပါ။ Source-path scanner သည် physical repository move နှင့် release artifact scan ကို အစားမထိုးပါ။

#### P1 — Cross-platform နှင့် reproducible release

- [ ] Linux, Windows နှင့် macOS target တစ်ခုချင်းစီတွင် B4 byte-determinism, second-stage rebuild, clean-environment နှင့် source-to-VM evidence ကို သီးခြား artifact အဖြစ် ထုတ်ပါ။
- [ ] Reproducible archive, checksum, signature, SBOM, provenance နှင့် rollback procedure ကို release pipeline တွင် enforce လုပ်ပါ။
- [ ] Platform-specific limitation, filesystem/line-ending normalization နှင့် architecture differences များကို specification နှင့် compatibility guide ထဲတွင် မှတ်တမ်းတင်ပါ။

#### P2 — Language completeness နှင့် developer ecosystem

- [ ] Canonical language specification ၏ grammar, type/value model, module/package, async/cancellation, diagnostics နှင့် compatibility policy ကို machine-readable rule index နှင့် fixture တစ်ခုချင်းစီနှင့် ချိတ်ပါ။
- [ ] Formatter, language server, debugger, package registry UX နှင့် API documentation ကို canonical AST/diagnostic schema အပေါ် တည်ဆောက်ပါ။
- [ ] Fixed-seed fuzzing, malformed-input panic guard, performance benchmark နှင့် long-term compatibility corpus ကို CI တွင် ထည့်ပါ။

> **Release gate:** အထက်ပါ P0 အားလုံးပြီးမြောက်ပြီး production commands များ၏ Rust/Cargo-free clean-machine transcript မရှိသေးလျှင် “fully self-hosted release” ဟု မကြေညာရ။ B4 contract `certified` သည် acceptance evidence ဖြစ်ပြီး public release claim အတွက် လိုအပ်သည့် documentation, platform artifact နှင့် operational proof အားလုံးကို အစားမထိုးပါ။

## 0။ အောင်မြင်မှုအဓိပ္ပာယ်နှင့် မပြောင်းလဲရမည့်စည်းမျဉ်း

### 0.1 Final target

B4 ပြည့်မြောက်သည်ဟု သတ်မှတ်ရန် အောက်ပါ command မျိုးသည် Rust/Cargo မသုံးဘဲ အလုပ်လုပ်ရမည်။

```text
zepa build
zepa test
zepa run main.zp
zepa package
zepa compiler rebuild
```

Compiler source, parser, type checker, IR, lowerer, VM/runtime boundary, package/build logic နှင့် standard-library contract တို့၏ semantic owner သည် Zepa ဖြစ်ရမည်။ Rust implementation သည် compatibility oracle, historical reference သို့မဟုတ် optional development tool အဖြစ်သာ ကျန်ရမည်။

### 0.2 မဖြစ်မနေလိုက်နာရမည့် စည်းမျဉ်းများ

| စည်းမျဉ်း | လိုက်နာရန် |
|---|---|
| Semantic single owner | Rule တစ်ခုကို Rust နှင့် Zepa နှစ်နေရာက သီးခြားဆုံးဖြတ်ခွင့် မရှိရ။ Canonical language specification က အဆုံးအဖြတ်ပေးရမည်။ |
| Differential verification | B1–B3 အတွင်း Zepa output ကို Rust reference နှင့် fixture အလိုက် နှိုင်းယှဉ်ရမည်။ |
| No hidden fallback | Zepa compiler မအောင်မြင်သည့်အခါ Rust evaluator/compiler ကို အလိုအလျောက် မခေါ်ရ။ Fallback ရှိပါက mode ကို အတိအလင်းပြရမည်။ |
| Deterministic output | Token, AST, typed IR, bytecode, diagnostic, package lock နှင့် rebuild artifact များကို deterministic ဖြစ်စေရမည်။ |
| Bounded runtime | Memory, recursion, task, I/O, process, network နှင့် output limits များကို specification နှင့် tests ထဲတွင် သတ်မှတ်ရမည်။ |
| Cross-platform contract | Linux, Windows, macOS တို့တွင် semantic behavior တူပြီး OS-specific limitation များကို သီးခြားမှတ်တမ်းတင်ရမည်။ |

## 1။ Phase 0 — Scope, specification နှင့် ownership ကို freeze လုပ်ခြင်း

ဤအဆင့်မပြီးမချင်း compiler implementation ကို အကြီးစားတိုးချဲ့ခြင်း မလုပ်ရ။ Specification မတည်ငြိမ်လျှင် Rust နှင့် Zepa parity ကို တိုင်းတာ၍ မရနိုင်ပါ။

### 1.1 Canonical language specification

- [ ] Syntax grammar ကို lexer, parser, statement, expression, function, class, module, generic, async နှင့် error syntax အလိုက် စုစည်းပါ။
- [ ] Operator precedence, associativity, indentation, newline, comment, Unicode identifier နှင့် literal rules များကို တစ်နေရာတည်းတွင် သတ်မှတ်ပါ။
- [ ] Value/type model ကို `none`, boolean, number, text, list, map, function, object, option/result နှင့် module အလိုက် သတ်မှတ်ပါ။
- [ ] Mutation, closure capture, scope, shadowing, return/break/continue, exception propagation နှင့် cleanup semantics များကို သတ်မှတ်ပါ။
- [ ] Module search path, import alias, cycle detection, package manifest, lockfile နှင့် registry behavior များကို normative rule အဖြစ် သတ်မှတ်ပါ။
- [ ] Async scheduling, poll budget, timeout, cancellation, join နှင့် blocking boundary များကို broad `async` syntax မတိုးမီ သတ်မှတ်ပါ။
- [ ] Rule တစ်ခုချင်းစီအတွက် `rule_id`, specification section, fixture path, status နှင့် owner ပါသော machine-readable index ပြုလုပ်ပါ။

**ပြီးမြောက်မှုစံ:** Public rule မည်သည့်တစ်ခုမျှ owner မဲ့မနေဘဲ specification rule တိုင်းသည် pass/reject fixture တစ်ခုနှင့် ချိတ်ထားရမည်။

### 1.2 Compatibility policy

- [ ] Legacy behavior ကို normative, compatible, deprecated, rejected, native-only ဟူ၍ အမျိုးအစားခွဲပါ။
- [ ] Rust reference နှင့် Zepa compiler ကွာခြားသည့် behavior တိုင်းအတွက် migration note နှင့် version policy ရေးပါ။
- [ ] Stable diagnostics အတွက် `ZEPA-*` code, severity, span, notes, help နှင့် exit status contract သတ်မှတ်ပါ။
- [ ] Specification change တစ်ခုတိုင်းအတွက် RFC, fixture update, changelog, migration guide နှင့် compatibility decision လိုအပ်သည့် workflow တည်ဆောက်ပါ။

## 2။ Phase 1 — B1 Zepa lexer ကို canonical လုပ်ခြင်း

လက်ရှိ `bootstrap/b1/lexer.zp` ကို candidate အဖြစ်မထားတော့ဘဲ real compiler pipeline ၏ ပထမဆုံး canonical stage အဖြစ် ပြောင်းရမည်။

### 2.1 Lexer implementation

- [ ] UTF-8 input reader နှင့် byte/character position conversion ကို Zepa ဖြင့် အကောင်အထည်ဖော်ပါ။
- [ ] Identifier, keyword, number, string, escape, comment, newline နှင့် indentation token များကို အကောင်အထည်ဖော်ပါ။
- [ ] Operators, delimiters, multi-character operators နှင့် malformed token recovery ကို အကောင်အထည်ဖော်ပါ။
- [ ] Every token တွင် byte offset, line, column, length နှင့် source file ID ပါသော span ထည့်ပါ။
- [ ] Invalid UTF-8, invalid character, unterminated string, overflow, indentation jump နှင့် unexpected EOF များအတွက် stable diagnostics ထုတ်ပါ။
- [ ] Lexer output ကို JSON/text canonical snapshot အဖြစ် serialize/deserialize လုပ်နိုင်စေပါ။

### 2.2 Lexer verification

- [ ] Existing lexer fixtures အားလုံးကို B1 runner ဖြင့် run ပါ။
- [ ] Rust lexer output နှင့် Zepa lexer output ကို token kind, lexeme, span, diagnostic အလိုက် compare ပါ။
- [ ] Unicode, deep indentation, long identifier, long string, numeric boundary နှင့် malformed corpus ထည့်ပါ။
- [ ] Fixed-seed fuzz runner ထည့်ပြီး failing seed နှင့် minimized input ကို archive လုပ်ပါ။
- [ ] Lexer သည် arbitrary malformed source တွင် panic မဖြစ်ကြောင်း CI gate ထည့်ပါ။

**Gate B1-Lexer:** Supported lexical grammar အားလုံးအတွက် Rust/Zepa token parity ရှိရမည်။ Zepa lexer သည် Rust lexer ကို runtime အတွင်း မခေါ်ရ။

## 3။ Phase 2 — B1 Zepa parser နှင့် AST ကို canonical လုပ်ခြင်း

### 3.1 Parser implementation

- [ ] Token cursor, lookahead, error recovery နှင့် synchronization points ကို Zepa ဖြင့် အပြီးသတ်ပါ။
- [ ] Declaration, assignment, function, class, module, import, conditional, loop, try/catch, raise နှင့် expression grammar များကို ထည့်ပါ။
- [ ] Calls, member access, indexing, list/map literal, generic syntax, grouped expression နှင့် precedence chain များကို အကောင်အထည်ဖော်ပါ။
- [ ] AST node တိုင်းတွင် source span နှင့် stable node kind ပါစေ။
- [ ] Parser error တစ်ကြိမ်တွင် လိုအပ်သလို multiple diagnostics ထုတ်နိုင်ပြီး recovery ပြီးနောက် arbitrary valid suffix ကို ဆက် parse နိုင်စေပါ။
- [ ] AST ကို canonical JSON/typed representation အဖြစ် ထုတ်ပြီး snapshot compare လုပ်နိုင်စေပါ။

### 3.2 Parser verification

- [ ] Existing parser fixtures အားလုံးကို Zepa parser ဖြင့် run ပါ။
- [ ] Rust AST နှင့် Zepa AST ကို normalized form ဖြင့် compare ပါ။
- [ ] Valid programs, rejected programs, nested blocks, deep nesting, recursive calls, Unicode နှင့် malformed recovery corpus ထည့်ပါ။
- [ ] Parser output ကို source formatting မပြောင်းဘဲ stable ဖြစ်ကြောင်းစစ်ပါ။
- [ ] Parse-only CLI mode (`zepa parse file.zp --json`) ထည့်ပါ။

**Gate B1-Parser:** Supported syntax အတွက် Rust/Zepa AST parity, stable diagnostics နှင့် no-panic property ပြည့်ရမည်။

## 4။ Phase 3 — Type system နှင့် semantic analyzer ကို Zepa-owned လုပ်ခြင်း

### 4.1 Type model

- [ ] Primitive, collection, function, object/class, alias, option/result နှင့် module types ကို canonical type representation အဖြစ် သတ်မှတ်ပါ။
- [ ] Type variables, generic parameter, constraints, substitution, unification နှင့် occurs-check ကို အကောင်အထည်ဖော်ပါ။
- [ ] Literal inference, collection inference, return inference နှင့် function parameter inference ကို သတ်မှတ်ပါ။
- [ ] Branch narrowing, loop fixpoint, mutation invalidation, assignment compatibility နှင့် closure capture checking ကို အကောင်အထည်ဖော်ပါ။
- [ ] Module export/import type checking နှင့် cross-module generic signature checking ထည့်ပါ။
- [ ] Type errors များကို stable code/span/expected/actual/help ပုံစံဖြင့် ထုတ်ပါ။

### 4.2 Typed IR

- [ ] AST မှ typed IR သို့ lowering contract သတ်မှတ်ပါ။
- [ ] Symbol ID, scope ID, type ID, module ID, source span နှင့် inferred signature metadata ထည့်ပါ။
- [ ] Typed IR schema ကို versioned JSON နှင့် binary/internal form နှစ်မျိုးထားပါ။
- [ ] Typed IR validation pass ထည့်ပြီး invalid IR ကို runtime သို့ မပို့ရ။
- [ ] Rust type checker မခေါ်ဘဲ B2 Zepa type checker တစ်ခုတည်းဖြင့် typed IR ထုတ်ပါ။

### 4.3 Type checker verification

- [ ] Positive/negative fixture တိုင်းကို expected type result သို့မဟုတ် expected diagnostic ဖြင့် သတ်မှတ်ပါ။
- [ ] Generic, option/result, nested collection, alias, class, imported module, loops နှင့် reassignment corpus ထည့်ပါ။
- [ ] Rust/Zepa normalized typed-IR parity report ထုတ်ပါ။
- [ ] Inference မရသော case များကို deterministic rejection ဖြင့် handle လုပ်ပါ။
- [ ] Type checking သည် source order နှင့် platform အလိုက် မပြောင်းကြောင်း စစ်ပါ။

**Gate B2:** `.zp → Zepa typed IR` ကို Rust မခေါ်ဘဲ ထုတ်နိုင်ပြီး accepted/rejected corpus အားလုံးတွင် semantic parity ရှိရမည်။

## 5။ Phase 4 — IR, lowering နှင့် executable representation

### 5.1 Intermediate representation

- [ ] Typed IR မှ executable IR သို့ explicit lowering stage ထည့်ပါ။
- [ ] Constants, local slots, global/module slots, functions, closures, calls, branches, loops, exceptions နှင့် cleanup blocks ကို IR instruction များဖြင့် သတ်မှတ်ပါ။
- [ ] Source map နှင့် debug metadata ထည့်ပါ။
- [ ] IR verifier ဖြင့် stack height, register/slot type, control-flow reachability နှင့် exception edge များ စစ်ပါ။
- [x] Existing B3 lowering gate ကို CI ထဲ ထည့်ပြီး `zepa.bytecode` schema version, arithmetic/control-flow lowering, VM handoff, deterministic observable output နှင့် deny-by-default unsupported call rejection ကို စစ်ဆေးနိုင်စေပါသည်။
- [ ] Bytecode/instruction format ကို full language အတွက် versioned, endian-independent, deterministic specification အဖြစ် freeze လုပ်ပါ။ Existing bounded gate သည် အပြည့်အစုံ specification ကို အစားမထိုးပါ။
- [x] Zepa-owned structured bytecode disassembler contract (`bootstrap/b3/disassembler.zp`) နှင့် CI gate ကို ထည့်ပြီး schema, instruction order, deterministic rendering နှင့် invalid-input diagnostics ကို စစ်ဆေးနိုင်စေပါသည်။
- [x] Native production CLI တွင် `zepa inspect --bytecode <file.json>` command ထည့်ပြီး valid artifact rendering နှင့် invalid kind/schema rejection smoke test ကို CI ထဲ ထည့်ထားပါသည်။
- [ ] Full-language disassembly output format, source/debug metadata နှင့် clean-machine release CLI proof ကို ဆက်ပြီး ပြည့်စုံစေပါ။

### 5.2 Lowering verification

- [ ] Every supported AST/typed-IR construct အတွက် lowering fixture ထည့်ပါ။
- [ ] Rust bytecode/reference execution နှင့် Zepa bytecode ကို normalized instruction/observable result အလိုက် compare ပါ။
- [ ] Invalid typed IR ကို safe diagnostic ဖြင့် reject လုပ်ပါ။
- [ ] Bytecode output ကို repeated build နှစ်ကြိမ်တွင် byte-for-byte တူစေရမည်။

## 6။ Phase 5 — Zepa-owned VM နှင့် runtime core

### 6.1 VM

- [ ] Instruction dispatch loop, call frame, local environment, return value နှင့် stack/slot management ကို Zepa ဖြင့် အကောင်အထည်ဖော်ပါ။
- [ ] Function call, closure, recursion, object method, class instance, field read/write နှင့် module initialization ထည့်ပါ။
- [ ] Branch, loop, break/continue, raise/try/catch နှင့် cleanup semantics ထည့်ပါ။
- [ ] Runtime error တွင် source span, stack trace, diagnostic code နှင့် deterministic message ပါစေ။
- [ ] Instruction budget, recursion limit, memory/value size limit နှင့် output limit ထည့်ပါ။
- [ ] VM state snapshot/debug step mode ထည့်ပါ။

### 6.2 Value/memory model

- [ ] Number, text, list, map, object, function, module နှင့် error value representation ကို language-level contract အဖြစ် သတ်မှတ်ပါ။
- [ ] Heap allocation, deallocation, object cycle, closure capture နှင့် field cleanup ကို Rust-specific API မဟုတ်ဘဲ language behavior အဖြစ် ဖော်ပြပါ။
- [ ] Reference counting, arena သို့မဟုတ် tracing GC တစ်ခုကို ရွေးပြီး rationale, limits နှင့် concurrency boundary ရေးပါ။
- [ ] Borrow conflict နှင့် invalid access ကို panic မဖြစ်စေဘဲ stable runtime error အဖြစ် ပြပါ။
- [ ] Heap statistics နှင့် memory-limit test fixture ထည့်ပါ။

### 6.3 VM verification

- [x] Existing B4 source-to-VM CI coverage သည် extended language, control flow, functions/recursion, loops/try-catch နှင့် malformed-pipeline safety fixtures များကို Zepa-owned pipeline ဖြင့် run စေပါသည်။
- [ ] `bootstrap/fixtures/vm` နှင့် core examples အားလုံးကို Zepa VM ဖြင့် run ပါ။
- [ ] Rust evaluator နှင့် observable result, stdout, stderr, exit code, raised value နှင့် diagnostic ကို compare ပါ။
- [ ] Repeated run တွင် result နှင့် diagnostics တူကြောင်း စစ်ပါ။
- [x] B2 flow-edge safety နှင့် generic recursive runtime gate များကို CI ထဲ ထည့်ပြီး branch/loop edge merge, complex guard safety, generic recursion limit နှင့် container acceptance ကို စစ်ဆေးနိုင်စေပါသည်။
- [ ] Resource exhaustion, malformed bytecode, deep recursion, object cycle နှင့် shutdown tests အပြည့်အစုံ ထည့်ပါ။

**Gate B3-VM:** Core language programs များကို Zepa compiler + Zepa VM တစ်ခုတည်းဖြင့် run နိုင်ပြီး Rust evaluator fallback မရှိရ။

## 7။ Phase 6 — Standard library နှင့် OS boundary ကို Rust-independent လုပ်ခြင်း

### 7.1 Standard-library contract

- [ ] Public API တစ်ခုချင်းစီအတွက် status (experimental/provisional/stable/deprecated/platform-specific) သတ်မှတ်ပါ။
- [ ] Input/output limits, timeout, cancellation, determinism, error codes နှင့် platform differences မှတ်တမ်းတင်ပါ။
- [ ] String, collection, math, time, JSON, filesystem, process, URL, HTTP, environment နှင့် config APIs များကို language-level interface အဖြစ် သတ်မှတ်ပါ။
- [ ] Runtime core နှင့် OS adapter ကို ခွဲပါ။ Compiler သည် OS-specific Rust module ကို တိုက်ရိုက်မသိရ။
- [ ] Minimal platform seed ABI သတ်မှတ်ပါ။ ဥပမာ file read/write, stdout/stderr, clock, process exit, memory allocation နှင့် socket boundary များ။

### 7.2 Runtime adapter

- [ ] POSIX adapter နှင့် Windows adapter ကို တစ်ခုချင်းစီ သတ်မှတ်ထားသော ABI ဖြင့် တည်ဆောက်ပါ။
- [ ] Path separator, permissions, newline, process group, signal, symlink နှင့် archive limitation များကို explicit behavior လုပ်ပါ။
- [ ] Network/process calls များအတွက် deadline, output bound, cancellation နှင့် child cleanup ထည့်ပါ။
- [ ] Sandbox/permission policy နှင့် capability list ကို runtime configuration အဖြစ် သတ်မှတ်ပါ။

**ပြီးမြောက်မှုစံ:** Application-level Zepa source သည် Rust crate API သို့မဟုတ် Cargo dependency ကို မမြင်ရ။

## 8။ Phase 7 — Module, package, registry နှင့် build system ကို Zepa-owned လုပ်ခြင်း

- [ ] `zepa.toml` schema, workspace, module root, entry list နှင့် target profile ကို specification အဖြစ် freeze လုပ်ပါ။
- [ ] Deterministic module resolver, duplicate detection, missing import, cycle report နှင့် alias resolution ကို Zepa ဖြင့် အကောင်အထည်ဖော်ပါ။
- [ ] Lockfile parser/writer, checksum verification, offline mode, dependency graph နှင့် cache layout ထည့်ပါ။
- [ ] `zepa build`, `zepa test`, `zepa run`, `zepa fmt`, `zepa check`, `zepa package` commands များကို Zepa toolchain ဖြင့် အကောင်အထည်ဖော်ပါ။
- [ ] Registry transport, authentication, signature, version selection, download bound နှင့် failure diagnostics ကို contract လုပ်ပါ။
- [ ] Build graph ကို deterministic topological order ဖြင့် run ပါ။
- [ ] Source-to-artifact provenance ထည့်ပြီး compiler version, target, input hashes နှင့် dependency hashes မှတ်တမ်းတင်ပါ။
- [ ] Cargo/Rust မရှိသော clean container တွင် sample project build ပြီး run နိုင်ကြောင်း စစ်ပါ။

## 9။ Phase 8 — Formatter, LSP နှင့် developer tooling

- [ ] Canonical Zepa parser ကို formatter, LSP, syntax highlighter နှင့် test runner တို့အားလုံး share လုပ်စေပါ။
- [ ] Formatter သည် parse/format/parse လုပ်ပြီး semantic AST မပြောင်းကြောင်း စစ်ပါ။
- [ ] LSP တွင် diagnostics, completion, hover, definition, references, rename, document symbols, workspace symbols နှင့် semantic tokens ထည့်ပါ။
- [ ] Imported-but-unopened module, generic signature, nested range, async boundary နှင့် source span conversion fixture များထည့်ပါ။
- [ ] VS Code extension သည် Rust parser သို့မဟုတ် duplicated grammar မသုံးရ။
- [ ] CLI/LSP diagnostic code နှင့် range conversion ကို တစ်နေရာတည်းက ပိုင်ဆိုင်စေပါ။

## 10။ Phase 9 — Self-hosting bootstrap chain

### 10.1 Seed compiler

- [ ] Platform seed ၏ အဓိက capability များ၊ executable format နှင့် supported target များကို သတ်မှတ်ပါ။
- [ ] Seed compiler သည် B1 lexer/parser ကို load/run လုပ်နိုင်ရမည်။
- [ ] Seed compiler သည် B2 type checker နှင့် typed IR ကို load/run လုပ်နိုင်ရမည်။
- [ ] Seed compiler သည် B3 lowerer/VM/build/package stages ကို load/run လုပ်နိုင်ရမည်။
- [ ] Seed မှထုတ်သော compiler သည် မိမိ Zepa compiler source ကို compile လုပ်နိုင်ရမည်။

### 10.2 Rebuild proof

- [ ] Clean machine/container တစ်ခုတွင် seed artifact နှင့် Zepa source သာဖြင့် compiler build လုပ်ပါ။
- [ ] First build output ကို second build ဖြင့် ပြန် compile လုပ်ပါ။
- [ ] Compiler executable hash, bytecode, embedded stdlib, package lock နှင့် semantic test digest များ compare ပါ။
- [ ] Hash မတူပါက reproducibility report ထုတ်ပြီး nondeterministic source ကို ပြင်ပါ။
- [ ] Rust/Cargo မရှိသော environment တွင် B4 rebuild ကို run ပါ။
- [ ] Linux x86_64, Windows x86_64 နှင့် macOS ARM64 အတွက် target verification ပြုလုပ်ပါ။

**Gate B4:** Zepa compiler သည် documented platform seed ဖြင့် မိမိ Zepa source ကို ပြန် buildနိုင်ပြီး final user build path တွင် Rust မလိုတော့ရ။

## 11။ Phase 10 — Rust dependency ဖယ်ရှားခြင်းနှင့် release

- [ ] End-user installer/image မှ Rust toolchain, Cargo နှင့် native Rust compiler requirement ဖယ်ရှားပါ။
- [ ] Runtime/compiler source tree တွင် Rust implementation ကို `reference/` သို့မဟုတ် `legacy/` အဖြစ် သီးခြားခွဲပါ။
- [ ] CI ကို `zepa test` နှင့် `zepa compiler rebuild` ကို primary gate လုပ်ပြီး Rust test ကို compatibility-only gate လုပ်ပါ။
- [ ] Dependency scanner ဖြင့် release artifact ထဲတွင် Rust/Cargo မပါကြောင်း စစ်ပါ။
- [ ] Reproducible archive, checksum, signature, SBOM, provenance နှင့် rollback procedure ထည့်ပါ။
- [ ] Release notes တွင် B4/self-hosted claim ကို rebuild evidence နှင့်သာ ပြုလုပ်ပါ။
- [ ] Rust reference ကို မည်သည့် version အထိ ထိန်းသိမ်းမည်၊ မည်သည့် release တွင် archive လုပ်မည်ကို သတ်မှတ်ပါ။

## 12။ Test နှင့် CI matrix

| Test layer | စစ်ရမည့်အရာ | Gate |
|---|---|---|
| Lexer | Token, span, malformed input, Unicode, indentation | B1 |
| Parser | AST, precedence, recovery, diagnostics | B1 |
| Type checker | Inference, generics, modules, flow, mutation | B2 |
| IR | Typed IR validity, lowering, deterministic serialization | B2/B3 |
| VM | Calls, closures, objects, exceptions, limits | B3 |
| Stdlib | I/O bounds, errors, determinism, platform behavior | B3 |
| Package | Manifest, lockfile, checksum, offline build | B3/B4 |
| Tooling | Formatter/LSP/VS Code parity | B3 |
| Bootstrap | Seed build, self-rebuild, artifact comparison | B4 |
| Security | Fuzz, malformed data, path traversal, resource exhaustion | Every release |

CI တွင် Linux, Windows, macOS; debug/release; clean/no-Rust environment; fixed-seed replay; formatting; lint; documentation link check; package reproducibility နှင့် bootstrap rebuild job များ ထည့်ရမည်။

## 13။ လုပ်ဆောင်ရမည့် အစဉ်တို

1. Specification နှင့် ownership index ကို freeze လုပ်ပါ။
2. B1 lexer ကို Zepa ဖြင့်ပြီး differential tests ဖြတ်ပါ။
3. B1 parser/AST ကို Zepa ဖြင့်ပြီး differential tests ဖြတ်ပါ။
4. B2 type checker/typed IR ကို Rust မခေါ်ဘဲ canonical လုပ်ပါ။
5. B3 lowering နှင့် executable IR ကို versioned လုပ်ပါ။
6. B3 VM/runtime core ကို Zepa ဖြင့် run နိုင်အောင်လုပ်ပါ။
7. Standard library နှင့် platform ABI ကို language contract အဖြစ် ခွဲပါ။
8. Module/package/registry/build commands ကို Zepa-owned လုပ်ပါ။
9. Formatter/LSP/tooling ကို canonical parser နှင့် ချိတ်ပါ။
10. Platform seed ဖြင့် compiler ကို bootstrap လုပ်ပါ။
11. Compiler source ကို မိမိ compiler ဖြင့် ပြန် buildပြီး deterministic compare လုပ်ပါ။
12. Rust/Cargo မရှိသော clean environment နှင့် target သုံးမျိုးတွင် release verify လုပ်ပါ။
13. Rust implementation ကို reference-only အဖြစ် ခွဲပြီး B4 self-hosted release ထုတ်ပါ။

## 14။ မပြီးသေးကြောင်း သတ်မှတ်ရမည့် အချက်များ

အောက်ပါအရာတစ်ခုခုရှိနေသေးပါက Zepa ကို fully Rust-independent ဟု မကြေညာရ။

- Zepa parser/type checker/VM သည် Rust implementation ကို hidden fallback အဖြစ် ခေါ်နေခြင်း။
- `zepa build` သည် Cargo သို့မဟုတ် Rust compiler ကို လိုနေခြင်း။
- Standard library semantics ကို Rust module ၏ undocumented behavior က ဆုံးဖြတ်နေခြင်း။
- Self-rebuild သည် sample program အနည်းငယ်သာဖြစ်ပြီး compiler source အပြည့်ကို မပြန် buildနိုင်ခြင်း။
- Clean machine တွင် seed, Zepa source နှင့် documented platform capability များဖြင့် build မဖြစ်ခြင်း။
- Rebuild output သည် deterministic မဖြစ်ခြင်း။
- Windows/macOS target တွင် semantic parity နှင့် artifact verification မရှိခြင်း။

## References

[1]: ../bootstrap/contracts/BOOTSTRAP_CONTRACT_MM.md "Zepa Bootstrap Contract"
[2]: ../bootstrap/contracts/B4_RUST_FREE_FULL_LANGUAGE_CONTRACT.toml "B4 Rust-Free Full-Language Contract"
[3]: ../bootstrap/contracts/B4_ACCEPTANCE.tsv "B4 Acceptance Matrix"

- [Zepa repository](https://github.com/hidecard/zepa)
- [B0 Baseline Freeze](../bootstrap/BASELINE_B0.md)
- [Bootstrap Contract](../bootstrap/contracts/BOOTSTRAP_CONTRACT_MM.md)
- [Bootstrap source tree](../bootstrap/)
- [Current language status](CURRENT_STATUS_MM.md)
- [Existing Burmese TODO](TODO_ZEPA_MM.md)
