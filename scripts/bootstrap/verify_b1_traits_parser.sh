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
runner=$(mktemp "$ROOT_DIR/.zepa-b1-traits-parser.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'EOF'
import "bootstrap/b1/parser.zp"
let source = "trait Printable:\n    fn format(self) -> text\n    fn render(self) -> text:\n        return \"rendered\"\ninterface Identifiable:\n    fn id(self) -> text\nclass Report extends Base with Printable implements Identifiable:\n    fn format(self) -> text:\n        return \"report\"\n    fn id(self) -> text:\n        return \"id\""
say parse_general(source, "traits-parser.zp")
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi >"$out"
grep -q '"kind":"trait"' "$out"
grep -q '"name":"Printable"' "$out"
grep -q '"required":true' "$out"
grep -q '"required":false' "$out"
grep -q '"kind":"interface"' "$out"
grep -q '"name":"Identifiable"' "$out"
grep -q '"parents":\["Base"\]' "$out"
grep -q '"traits":\["Printable"\]' "$out"
grep -q '"interfaces":\["Identifiable"\]' "$out"
printf 'B1 trait parser gate passed: trait/interface declarations, required/provided methods, and class composition metadata\n'
