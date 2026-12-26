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
runner=$(mktemp "$ROOT_DIR/.zepa-b1-delimiter-runner.XXXXXX.zp")
runner_rel=$(basename "$runner")
output=$(mktemp "${TMPDIR:-/tmp}/zepa-b1-delimiter-output.XXXXXX")
trap 'rm -f "$runner" "$output"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b1/parser.zp"
let cases = ["let values = [1, 2", "let x = (1 + 2", "let m = {\"a\": 1", "say ]", "say }", "say )", "let x = ([1)]", "let x = [1}", "let x = {\"a\": [1}]", "say f([1, 2)", "let ok = [1, {\"a\": (2)}]"]
for c in cases:
    say parse_general(c, "delimiter.zp")
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi >"$output"
for expected in \
  "expected ']' at 1:6" \
  "expected ')' at 1:7" \
  "expected '}' at 1:8" \
  "expected expression, got RBracket at 1:1" \
  "expected expression, got RBrace at 1:1" \
  "expected expression, got RParen at 1:1" \
  "expected ']' at 1:4" \
  "expected ']' at 1:3" \
  "expected ']' at 1:9" \
  "expected ']' at 1:8" \
  '"kind":"zepa.ast"'; do
  grep -qF "$expected" "$output" || { printf 'missing delimiter diagnostic: %s\n' "$expected" >&2; cat "$output" >&2; exit 1; }
done
printf 'B1 delimiter diagnostics gate passed: stack matching, unclosed brace, expression-relative spans\n'
