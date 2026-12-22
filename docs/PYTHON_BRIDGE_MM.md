# Python Bridge
Release line: v2.11.19
## 1. Status
Phase 1 design; interim pattern က process_run + JSON files။ python.run builtin မရှိသေး; self_hosted=false။
## 2. Contract
Input/output JSON only။ Result {status,success,stdout,stderr}; future python_run(script,input,timeout_ms,env_allowlist,cwd) မှာ stdin, timeout kill, caps ထည့်မယ်။
## 3. Safety
Process permission default deny; env allowlist; cwd project အတွင်း; shell မသုံး; argv array; timeout; size caps; stderr capture။
## 4. Typed adapter
JSON schema -> Zepa wrapper types + validation; generated code deterministic။
## 5. Library adapters
Data/AI libs အတွက် process/service adapters အရင်၊ full binding မဟုတ်၊ ML ecosystem claim မလုပ်။
## 6. Errors
Non-zero, timeout, invalid JSON, missing python သီးခြား diagnostics; retry က idempotent သာ။
