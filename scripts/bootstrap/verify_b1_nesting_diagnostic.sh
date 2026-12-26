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
runner=$(mktemp "$ROOT_DIR/.zepa-b1-nesting-runner.XXXXXX.zp")
runner_rel=$(basename "$runner")
output=$(mktemp "${TMPDIR:-/tmp}/zepa-b1-nesting-output.XXXXXX")
trap 'rm -f "$runner" "$output"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b1/lexer.zp"
import "bootstrap/b1/parser.zp"

export fn repeated(piece, count):
    let result = ""
    let index = 0
    while index < count:
        result = result + piece
        index = index + 1
    return result

export fn deep_blocks(count):
    let result = ""
    let level = 0
    while level < count:
        result = result + repeated("    ", level) + "if true:\n"
        level = level + 1
    result = result + repeated("    ", count) + "say 1"
    return result

export fn report_general(label, src):
    say label + " => " + parse_general(src, label)
    return none

export fn report(label, src):
    let toks = from_json(lex(src, label))
    say label + " => " + parse_or_diagnostics(src, toks["tokens"], label)
    return none

report("deep-parens.zp", "let x = " + repeated("(", 100) + "1" + repeated(")", 100))
report("deep-not.zp", "let x = " + repeated("not ", 100) + "true")
report("shallow.zp", "let x = " + repeated("(", 10) + "1" + repeated(")", 10))
report_general("deep-parens-general.zp", "let x = " + repeated("(", 100) + "1" + repeated(")", 100))
report_general("deep-blocks.zp", deep_blocks(100))
report_general("deep-annotation.zp", "let x: " + repeated("list<", 100) + "number" + repeated(">", 100) + " = []")
report_general("shallow-blocks.zp", deep_blocks(3))
report_general("shallow-annotation.zp", "let x: list<number> = []")
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$output"
grep -q 'deep-parens.zp => .*"message":"expression nesting too deep' "$output"
grep -q 'deep-not.zp => .*"message":"expression nesting too deep' "$output"
grep -q 'shallow.zp => .*"kind":"zepa.ast"' "$output"
grep -q 'deep-parens-general.zp => .*"message":"expression nesting too deep' "$output"
grep -q 'deep-blocks.zp => .*"message":"block nesting too deep' "$output"
grep -q 'deep-annotation.zp => .*"message":"type annotation nesting too deep' "$output"
grep -q 'shallow-blocks.zp => .*"kind":"zepa.ast"' "$output"
grep -q 'shallow-annotation.zp => .*"kind":"zepa.ast"' "$output"
printf 'B1 nesting diagnostic gate passed: bracket/unary/block/annotation depth >64 is a diagnostic via every entry point, shallow nesting still parses\n'
