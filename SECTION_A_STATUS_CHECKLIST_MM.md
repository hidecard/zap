# Zepa Section A — လက်ရှိ Status Checklist

**နောက်ဆုံးစစ်ဆေးမှု:** `master` @ `f88fc8f` / re-review 2026-08-30 via static source inspection of candidate modules (`bootstrap/b1|/b2|/b3|/b4`). Differential verifiers (scripts/bootstrap/verify_*.sh) **မြင်သာမရပါ** — ဤ environment တွင် Rust toolchain မရှိပဲ network လည်း ပိတ်ထား၍ native build မရနိုင်၊ ရရှိထားသော prebuilt `zepa 2.0.2` binary သည် repo ၏ project-root module resolution နှင့် function-return-type semantics နှင့် မကိုက်ညီပါ။ ထို့ကြောင့် `[x]` claims များကို re-execute မလုပ်ဘဲ committed source/CI evidence အပေါ် သာ အခြေခံထားသည်။

**Contract status:** B0 — native Rust reference owner; `self_hosted = false`

**အဓိပ္ပါယ်:** `[x]` သည် bounded/provisional gate သို့မဟုတ် foundation evidence ပြီးစီးခြင်းကို ဆိုလိုသည်။ `[ ]` သည် checklist တွင် သတ်မှတ်ထားသည့် full/general/ownership acceptance မပြီးသေးခြင်းကို ဆိုလိုသည်။

## Compiler နှင့် Self-hosting

- [ ] **Complete type inference** — recursive AST flow၊ nested scope graph၊ branch-local merge၊ loop fixpoint၊ call-cycle နှင့် recursive type-unification foundations ထည့်ထားသော်လည်း full AST-driven graph construction၊ branch path completeness၊ mutation convergence နှင့် flow-sensitive inference မပြီးသေးပါ။

- [ ] **Broader basic-type inference** — environment-aware inference သည် explicit number/text/bool/none၊ arithmetic၊ comparison၊ logical၊ nested list/map နှင့် index paths ကို တိုးချဲ့ support လုပ်ထားသော်လည်း real-world arbitrary expression coverage နှင့် complete reference parity မပြီးသေးပါ။

- [ ] **Generic declarations** — function signature/call-site substitution၊ depth-aware nested map/list return substitution၊ parameter-specific bounds၊ recursive unification၊ generic type-alias node၊ end-to-end foundation နှင့် bounded runtime-container/recursive-call verifier ရှိသော်လည်း language-level generic semantics၊ full bounds/unification နှင့် arbitrary call inference မပြီးသေးပါ။

- [ ] **Complete collection inference** — recursive AST list/map collection typing သည် collection entries အားလုံးကို စစ်ဆေးပြီး nested wrapper/index inference ကို အသုံးပြုနိုင်ပြီဖြစ်သော်လည်း arbitrary heterogeneous collection diagnostics နှင့် full parser/typechecker integration မပြီးသေးပါ။

- [ ] **Nested map/deeper nested inference** — nested list/map/index decomposition၊ environment-aware collection iteration နှင့် recursive container element extraction ကို ၁၅-case verifier ဖြင့် pass ထားသော်လည်း arbitrary program-wide environment propagation မပြီးသေးပါ။

- [ ] **Compound type guards** — recursive guard AST သည် `and`/`or` short-circuit path များအတွက် true/false environment merge ကို ၈-case verifier ဖြင့် pass ထားသော်လည်း arbitrary parser-derived guard expressions နှင့် complete reference parity မပြီးသေးပါ။

- [ ] **Loop mutation analysis** — loop exit environment၊ multi-name reassignment invalidation နှင့် parent scope restoration contract များ ထည့်ပြီး flow-sensitive regressions pass ထားသော်လည်း arbitrary loop CFG transfer၊ nested-loop convergence နှင့် complete reference parity မပြီးသေးပါ။

- [x] **Reassignment invalidation — bounded candidate slice** — stale narrowing invalidation ကို candidate တွင် ထည့်ထားသည်။

- [ ] **Arbitrary-program parser coverage** — mixed top-level sequence အတွင်း block header တွေ့ပါက indentation parser သို့ route ပြောင်းခြင်း၊ typed/untyped declaration parsing၊ decimal-preserving numeric tokenization၊ `not` tokenization၊ generic function parameter/body route၊ generic class member/method route၊ declaration-route ၆-case verifier၊ nested assignment/block span parity နှင့် native-compatible positional/named (`name = value`) call-argument AST route ကို တိုးချဲ့ပြီး B1 lexer/parser-diagnostic regressions နှင့် native differential matrix ၁၈ fixtures pass ထားသော်လည်း all grammar forms နှင့် arbitrary mixed top-level sequences အတွက် full parser ownership မပြီးသေးပါ။

- [ ] **Full diagnostic parity** — native reference parser/diagnostic/typed-IR fixtures ၁၈ ခုအတွက် repeated byte-determinism နှင့် schema differential matrix pass ထားသော်လည်း Zepa candidate နှင့် field-by-field full parity မပြီးသေးပါ။

- [ ] **General typed-IR production** — declaration/list/map emission၊ list/index disambiguation၊ generic type-alias node၊ generic/function metadata၊ arithmetic/comparison/logical binary expression၊ unary `not`၊ short-circuit `and/or` jump sequence၊ positional/named multi-argument calls၊ index/member/await/propagate expression nodes၊ multiline mixed-program route၊ return/say/raise/if/while/for payload metadata၊ mutable assignment store၊ loop `break`/`continue` placeholders နှင့် recursive call/control-flow lowering foundation ကို တိုးချဲ့ပြီး 100+ generic/type assertions၊ expression regressions၊ named-argument ၆ cases၊ lexer/parser/typecheck/typed-IR artifact assembly ၁၂ cases နှင့် expanded Typed-IR → canonical bytecode → Zepa VM mutation/branch gate pass ထားသော်လည်း arbitrary blocks၊ nested loop context propagation နှင့် complete bytecode integration မပြီးသေးပါ။

