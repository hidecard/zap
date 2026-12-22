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
[ -f "$HOME/.cargo/env" ] && [ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env" || true || true
runner=$(mktemp "$ROOT_DIR/.zepa-generic-bounds-runner.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b2/typecheck.zp"
let signature = function_signature_info("fn pair<T,U>(left: T, right: U) -> map<T,U> where T: number and U: text:")
say signature["name"]
say len(signature["generic_parameters"])
say len(signature["constraints"])
say signature["constraints"][0]["parameter"]
say signature["constraints"][0]["bound"]
say signature["constraints"][1]["parameter"]
say signature["constraints"][1]["bound"]
say infer_function_call([signature], "pair", ["number", "text"])
say infer_function_call([signature], "pair", ["text", "number"])
say generic_container_valid("map<number,text>")
EOF
cat > "$expected" <<'EOF'
pair
2
2
T
number
U
text
map<number,text>
constraint_error
true
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel" > "$out"
else
  ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
fi
cmp "$out" "$expected"
#!/bin/bash
# Verify B2 generic bounds
set -e
