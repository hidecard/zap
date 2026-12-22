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
runner=$(mktemp "$ROOT_DIR/.zepa-b4-self-rebuild-ast.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'ZP'
import "bootstrap/b4/rebuild.zp"
import "bootstrap/b4/runner.zp"
import "bootstrap/b4/compiler_driver.zp"
let lexer = rebuild_stage("lexer", "source", "tokens", "zepa")
let parser = rebuild_stage("parser", "tokens", "ast", "zepa")
let lower = rebuild_stage("lower", "ast", "bytecode", "zepa")
let plan = rebuild_plan("platform-seed-0", [lexer, parser, lower])
let acceptance = runner_acceptance(plan)
let execution = runner_execute_plan(plan, "source", "source-digest", ["tokens-digest", "ast-digest", "bytecode-digest"])
let rebuild = driver_seed_rebuild_acceptance_ast("fn add(a, b):\n    return a + b\nsay add(2, 3)", "self-rebuild.zp")
say acceptance["executable"]
say acceptance["native_independent"]
say execution["status"]
say execution["final_kind"]
say rebuild["status"]
say rebuild["byte_equal"]
say rebuild["supported"]
say rebuild["native_independent"]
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
if lines != ["true", "false", "executed", "bytecode", "reproducible_ast_slice", "true", "true", "false"]:
    raise SystemExit(f"unexpected self-rebuild output: {lines!r}")
PY
printf 'B4 self-rebuild gate passed: executable Zepa-owned plan and reproducible canonical AST rebuild\n'