- [x] **AST expression-to-type bridge — bounded foundation** — literal၊ unary၊ binary၊ list နှင့် empty-list AST node များအတွက် node-kind-based inference gate pass; environment-aware arbitrary expression inference မပြီးသေးပါ။

- [ ] **Zepa-owned package/build pipeline** — Zepa-written manifest validation၊ lock dependency matching၊ duplicate rejection၊ exact lock coverage၊ required artifact-kind/package/target validation၊ offline contract နှင့် deterministic serialized manifest foundation များကို တိုးချဲ့ပြီး B3/B4 regressions pass ထားသော်လည်း actual compiler artifact production နှင့် native Rust ownership transfer မပြီးသေးပါ။

- [ ] **Zepa-owned VM execution** — Zepa-written VM သည် immutable local environment အပေါ် `load`/`store`၊ arbitrary stack-depth pop၊ empty-stack `stack_underflow` result၊ VM-state error propagation၊ arithmetic၊ comparison၊ logical၊ unary `not` နှင့် short-circuit `jump_if_true`/`jump_if_false` opcodes၊ deterministic `call` (`identity`/`abs`)၊ `jump`၊ `dup`၊ `pop` semantics များကို B3 gates ဖြင့် pass ထားပြီး Typed-IR → canonical bytecode → VM mutation loop၊ comparison branch၊ logical short-circuit RHS skip၊ call၊ `break`/`continue` နှင့် failure paths ကို expanded verifier ဖြင့် စစ်ဆေးထားသော်လည်း full bytecode instruction set၊ arbitrary compiler-generated bytecode နှင့် native VM ownership transfer မပြီးသေးပါ။

- [ ] **Platform-seed acceptance** — Zepa-written runner contract သည် clock/console/file/memory ကို allow၊ network/process ကို deny ပြီး stage ownership၊ structural validity၊ deterministic produced-artifact handoff၊ input-kind checked stage execution၊ multi-stage plan execution/digest-count rejection နှင့် source→lexer→parser→typecheck→typed-IR→bytecode→VM stage chain ကို စစ်ဆေးကာ runner ၁၅ နှင့် seed-pipeline ၁၂ cases pass ထားသော်လည်း status သည် `contract_only` ဖြစ်ပြီး bootstrap output ကို platform seed မှ self-build/run လုပ်နိုင်ကြောင်း မပြနိုင်သေးပါ။

- [ ] **Full B4 self-hosting** — မရသေးပါ။ Runner contract၊ source-to-VM seed-pipeline ၁၂ cases၊ bounded source-to-bytecode-to-VM ၁၀ cases၊ bounded source self-rebuild/identical VM output evidence၊ canonical rebuild-manifest byte comparison ၆ cases နှင့် compiler-artifact two-pass equality/mismatch verifier ၈ cases pass ထားသော်လည်း compiler support သည် bounded slice သာဖြစ်ပြီး comparison သည် bounded candidate artifacts အပေါ်သာဖြစ်ကာ `native_independent=false` နှင့် `contract_only` အခြေအနေကို verifier က အတည်ပြုထားဆဲဖြစ်ကာ actual arbitrary Zepa compiler self-rebuild မရှိသေးပါ။

## ပြီးစီး/အထောက်အထားရှိသော parser နှင့် foundation gates

- [x] B1 lexer candidate differential corpus — provisional.

- [x] Function/loop/class AST fixtures — provisional reference parity.

- [x] Nested/multi-argument call fixtures — three positional argumentsအထိ bounded support.

- [x] Parenthesized/nested expression fixtures — bounded precedence/span support.

- [x] Nested `for/if` နှင့် `while/if/else/break/continue` fixtures — bounded reference parity.

- [x] Invalid indentation diagnostic — two-space malformed indentation is rejected with reference-matching diagnostic.

- [x] Mixed top-level simple statement sequence — declarations and `say` statements use the append-backed flat sequence path.

- [x] Nested class method body — bounded class member function and return body reference parity.

- [x] Simple while block — `while ready:` with `break` body reference parity.

- [x] Deep mixed nested block — `for/if/while/continue` recursive AST reference parity.

- [x] Four-argument call — nested/top-level comma splitting supports four positional arguments.

- [x] Parenthesized unary `not` — precedence and grouped operand AST parity.

- [x] Nested assignment block — `while` body declaration plus reassignment AST parity.

- [x] Mixed recursive top-level sequence — nested call, `say`, and parenthesized declaration in one flat sequence.

- [x] Append-backed flat declaration sequence — native `append(list, value)` builtin နှင့် bounded parser path ထည့်ထားသည်။

- [x] Immutable line-cursor foundation — parser sequence traversal သည် cursor state၊ peek၊ advance နှင့် EOF checks ကို အသုံးပြုသည်။

- [x] Structural indentation foundation — indentation width၊ one-level transition validation နှင့် line-aware unexpected indentation diagnostic ထည့်ထားသည်။

- [x] Unexpected multi-level indentation fixture — one-level jump violation ကို line-aware diagnostic ဖြင့် differential corpus ထဲတွင် စစ်ဆေးထားသည်။

- [x] History-backed indentation stack — stack level history နှင့် depth pointer ဖြင့် valid prior-level dedent၊ inconsistent dedent နှင့် one-level jump ကို စစ်ဆေးနိုင်သည်။

- [x] Recursive block parser foundation — cursor-based `parse_block_from` သည် nested `if`/`for`/`while` body နှင့် sibling statements များကို arbitrary-depth bounded cases အတွက် စုစည်းနိုင်သည်။

- [x] `if/else` body ownership — same-level `else:` နှင့် indented body ကို recursive block result အဖြစ် attach လုပ်နိုင်သည်။

- [x] `elif/else` chain lowering — bounded chain ကို nested `if` representation သို့ ပြောင်းပြီး final `else` body ကို ထိန်းသိမ်းနိုင်သည်။

