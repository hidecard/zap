#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
run_zepa() {
  if [[ -x "$ROOT_DIR/bin/zepa" ]]; then
    "$ROOT_DIR/bin/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa" ]]; then
    "$ROOT_DIR/native/target/release/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa" ]]; then
    "$ROOT_DIR/native/target/debug/zepa" "$@"
  else
    cargo run --quiet --release --locked --manifest-path native/Cargo.toml -- "$@"
  fi
}
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env" || true
runner=$(mktemp "$ROOT_DIR/.zepa-fn-call-runner.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b2/typecheck.zp"
let add = function_signature_info("fn add(left: number, right: number) -> number:")
let identity = function_signature_info("fn identity<T>(value: T) -> T:")
let bounded = function_signature_info("fn bounded<T>(value: T) -> T where T: number:")
let functions = [add, identity, bounded]
let number = {"kind": "literal", "literal_kind": "number"}
let text = {"kind": "literal", "literal_kind": "text"}
let inner = {"kind": "call", "callee": {"kind": "name", "name": "identity"}, "args": [{"kind": "positional", "value": number}]}
let outer = {"kind": "call", "callee": {"kind": "name", "name": "bounded"}, "args": [{"kind": "positional", "value": inner}]}
let mismatch = function_call_diagnostic(functions, "add", ["number", "text"], "call.zp", 3)
say add["name"]
say len(add["params"])
say identity["name"]
say bounded["constraint"]
say infer_function_call(functions, "add", ["number", "number"])
say infer_function_call(functions, "add", ["number", "text"])
say infer_function_call(functions, "add", ["number"])
say infer_function_call(functions, "missing", ["number"])
say infer_function_call(functions, "bounded", ["text"])
say infer_ast_function_call(outer, functions, [])
say mismatch["message"]
say infer_return_type(number, [], "number")
say infer_return_type(text, [], "number")
EOF
cat > "$expected" <<'EOF'
add
2
identity
number
number
argument_error
arity_error
unknown_function
constraint_error
number
function 'add' received an incompatible argument
number
return_error
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
cmp "$out" "$expected"
printf 'B2 function/call inference gate passed: 13 cases\n'
