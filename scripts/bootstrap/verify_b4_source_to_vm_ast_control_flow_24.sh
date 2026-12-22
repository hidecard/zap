#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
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
runner=$(mktemp "$ROOT_DIR/.zepa-b4-ast-control.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'ZP'
import "bootstrap/b4/compiler_driver.zp"
import "bootstrap/b3/vm.zp"
let compiled = driver_seed_compile_ast_source("let i = 0\nwhile i < 4:\n    if i == 1:\n        let i = i + 1\n        continue\n    say i\n    let i = i + 1\n    if i == 3:\n        break\nsay 9", "ast-control.zp")
let state = vm_run(compiled["instructions"])
say compiled["status"]
say state["error"]
say state["output"][0]
say state["output"][1]
say state["output"][2]
let nested = driver_seed_compile_ast_source("let outer = 0\nlet hits = 0\nwhile outer < 2:\n    let inner = 0\n    while inner < 3:\n        let inner = inner + 1\n        if inner == 2:\n            break\n        let hits = hits + 1\n    let outer = outer + 1\nsay hits", "ast-nested-control.zp")
let nested_state = vm_run(nested["instructions"])
say nested["status"]
say nested_state["error"]
say nested_state["output"][0]
let while_else = driver_seed_compile_ast_source("let count = 0\nwhile count < 1:\n    let count = count + 1\nelse:\n    say \"done\"", "ast-while-else.zp")
let while_else_state = vm_run(while_else["instructions"])
say while_else["status"]
say while_else_state["error"]
say while_else_state["output"][0]
let while_break = driver_seed_compile_ast_source("while true:\n    break\nelse:\n    say \"bad\"\nsay \"after\"", "ast-while-break-else.zp")
let while_break_state = vm_run(while_break["instructions"])
say while_break["status"]
say while_break_state["error"]
say while_break_state["output"][0]
ZP
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi >"$out"
python3 - "$out" <<'PY'
import pathlib, sys
lines = [line.strip() for line in pathlib.Path(sys.argv[1]).read_text().splitlines() if line.strip()]
if lines != ["compiled_ast_slice", "none", "0", "2", "9", "compiled_ast_slice", "none", "2", "compiled_ast_slice", "none", "done", "compiled_ast_slice", "none", "after"]:
    raise SystemExit(f"unexpected AST control-flow output: {lines!r}")
PY
printf 'B4 canonical AST control-flow gate passed: nested if/while, nearest-loop break, and continue\n'