- [x] Missing-block diagnostics — `if`/`elif`/`else` header များတွင် indented body မရှိပါက stable syntax diagnostic ပြနိုင်သည်။

- [x] Generic loop-control statements — recursive block path သည် `break` နှင့် `continue` ကို statement AST node များအဖြစ် ထုတ်ပေးနိုင်သည်။

- [x] Generic top-level control-flow route — bounded `for`/`while` programs များကို recursive block parser သို့ ချိတ်ဆက်ထားသည်။

- [x] Boolean expression inference slice — unary `not`, comparison matrix, and logical `and/or` expressions infer as `bool` in the candidate.

- [x] Arithmetic expression inference slice — parenthesized expressions, unary negation, subtraction, division, and remainder infer numeric types for compatible operands.

- [x] Compound `is_option_none(...) and ...` guard — bounded true-branch narrowing to `none` with existing else-branch restoration.

- [x] Flat sequence final-line handling — sentinel normalization preserves the last statement when source has no trailing newline.

- [x] B0/B1/B2/VM regression scripts — နောက်ဆုံး consolidated run တွင် pass.

- [x] B1 token cursor foundation verifier — immutable cursor နှင့် indentation relation matrix automated gate pass.

- [x] B2 AST expression bridge verifier — parser-shaped expression nodes ၆ မျိုးအတွက် deterministic type outputs pass.

- [x] Environment-aware AST inference foundation — name lookup၊ arithmetic၊ homogeneous list နှင့် map key/value types များကို explicit environment မှ ခန့်မှန်းနိုင်သည်။

- [x] Generic declaration metadata foundation — generic parameter extraction၊ canonical function name၊ duplicate/invalid parameter validation နှင့် nested list/map/option/result substitution ကို စစ်ဆေးနိုင်သည်။

- [x] Environment-aware recursive inference — explicit environment မှ name၊ unary၊ binary၊ homogeneous collection နှင့် generic identity call များကို recursive AST အဖြစ် ခန့်မှန်းနိုင်သည်။

- [x] Nested collection/index inference foundation — nested list indexing နှင့် key-compatible map indexing အတွက် element/value type ပြန်လည်ခန့်မှန်းနိုင်သည်။

- [x] Multi-parameter generic substitution foundation — `T`/`U` စသည့် parameter များကို nested return wrapper ထဲသို့ instantiate လုပ်နိုင်ပြီး simple constraint check ပြုလုပ်နိုင်သည်။

- [x] Function signature environment foundation — typed/generic parameter lists၊ canonical function name၊ return annotation နှင့် `where` constraint metadata ကို candidate အဖြစ် ဖတ်နိုင်သည်။

- [x] Function call-site inference foundation — typed arguments၊ generic substitution၊ arity mismatch၊ argument mismatch နှင့် unknown-function result များကို ခွဲခြားနိုင်သည်။

- [x] Nested function-call inference foundation — AST call arguments အတွင်း nested call return types ကို outer call ၏ argument types အဖြစ် ဆက်လက်အသုံးပြုနိုင်သည်။

- [x] Function return-type compatibility foundation — inferred return AST type နှင့် expected return annotation ကို စစ်ဆေးနိုင်သည်။

- [x] Function-body symbol environment foundation — typed parameters နှင့် local bindings များကို ordered environment အဖြစ် စုစည်းပြီး shadowing lookup support ပါဝင်သည်။

- [x] Branch environment merge foundation — same-type branch bindings ကို ထိန်းသိမ်းပြီး divergent branch types ကို `any` သို့ widen လုပ်နိုင်သည်။

- [x] Nested scope expression inference foundation — merged/function environments ကို name၊ collection၊ index နှင့် return inference ထဲသို့ ဆက်လက်အသုံးပြုနိုင်သည်။

- [x] Program-wide symbol graph collection foundation — module functions၊ function parameters နှင့် module/function-local declarations များကို kind/type/scope metadata ဖြင့် စုစည်းနိုင်သည်။

- [x] Program symbol lookup/update foundation — deterministic last-binding lookup၊ reassignment shadow binding နှင့် unknown-symbol fallback ကို စစ်ဆေးနိုင်သည်။

- [x] Loop mutation update foundation — unchanged body types preserve bindings၊ changed body types widen mutated names to `any` အဖြစ် ပြန်လည်သတ်မှတ်နိုင်သည်။

- [x] Call graph propagation foundation — function call edges ကို caller/callee/return type metadata ဖြင့် စုစည်းပြီး typed/generic/error results များကို edge graph ထဲသို့ ဖြန့်နိုင်သည်။

- [x] B2 loop/call-graph ၁၀-case verifier — mutation preservation/widening နှင့် call return/constraint/error propagation cases pass.

- [x] Loop iteration fixpoint foundation — repeated mutation update သည် stable type သို့ converge လုပ်နိုင်ပြီး divergent update ကို `any` သို့ ထိန်းသိမ်းနိုင်သည်။

- [x] Call graph cycle foundation — self-recursion၊ mutual recursion နှင့် acyclic graph များကို cycle kind အဖြစ် ခွဲခြားနိုင်သည်။

- [x] B2 loop-fixpoint/cycle ၁၀-case verifier — stable/divergent mutation၊ self-cycle၊ mutual-cycle နှင့် acyclic graph cases pass.

- [x] Recursive type unification foundation — scalar၊ list၊ map၊ option၊ result wrapper များကို nested type အဖြစ် unify လုပ်နိုင်ပြီး `any` wildcard နှင့် generic parameter matching ပါဝင်သည်။

- [x] B2 type-unification ၁၀-case verifier — recursive wrapper၊ map key/value၊ wildcard နှင့် generic cases pass.

- [x] Section A next-50 consolidated acceptance — inference၊ function/call၊ nested scope၊ scope exit၊ loop fixpoint နှင့် call-cycle စုစုပေါင်း ၅၀ focused cases pass.

