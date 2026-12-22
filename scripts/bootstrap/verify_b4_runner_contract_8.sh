#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "${BASH_SOURCE[0]%/*}/../.." && pwd)"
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
runner=$(mktemp "$ROOT_DIR/.zepa-runner.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b4/rebuild.zp"
import "bootstrap/b4/runner.zp"
let lexer = rebuild_stage("lexer", "source", "tokens", "zepa")
let parser = rebuild_stage("parser", "tokens", "ast", "zepa")
let plan = rebuild_plan("platform-seed-0", [lexer, parser])
let acceptance = runner_acceptance(plan)
let record = runner_stage_record(lexer, "source-digest", "token-digest")
let handoff = runner_artifact_handoff(lexer, "source-digest", "token-digest")
let executed = runner_execute_stage(lexer, "source", "source-digest", "token-digest")
let rejected = runner_execute_stage(parser, "source", "source-digest", "ast-digest")
say runner_capability_allowed("console")
say runner_capability_allowed("file")
say runner_capability_allowed("network")
say runner_capability_allowed("process")
say acceptance["status"]
say acceptance["native_independent"]
say acceptance["structurally_valid"]
say handoff["status"]
say executed["status"]
say executed["output_kind"]
say rejected["status"]
say rejected["error"]
say record["owner"]
say record["native_owner"]
EOF
cat > "$expected" <<'EOF'
true
true
false
false
contract_only
false
true
produced
executed
tokens
rejected
input_kind_mismatch
zepa
false
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
cmp "$out" "$expected"
printf 'B4 runner-contract gate passed: 15 capability, structural-validity, execution, ownership, and artifact-handoff cases\n'
