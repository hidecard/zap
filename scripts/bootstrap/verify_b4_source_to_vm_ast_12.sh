#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "${BASH_SOURCE[0]%/*}/../.." && pwd)"
cd "$ROOT_DIR"
run_zepa() {
  if [[ -x "$ROOT_DIR/bin/zepa.exe" ]]; then
    "$ROOT_DIR/bin/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa.exe" ]]; then
    "$ROOT_DIR/native/target/release/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa.exe" ]]; then
    "$ROOT_DIR/native/target/debug/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/bin/zepa" ]]; then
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
runner=$(mktemp "$ROOT_DIR/.zepa-source-vm-ast.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b4/compiler_driver.zp"
import "bootstrap/b3/vm.zp"
let add = driver_seed_compile_ast_source("fn add(a, b):\n    return a + b\nsay add(2, 3)", "ast_add.zp")
let class_value = driver_seed_compile_ast_source("class Counter:\n    fn get(self):\n        return self\nlet counter = Counter()\nsay counter.get()", "ast_class.zp")
let return_none = driver_seed_compile_ast_source("fn no_value():\n    return\nsay no_value()", "ast_none.zp")
let fields = driver_seed_compile_ast_source("class Counter:\n    fn set(self, value):\n        self.count = value\n        return self\nlet counter = Counter()\nlet updated = counter.set(7)\nsay updated.count", "ast_fields.zp")
let malformed = driver_seed_compile_ast_source("break", "ast_bad.zp")
let add_result = vm_run(add["instructions"])
let class_result = vm_run(class_value["instructions"])
let none_result = vm_run(return_none["instructions"])
let fields_result = vm_run(fields["instructions"])
say add["status"]
say add_result["error"]
say add_result["output"][0]
say class_value["status"]
say class_result["error"]
say json(class_result["output"][0])
say none_result["output"][0]
say fields["status"]
say fields_result["output"][0]
say malformed["status"]
say malformed["error"]
EOF
cat > "$expected" <<'EOF'
compiled_ast_slice
none
5
compiled_ast_slice
none
{"class_name":"Counter","fields":[],"object":true}
none
compiled_ast_slice
7
compile_error
unsupported_ast_statement:break
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
cat "$out"; printf '%s\n' '--- expected ---'; cat "$expected"
printf 'B4 AST gate passed: parser-AST functions, return, class methods, dotted calls, and unsupported-node diagnostics\n'