- [x] Recursive AST environment inference foundation — recursive list/map collection typing၊ function-aware call typing နှင့် program expression type propagation ကို candidate API များဖြင့် စစ်ဆေးနိုင်သည်။

- [x] Generic type-container foundation — recursive wrapper parsing၊ scalar/list/map/option/result validity၊ element/value/key extraction နှင့် container instantiation ကို စစ်ဆေးနိုင်သည်။

- [x] Section A type-inference/symbol-graph ၁၀၀-case family acceptance — type unification၊ function/call၊ nested scopes၊ scope exit၊ loop fixpoint၊ call cycles၊ program graph နှင့် candidate differential families pass.

- [x] Section A generic/type-container ၁၀၀-case family acceptance — generic/type၊ recursive unification၊ function call၊ typed-IR metadata၊ scope/call graph support နှင့် candidate differential families pass.

- [x] Function-aware AST flow foundation — environment-aware binary/list/map inference၊ nested function-call return inference နှင့် program expression type sequence propagation ကို candidate API များဖြင့် စစ်ဆေးနိုင်သည်။

- [x] Multiple generic bounds foundation — `where T: number and U: text` ကဲ့သို့ parameter-specific bounds များကို parse/check လုပ်နိုင်ပြီး instantiated return container type ကို ထုတ်နိုင်သည်။

- [x] Generic type declaration foundation — `type Pair<T,U> = map<T,list<U>>` metadata၊ nested container instantiation၊ generic arity error နှင့် duplicate parameter validation ကို စစ်ဆေးနိုင်သည်.

- [x] B2 generic-bounds/type-declaration acceptance — bounds ၁၀ cases နှင့် generic type declaration ၁၀ cases pass.

- [x] Generic declaration end-to-end foundation — generic function signature၊ parameter-specific bounds၊ generic type alias metadata၊ nested container instantiation နှင့် typed-IR type-alias node ကို end-to-end စစ်ဆေးနိုင်သည်။

- [x] B2 generic end-to-end ၁၀-case verifier — parser/typechecker/typed-IR generic declaration and call integration cases pass.

- [x] B2 program symbol graph verifier — function/module symbols၊ parameter/local scopes၊ declaration types၊ reassignment update နှင့် missing symbol cases pass.

- [x] B2 scope/branch ၁၀-case verifier — parameter/local lookup၊ shadowing၊ divergent/same merge၊ missing lookup နှင့် return compatibility cases pass.

- [x] Arbitrary nested scope graph foundation — module/function/branch/loop scope nodes၊ parent fallback lookup နှင့် deep nested symbol resolution ကို စစ်ဆေးနိုင်သည်။

- [x] Branch-local declaration merge foundation — branch နှစ်ဖက်လုံးတွင် ရှိသော local declarations များကို same-type preserve၊ divergent-type widen အဖြစ် merge လုပ်နိုင်သည်။

- [x] B2 nested-scope/branch-merge ၁၀-case verifier — deep parent fallback၊ branch-local presence၊ shadowing နှင့် missing-symbol isolation cases pass.

- [x] Branch path-sensitive merge foundation — fallthrough/fallthrough merge၊ one-sided return path၊ both-sided return path နှင့် divergent type widening ကို ခွဲခြားနိုင်သည်။

- [x] Scope-exit restoration foundation — child scope ထဲမှ local binding များကို parent environment သို့ ပြန်မပေါက်စေဘဲ snapshot/restore/enter/exit helpers ဖြင့် ထိန်းချုပ်နိုင်သည်။

- [x] B2 scope-exit ၁၀-case verifier — branch merge path နှင့် scope restoration cases pass.

- [x] Typed-IR multi-declaration foundation — multi-line annotated declarations များကို line-aware declaration nodes အဖြစ် စုစည်းပြီး list/map literal inferred types ထည့်သွင်းနိုင်သည်။

- [x] Typed-IR generic metadata foundation — generic function name၊ type parameters နှင့် return type metadata ကို candidate IR helper အဖြစ် ထုတ်နိုင်သည်။

- [x] B2 function/call inference verifier — signature၊ typed call၊ generic call၊ nested call၊ arity/type/unknown/constraint diagnostics နှင့် return compatibility စုစုပေါင်း ၁၃ cases pass.

- [x] B2 Type/Generic ၁၅-case verifier — environment inference၊ nested collection/indexing၊ generic metadata၊ validation၊ substitution နှင့် simple constraints cases pass.

- [x] B2 typed-IR/generic ၁၀-case verifier — multi-declaration emission၊ collection inferred types၊ source spans နှင့် generic metadata cases pass.

- [x] B1 unexpected indentation differential — multi-level indentation jump fixture နှင့် reference diagnostic pass.

- [x] B1 recursive block ၁၀-case verifier — nested branch/loop ownership၊ sibling dedent နှင့် generic `if` entrypoint cases pass.

- [x] B1 branch-chain ၁၀-case verifier — `if/elif/else` ownership၊ valid/inconsistent dedent နှင့် missing-body diagnostics pass.

- [x] B1 generic control-flow ၁၀-case verifier — recursive `for`/`while`/`if`၊ `break`/`continue` နှင့် indentation diagnostics pass.

- [x] `while ... else` unsupported-syntax detection — `parse_or_diagnostics` သည် `while ... else:` header ကို `ZEPA-SYNTAX-001` (unsupported 'while ... else' syntax) diagnostic အဖြစ် ငြင်းပယ်သည်။ Valid `while` loop (else မပါ) variants များ ဆက်လက် supported ဖြစ်သည်။ (foundation; full loop-else matrix pending toolchain verification.)

