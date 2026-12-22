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
runner=$(mktemp "$ROOT_DIR/.zepa-b2-ast-inference.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp "${TMPDIR:-/tmp}/zepa-b2-ast-inference-out.XXXXXX")
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'EOF'
import "bootstrap/b2/typecheck.zp"
let number = {"kind": "literal", "literal_kind": "number", "value": 1}
let two = {"kind": "literal", "literal_kind": "number", "value": 2}
let list = {"kind": "list", "elements": [number, two]}
let ast = {"statements": [{"annotation": none, "kind": "declaration", "name": "x", "value": number}, {"annotation": none, "kind": "declaration", "name": "xs", "value": list}]}
let result = infer_ast_program(ast)
say ast_lookup_type(result["environment"], "x")
say ast_lookup_type(result["environment"], "xs")
say infer_ast_expression({"kind": "binary", "left": number, "op": "add", "right": two}, [], [])
say infer_ast_expression({"kind": "index", "target": list, "index": number}, [], [])
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi >"$out"
grep -q '^number$' "$out"
grep -q '^list<number>$' "$out"
# The expression and index results are both number.
[ "$(grep -c '^number$' "$out")" -ge 3 ]
printf 'B2 AST inference gate passed: literals, recursive collections, binary expressions, and indexing\n'
