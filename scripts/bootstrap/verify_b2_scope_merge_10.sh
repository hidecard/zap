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
runner=$(mktemp "$ROOT_DIR/.zepa-scope-runner.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b2/typecheck.zp"
let parameters = [{"name": "value", "type": "number"}, {"name": "label", "type": "text"}]
let locals = [{"name": "total", "type": "number"}]
let env = function_body_environment(parameters, locals)
let shadowed = symbol_environment_bind(env, "value", "text")
let then_env = symbol_environment_bind(env, "value", "number")
let else_env = symbol_environment_bind(env, "value", "text")
let same_else = symbol_environment_bind(env, "value", "number")
let number = {"kind": "literal", "literal_kind": "number"}
let value = {"kind": "name", "name": "value"}
let merged = branch_environment_merge(env, then_env, else_env)
let same_merged = branch_environment_merge(env, then_env, same_else)
say ast_lookup_type(env, "value")
say ast_lookup_type(env, "total")
say ast_lookup_type(shadowed, "value")
say ast_lookup_type(merged, "value")
say ast_lookup_type(same_merged, "value")
say ast_lookup_type(env, "missing")
say ast_expression_type_env(value, env)
say ast_expression_type_env(value, shadowed)
say infer_function_body_return(value, parameters, locals, "number")
say infer_function_body_return(number, parameters, locals, "text")
EOF
cat > "$expected" <<'EOF'
number
number
text
any
number
any
number
text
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
printf 'B2 scope/branch gate passed: 10 symbol-environment and branch-merge cases\n'