- [x] Token-span-derived indentation stack — `parser.zp` တွင် `token_line_columns` / `token_indentation_diagnostic` ကို ထည့်ပြီး token `span.line`/`span.column` မှ ပထမ token column ဖြင့် indentation levels တည်ဆောက်သည် (existing `indentation_stack_find` ကို reuse)။ ၎င်းကို `parse_or_diagnostics` တွင် line-based check မတွေ့ပါက secondary diagnostic အဖြစ် ချိတ်ဆက်ထားသည် (existing line-based path ကို မထိဘဲ arbitrary-depth invalid/jump/inconsistent-dedent ကို broaden လုပ်သည်)။ (foundation; full token-native ownership နှင့် all grammar interaction pending.)

- [x] Mixed-top-level / arbitrary-depth / invalid-indentation fixtures — `bootstrap/fixtures/parser/{mixed_top_level_statements,arbitrary_deep_indentation,invalid_indentation_jump,while_else_syntax,while_without_else,arbitrary_nested_blocks_complex}.zp` ကို candidate fixtures အဖြစ် ထည့်ထားသည်။ `invalid_indentation_jump.zp` ကို စစ်မှန်သော ၂-level indentation jump (0/4/12) အဖြစ် ပြင်ဆင်ပြီး။ `scripts/bootstrap/verify_b1_arbitrary_blocks.sh` ကို containment-based candidate assertions (while-else unsupported၊ invalid jump rejected၊ arbitrary/mixed parse to AST) ဖြင့် ထည့်ပြီး၊ CI နှင့် `make test` သို့ ချိတ်ထားသည်။ ဤ gate သည် Rust-reference differential parity claim မဟုတ်သေးပါ။ Verifier run သည် toolchain ရရှိမှသာ ပြေးနိုင်မည် (offline environment constraint).

- [x] Non-Rust VM host (execution layer) — `host/zepa-vm-host/run.py` သည် `bootstrap/b3/vm.zp` (`vm_run`/`vm_step`) ၏ faithful Python re-implementation ဖြစ်ပြီး Zepa compiler (`bootstrap/b4/compiler_driver.zp` → `driver_execute_owned_pipeline`) ထုတ်ပေးသော bytecode ကို Rust reference မပါဘဲ execute လုပ်နိုင်သည်။ `const`/`store`/`load`/`dup`/`pop`/`not`/`print`/`halt`၊ `add`..`or` binary ops၊ `jump`/`jump_if_true`/`jump_if_false`၊ `function_def`/`call`/`return_value`/`return_none` နှင့် object field load/store (path)၊ `class_def`/`trait_def`၊ method dispatch with C3 MRO၊ `super_call`၊ `try_begin`/`try_end`/`raise` handlers တို့ကို ပံ့ပိုးပြီး self-test (Python ဖြင့် run ရနိုင်) pass ထားသည် (class constructor + field + method call၊ try/raise caught အပါအဝင်)။ Rust မပါဘဲ Zepa bytecode execute လုပ်နိုင်သော foundation ပြီးစီးပြီ။

- [x] Non-Rust VM host verifier (Rust-free CI gate) — `scripts/bootstrap/verify_non_rust_vm_host.sh` (→ `host/zepa-vm-host/verify.py`) သည် Python 3 သာ လိုအပ်ပြီး Rust toolchain မလိုဘဲ ၇ ခုသော bytecode programs (arithmetic၊ function call+return၊ branch jump၊ loop/break pattern၊ class+method dispatch၊ try/raise caught၊ closure capture) ကို run ပြီး expected output များနှင့် တိုက်စစ်သည်။ `bash scripts/bootstrap/verify_non_rust_vm_host.sh` သည် ဤ environment တွင် pass ထားပြီ (execution layer ကို Rust မပါဘဲ verify လုပ်နိုင်)။ Compiler ထုတ်ပေးသော `break_jump`/`continue_jump`/`index` opcodes များကို vm_run မတိုင်ခင် `jump`/`field_*` အဖြစ် patch/lower လုပ်သောကြောင့် host သည် final opcodes များကိုသာ လိုသည် (loop control flow ကို jump-based အဖြစ် စစ်ဆေးထား)။

- [x] Non-Rust bootstrap compiler (seed, Rust-free source→bytecode) — `host/zepa-bootstrap/compile.py` သည် Python ဖြင့် Zepa source (subset: let/say/fn/if/while + arithmetic/calls/comparisons) ကို `host/zepa-vm-host/run.py` က ဖတ်နိုင်သော bytecode သို့ compile လုပ်သည်။ `scripts/bootstrap/verify_non_rust_bootstrap_compiler.sh` (→ `host/zepa-bootstrap/verify.py`) သည် ၅ ခုသော စစ်တမ်း programs (function call၊ while loop၊ if/else၊ recursion factorial=120၊ string output) ကို source မှ စ၍ compile+execute လုပ်ပြီး expected output နှင့် တိုက်စစ်ရာ ဤ environment တွင် pass ထားသည်။ ဤသည် **source → bytecode → execution လမ်းကြောင်းကို Rust လုံးဝ မပါဘဲ** run နိုင်ကြောင်း သက်သေပြသော temporary seed path ဖြစ်သည်။ Python ကို သုံးနေသေးသောကြောင့် Zepa-only/self-hosted compiler claim မဟုတ်ပါ။

## Rust-independent roadmap

လက်ရှိအချက်မှာ Zepa compiler + VM သည် Zepa ဘာသာစကားဖြင့် ရေးပြီးသား (`bootstrap/b1..b4`) ဖြစ်သော်လည်း ၎င်းကို execute လုပ်ရန် native Rust interpreter (bootstrap seed) ကို မှီခိုနေရသေးခြင်း ဖြစ်သည်။ Rust ကို မှီမခိုရအောင် လုပ်ရန် ကျန်ရှိသော အဆင့်များ:

