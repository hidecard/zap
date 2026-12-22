#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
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
runner=$(mktemp "$ROOT_DIR/.zepa-a9-diagnostic-contract.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'ZP'
import "bootstrap/b2/typed_ir.zp"
let source1 = "say @"
let reference1 = {"diagnostics": [{"code": "ZEPA-LEX-CHAR-001", "column": 5, "line": 1, "message": "unexpected character at 1:5: @", "severity": "error"}]}
let first1 = from_json(emit_inferred_program_typed_ir(source1, "invalid-character.zp"))
let second1 = from_json(emit_inferred_program_typed_ir(source1, "invalid-character.zp"))
let source2 = "let values = [1, 2"
let reference2 = {"diagnostics": [{"code": "ZEPA-SYNTAX-001", "column": 6, "line": 1, "message": "expected ']' at 1:6", "severity": "error"}]}
let first2 = from_json(emit_inferred_program_typed_ir(source2, "missing-bracket.zp"))
let second2 = from_json(emit_inferred_program_typed_ir(source2, "missing-bracket.zp"))
let contract1 = typed_ir_diagnostic_contract(reference1, first1, second1)
let contract2 = typed_ir_diagnostic_contract(reference2, first2, second2)
say contract1["status"]
say contract1["valid"]
say first1["diagnostics"][0]["code"]
say first1["diagnostics"][0]["line"]
say first1["diagnostics"][0]["column"]
say contract2["status"]
say contract2["valid"]
say first2["diagnostics"][0]["code"]
say first2["diagnostics"][0]["line"]
say first2["diagnostics"][0]["column"]
ZP
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi >"$out"
mapfile -t lines < <(sed '/^[[:space:]]*$/d' "$out")
if [[ "${lines[*]}" != "candidate_diagnostic_contract true ZEPA-LEX-CHAR-001 1 5 candidate_diagnostic_contract true ZEPA-SYNTAX-001 1 6" ]]; then
  echo "unexpected A9 diagnostic contract output: ${lines[*]}" >&2
  exit 1
fi
printf 'A9 diagnostic contract gate passed: parser negative code/line/column parity, deterministic repeats, and stable typed-IR diagnostic envelope\n'
