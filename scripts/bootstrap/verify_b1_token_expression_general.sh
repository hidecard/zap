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
runner=$(mktemp "$ROOT_DIR/.zepa-b1-token-expression.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp "${TMPDIR:-/tmp}/zepa-b1-token-expression-out.XXXXXX")
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'EOF'
import "bootstrap/b1/lexer.zp"
import "bootstrap/b1/parser.zp"
let arithmetic = from_json(lex("1 + 2 * 3", "arithmetic.zp"))
let logic = from_json(lex("not false or true and false", "logic.zp"))
let grouped = from_json(lex("(1 + 2) * 3", "grouped.zp"))
let list = from_json(lex("[1, 2 + 3]", "list.zp"))
let suffix = from_json(lex("service.fetch(1, key = 2)[0].value", "suffix.zp"))
say parse_token_expression(arithmetic["tokens"])
say parse_token_expression(logic["tokens"])
say parse_token_expression(grouped["tokens"])
say parse_token_expression(list["tokens"])
say parse_token_expression(suffix["tokens"])
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi >"$out"
grep -q '"op":"multiply"' "$out"
grep -q '"op":"or"' "$out"
grep -q '"op":"and"' "$out"
grep -q '"op":"not"' "$out"
grep -q '"kind":"list"' "$out"
grep -q '"member":"value"' "$out"
grep -q '"kind":"named"' "$out"
printf 'B1 token expression gate passed: precedence, unary, logical, grouped, and list expressions\n'