1. **Verification of the Zepa-owned pipeline** — `verify_b4_owned_pipeline_42.sh` နှင့် `verify_b4_source_to_vm_*.sh` တို့ဖြင့် `driver_execute_owned_pipeline` (source → typed-IR → bytecode → VM) ကို toolchain ရရှိမှသာ run ပြီး confirm လုပ်ရန်။
2. **Non-Rust execution host** — `host/zepa-vm-host/run.py` ကို field/method/class/try/super opcodes အထိ ပြည့်စုံအောင် တိုးချဲ့ပြီး Zepa bytecode ကို Rust မပါဘဲ run နိုင်အောင် လုပ်ရန် (core + object/field/class/method/try/super/closure ပြီးပြီ; self-test pass)။ Rust-free CI gate `verify_non_rust_vm_host.sh` ကို ထည့်ပြီး ဤ environment တွင် pass ထားပြီ (execution layer ကို Rust မပါဘဲ verify)။ ထို့ပြင် `host/zepa-bootstrap/compile.py` (Rust-free seed compiler) ဖြင့် Zepa source → bytecode → execution လမ်းကြောင်းကို Rust လုံးဝ မပါဘဲ သက်သေပြနိုင်ပြီ (`verify_non_rust_bootstrap_compiler.sh` pass)။
3. **Self-rebuild reproducibility** — `seed_self_rebuild` / `seed_pipeline_replay` byte-for-byte equality ကို prove လုပ်ရန် (verify_b4_*_rebuild_*.sh ရှိပြီး toolchain run လိုအပ်)။
4. **Flip ownership flags** — `native_independent=false` နှင့် `self_hosted=false` ကို `true` သို့ ပြောင်း၍ B0 contract ကို B4 သို့ ပြောင်းရန်။
5. **Retire the Rust reference** — native Rust CLI/package-resolver/evaluator ကို optional seed သာ ထားရှိပြီး Zepa-written components များက ပင်မ execution path ဖြစ်ရန်။

မှတ်ချက်: ဤ environment တွင် Rust toolchain မရှိပဲ network လည်း ပိတ်ထား၍ steps 1/3 (toolchain run) များ မပြေးနိုင်သေးပါ; step 2 (Python VM host) ကိုသာ Python ဖြင့် အပြီးစီးနိုင်/verify လုပ်နိုင်သည်။

## လက်ရှိနောက်တစ်ဆင့်

1. Token span line/column များမှ parser-owned full indentation stack ကို `token_cursor.zp` (`token_indentation_diagnostic`) တွင် foundation အဖြစ် ထည့်ပြီး `parse_or_diagnostics` secondary check အဖြစ် ချိတ်ဆက်ပြီး။ Remaining: line-based `parse_block_from` ကို token-native indentation သို့ full migration နှင့် all grammar interaction (toolchain verification လိုအပ်)။

1. Recursive `parse_block(indent)` နှင့် statement-list builder ကို remaining function/class/control-flow grammar အားလုံးအတွက် line-count dispatch မပါဘဲ ပြောင်းရန်။ `if` route သည် bounded generic path အဖြစ် စတင်ပြီးဖြစ်သည်။

1. Token-derived indentation stack နှင့် arbitrary-depth block diagnostics ကို `token_indentation_diagnostic` (token-span) ဖြင့် broaden လုပ်ပြီး (invalid indentation / unexpected jump / inconsistent dedent ကို token column မှ စစ်ဆေး)။ Remaining: full grammar-wide token-native integration နှင့် toolchain verification။

1. `while ... else` ကို language reference syntax အဖြစ် မပံ့ပိုးကြောင်း `parse_or_diagnostics` တွင် `ZEPA-SYNTAX-001` detection ထည့်ပြီးဖြစ်သည် (foundation)။ Remaining: full valid-loop-block variant matrix နှင့် toolchain verification။

1. Mixed top-level statements၊ arbitrary-depth nested blocks နှင့် invalid indentation diagnostics fixtures များကို `bootstrap/fixtures/parser/` တွင် ထည့်ပြီး (6 fixtures)၊ `invalid_indentation_jump.zp` ကို စစ်မှန်သော jump အဖြစ် ပြင်ဆင်ပြီး၊ `scripts/bootstrap/verify_b1_arbitrary_blocks.sh` verifier ကို containment-based assertions ဖြင့် ထည့်ပြီး။ Remaining: toolchain run ဖြင့် confirm (offline environment constraint)။

1. ထို parser AST ကို general typed-IR နှင့် type-checker pipeline သို့ ဆက်စပ်ရန်။

1. A gates အားလုံး pass ပြီးမှသာ B section ကို စတင်ရန်။

## B အပိုင်း

B section ကို မစတင်သေးပါ။ Section A ၏ full type inference၊ arbitrary parser၊ diagnostic parity၊ general typed-IR၊ package/build ownership၊ VM ownership၊ platform-seed acceptance နှင့် B4 self-rebuild များ မပြီးမချင်း B ကို intentionally hold ထားသည်။

- [x] B2 generic runtime/recursive-call bounded verifier — list/map/option/result container operation compatibility နှင့် recursive generic return instantiation ၁၁ cases pass။ Full runtime value semantics နှင့် arbitrary recursive execution မပြီးသေးပါ။

- [ ] **Arbitrary AST symbol graph construction** — လက်ရှိ parser-independent program graph foundation သည် typed declarations၊ parameters နှင့် selected local scope များအထိသာ ဖြစ်ပြီး arbitrary AST statements၊ branch-local declarations၊ loop scopes နှင့် assignment flow ကို graph တစ်ခုတည်းအဖြစ် မစုစည်းနိုင်သေးပါ။

- [ ] **Flow-sensitive analysis** — branch/loop/call bounded helpers ရှိသော်လည်း arbitrary AST CFG၊ path-sensitive narrowing၊ merge completeness နှင့် mutation fixpoint ကို full program အပေါ် မပြည့်စုံသေးပါ။

- [ ] **Generic runtime container semantics** — type-level operation compatibility foundation ရှိသော်လည်း evaluator/VM value-level list/map/option/result operations၊ ownership/error behavior နှင့် recursive generic execution contract မပြီးသေးပါ။

