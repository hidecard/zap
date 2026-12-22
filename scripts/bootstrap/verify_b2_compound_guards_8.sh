#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "${BASH_SOURCE[0]%/*}/../.." && pwd)"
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
runner=$(mktemp "$ROOT_DIR/.zepa-guards.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b2/typecheck.zp"
let base = [{"name": "a", "type": "option<number>"}, {"name": "b", "type": "result<text>"}]
let a = {"kind": "guard", "name": "a", "guard": "is_some"}
let b = {"kind": "guard", "name": "b", "guard": "is_ok"}
let both = {"kind": "logical", "operator": "and", "left": a, "right": b}
let either = {"kind": "logical", "operator": "or", "left": a, "right": b}
let both_paths = condition_expression_paths(base, both)
let either_paths = condition_expression_paths(base, either)
say ast_lookup_type(both_paths["then"], "a")
say ast_lookup_type(both_paths["then"], "b")
say ast_lookup_type(both_paths["else"], "a")
say ast_lookup_type(both_paths["else"], "b")
say ast_lookup_type(either_paths["then"], "a")
say ast_lookup_type(either_paths["then"], "b")
say ast_lookup_type(either_paths["else"], "a")
say ast_lookup_type(either_paths["else"], "b")
EOF
cat > "$expected" <<'EOF'
number
text
any
any
any
any
none
error
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
cmp "$out" "$expected"
printf 'B2 compound-guard gate passed: 8 recursive and/or narrowing-path cases\n'
