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
runner=$(mktemp "$ROOT_DIR/.zepa-b2-type-alias.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'ZP'
import "bootstrap/b1/parser.zp"
import "bootstrap/b2/typecheck.zp"
let aliases = [{"kind": "type_alias", "name": "Count", "target": "number", "type_params": []}, {"kind": "type_alias", "name": "Box", "target": "option<list<T>>", "type_params": ["T"]}]
say b2c_expand_alias_type("Count", aliases, 0)
say b2c_expand_alias_type("Box<number>", aliases, 0)
say b2c_expand_alias_type("list<Box<text>>", aliases, 0)
let simple = from_json(check("type Count = number\nlet value: Count = 1", "simple-alias.zp"))
let nested = from_json(check("type Box<T> = option<list<T>>\nfn accept(value: Box<number>) -> number:\n    if is_some(value):\n        return 1\n    return 0\nlet result: number = accept(some([1]))", "nested-alias.zp"))
let invalid = from_json(check("type Box<T> = option<T>\nlet value: Box<number, text> = some(1)", "invalid-alias.zp"))
let nested_block = from_json(check("type Count = number\nlet i: Count = 0\nwhile i < 1:\n    let inner: Count = 1", "nested-block-alias.zp"))
say simple["ok"]
say len(simple["diagnostics"])
say nested["ok"]
say len(nested["diagnostics"])
say invalid["ok"]
say invalid["diagnostics"][0]["message"]
say nested_block["ok"]
say len(nested_block["diagnostics"])
ZP
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi >"$out"
mapfile -t lines < <(sed '/^[[:space:]]*$/d' "$out")
if [[ "${lines[*]}" != "number option<list<number>> list<option<list<text>>> true 0 true 0 false unknown type annotation 'Box<number, text>' true 0" ]]; then
  echo "unexpected type-alias output: ${lines[*]}" >&2
  exit 1
fi
printf 'B2 type-alias inference gate passed: simple, nested generic, call-site propagation, and arity rejection\n'