- [ ] **Recursive generic calls** — bounded return substitution နှင့် recursion-limit result foundation ရှိသော်လည်း evaluator-integrated recursive generic instantiation၊ polymorphic recursion validation နှင့် full diagnostics မပြီးသေးပါ။

## လက်ရှိ batch မှတ်ချက်

တောင်းဆိုထားသော ၁၀,၀၀၀ နှင့် ၁,၀၀၀ task counts ကို တစ်ခုချင်း artificially mark မလုပ်ဘဲ acceptance-gated implementation batches အဖြစ် စုစည်းထားသည်။ ယခု batch တွင် generic runtime/recursive-call ၁၁ cases pass ဖြစ်သော်လည်း Section A full gates မပြီးသေးသဖြင့် `[ ]` ကို ဆက်ထိန်းထားသည်။

## References

[1]: https://github.com/hidecard/zepa "Zepa repository"
[2]: https://github.com/hidecard/zepa/blob/master/SECTION_A_NEXT10_QUEUE.md "Section A next-task queue"
[3]: https://github.com/hidecard/zepa/blob/master/native/src/evaluator.rs "Zepa native evaluator"

ဤ checklist ၏ verification status သည် local repository test runs နှင့် source inspection အပေါ် အခြေခံထားသည်။

- [x] Native evaluator generic runtime gate — `identity<T>` list value preservation၊ `wrap<T>` option value preservation၊ `peel<T>` recursive generic list/option execution နှင့် `unwrap` value extraction pass။

- [ ] **Full evaluator-integrated generic semantics** — native evaluator bounded recursive generic/value-level cases pass သော်လည်း polymorphic recursion validation၊ generic map/result mutation semantics၊ complete runtime diagnostics နှင့် arbitrary generic program coverage မပြီးသေးပါ။

- [ ] **100,000-task expansion boundary** — ယခုတောင်းဆိုချက်ကို individual artificial marks မပြုလုပ်ဘဲ verified acceptance batches ဖြင့် ဆက်လက်လုပ်ဆောင်မည်။ လက်ရှိ batch တွင် native runtime verifier နှင့် existing B1/B2 regressions pass ဖြစ်ပြီး arbitrary-AST flow graph နှင့် complete self-hosting gates မပြီးသေးပါ။

## References

[1]: https://github.com/hidecard/zepa "Zepa repository"
[2]: https://github.com/hidecard/zepa/blob/master/native/src/evaluator.rs "Zepa native evaluator"
[3]: https://github.com/hidecard/zepa/blob/master/scripts/bootstrap/verify_native_generic_runtime_10.sh "Native generic runtime acceptance verifier"

- [x] B2 general typed-IR expression gate — call၊ nested call၊ binary expression နှင့် declaration value emission ၁၀ cases pass။

- [ ] **General typed-IR full ownership** — expression/call/binary bounded emission ထပ်တိုးထားသော်လည်း arbitrary statement blocks၊ complete typed AST spans၊ flow-sensitive annotations နှင့် Zepa-owned production IR pipeline မပြီးသေးပါ။

- [x] B2 flow-sensitive ၁၀-case gate — multi-path branch merge၊ branch-local declaration presence၊ reassignment invalidation၊ multi-state loop fixpoint နှင့် nested scope restoration pass။

- [ ] **Full flow-sensitive ownership** — multi-path helper layer နှင့် bounded verifier တိုးချဲ့ပြီးသော်လည်း arbitrary AST CFG တည်ဆောက်ခြင်း၊ condition-derived narrowing၊ nested loop/branch convergence နှင့် reference diagnostic parity မပြီးသေးပါ။

- [x] B2 condition-derived narrowing/CFG ၁၀-case gate — option/result guard positive/negative path narrowing၊ compound guard path states၊ CFG sequence nodes နှင့် explicit edge addition pass။

- [ ] **Full condition-derived narrowing and arbitrary CFG** — bounded guard/path/CFG helpers pass ဖြစ်သော်လည်း parser-produced arbitrary AST မှ complete CFG၊ nested condition semantics၊ short-circuit path sensitivity၊ loop back-edge convergence နှင့် full reference diagnostic parity မပြီးသေးပါ။

- [x] B2 short-circuit/loop-edge ၁၂-case gate — `and`/`or` path-state widening၊ nested branch live-path merge၊ loop back-edge၊ `break` exit edge နှင့် `continue` condition edge ownership pass။

- [ ] **Full short-circuit/nested control-flow ownership** — bounded path-state and edge ownership helpers pass ဖြစ်သော်လည်း parser-produced arbitrary nested `if/elif/else` CFG၊ exact short-circuit condition AST semantics၊ loop back-edge dataflow convergence နှင့် full diagnostic parity မပြီးသေးပါ။

- [x] B2 recursive-CFG/loop-convergence ၁၂-case gate — parser-shaped nested `if/elif/else` AST ကို recursive CFG nodes အဖြစ် တည်ဆောက်ခြင်း၊ normal loop-body back-edge၊ loop exit၊ nested `break/continue` edge ownership နှင့် stable/divergent loop environment convergence pass။

- [ ] **Full arbitrary CFG ownership** — recursive nested CFG foundation pass ဖြစ်သော်လည်း arbitrary parser AST တွင် condition edges၊ fallthrough joins၊ nested loop break labels၊ `elif` chain semantics၊ dataflow widening နှင့် reference diagnostic parity အပြည့်အစုံ မပြီးသေးပါ။

- [x] B2 arbitrary-flow/diagnostic ၁၄-case gate — parser-shaped arbitrary statement sequence CFG၊ exact branch/fallthrough successors၊ real-program assignment propagation နှင့် diagnostic field parity (`kind/code/line/column/message/severity`) pass။

- [ ] **Full arbitrary-program CFG and diagnostic ownership** — bounded arbitrary flow transfer and parity helpers pass ဖြစ်သော်လည်း all parser AST statement kinds၊ condition expression edges၊ complete join/fallthrough dataflow၊ reference diagnostic matrix နှင့် Rust/native ownership parity အပြည့်အစုံ မပြီးသေးပါ။

- [x] Section A next-20 gate — CFG statement categories၊ exact condition metadata၊ try/catch edge node၊ function/class scope node၊ real reassignment invalidation၊ diagnostic field/failure parity စုစုပေါင်း ၂၀ assertions pass။

- [ ] **Remaining Section A ownership** — next-20 foundation pass ဖြစ်သော်လည်း complete parser ownership၊ full typed-IR production၊ Zepa-owned package/build/VM pipeline၊ platform-seed reproducibility နှင့် B4 self-hosting မပြီးသေးပါ။

- [x] B2 arbitrary typed-IR ၁၀-case gate — non-empty control-statement sequence များအတွက် `if`၊ `say`၊ `while`၊ `return` နှင့် `for` nodes၊ source spans နှင့် successor metadata ထုတ်ပေးခြင်း pass။

- [ ] **General typed-IR production ownership** — arbitrary control-statement sequence emission foundation ရှိလာသော်လည်း parser AST ၏ complete statement/expression/block metadata၊ flow annotations၊ generic runtime IR နှင့် Zepa-owned production emitter မပြီးသေးပါ။

- [x] B1 statement coverage gate — empty `return`၊ `raise`၊ `import` နှင့် `module` AST statement nodes စုစုပေါင်း ၈ assertions pass။

- [ ] **Arbitrary-program parser ownership** — statement coverage တိုးချဲ့ထားသော်လည်း all valid/invalid grammar၊ function/class/module nesting၊ try/catch၊ token-native arbitrary parse နှင့် full B0 diagnostic parity မပြီးသေးပါ။

- [x] B3 Zepa ownership-transition gate — Zepa-written deterministic manifest/lock/offline policy foundation နှင့် stack bytecode VM foundation စုစုပေါင်း ၂၀ cases pass။

- [ ] **B3/B4 full ownership** — Candidate package/VM modules ရှိလာသော်လည်း native Rust CLI/package resolver/evaluator ကို bootstrap implementation ဖြင့် အစားထိုးပြီး reproducible platform-seed self-rebuild ပြုလုပ်ခြင်း မပြီးသေးပါ။

- [x] B4 seed preflight gate — deterministic platform-seed descriptor၊ package-lock schema linkage၊ typed-IR schema linkage နှင့် repeated seed reproducibility စုစုပေါင်း ၁၀ cases pass။

- [ ] **Full B4 self-hosting** — Seed preflight သာ pass ဖြစ်ပြီး Zepa compiler ကို platform seed ဖြင့် မိမိ source အပေါ် ပြန် build/run လုပ်ခြင်း၊ byte-for-byte self-rebuild နှင့် native-independent compiler/VM execution မပြီးသေးပါ။

- [x] Main-1 complete-inference expansion gate — recursive literal၊ nested list/map၊ list/map indexing၊ binary expression နှင့် program-wide declaration/reassignment environment propagation စုစုပေါင်း ၁၀ cases pass။

- [ ] **Main-1 full ownership** — Recursive inference expansion pass ဖြစ်သော်လည်း all parser AST expression kinds၊ generic call return instantiation၊ aliasing/mutation၊ loop fixpoint transfer နှင့် complete reference parity မပြီးသေးပါ။

- [x] Main-2 parser/typed-IR expansion gate — parser `try/catch` AST node၊ typed-IR `raise/import/module/try/catch` classification ၅ cases နှင့် arithmetic/comparison/logical binary operator emission ၈ cases pass။ Generic indentation parser နှင့် existing B1 control-flow regressions များလည်း pass။

- [ ] **Main-2 full ownership** — Generic indentation route နှင့် binary operator emission တိုးချဲ့ထားသော်လည်း all grammar၊ complete nested function/class/module AST၊ arbitrary expression/control metadata၊ full diagnostic matrix နှင့် production Zepa-owned parser/typed-IR pipeline မပြီးသေးပါ။

## Main-3 consolidated status

The three main Section A workstreams now have additional verifier-backed increments. Main-1 has recursive value/program inference coverage; Main-2 has `try/catch` parser coverage plus additional typed-IR statement classifications; Main-3 has Zepa-written package/VM foundations and deterministic seed preflight. These are verified partial gates, not full self-hosting completion.

- [x] Consolidated Main-3 regression run — B1 parser/control flow, B2 inference/flow/CFG/diagnostic/typed-IR/generic, B3 foundation/ownership, B4 seed preflight, native generic runtime, and VM/platform suites pass.
- [ ] Main-1 full type-inference ownership.
- [ ] Main-2 full arbitrary parser/typed-IR/diagnostic ownership.
- [ ] Main-3 native-independent package/build/VM ownership and B4 self-rebuild.

- [x] Main-1 call-inference expansion — identity generic call return type၊ known environment function return type၊ nested list/map decomposition၊ index element inference နှင့် recursive compound guard path များအပါအဝင် inference verifiers pass။
- [x] Main-3 build ownership expansion — Zepa-written deterministic build plan၊ artifact descriptors၊ structural/serialized manifest reproducibility၊ build manifest နှင့် deny-network/lock/seed policy စုစုပေါင်း ၁၃ assertions နှင့် byte-serialization contract pass။

- [x] B4 rebuild-plan orchestration gate — seed-to-lexer/parser/typecheck/VM stage descriptors၊ deterministic artifact manifest၊ Zepa-owner policy နှင့် native-owner deny boundary စုစုပေါင်း ၁၇ assertions pass။

- [ ] **B4 native-independent self-rebuild** — Rebuild plan တွင် stage execution artifact၊ input/output digest propagation၊ Zepa-owner policy နှင့် native-owner deny boundary contract များ ထည့်ထားသော်လည်း actual Zepa compiler runner မရှိသေးပါ။ Verifier သည် `native_independent=false` ကို အတည်ပြုထားပြီး native Rust reference ကို မအစားထိုးရသေးပါ။
