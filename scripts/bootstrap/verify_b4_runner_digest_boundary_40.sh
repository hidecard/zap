#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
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
runner=$(mktemp "$ROOT_DIR/.zepa-b4-runner-digest.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'ZP'
import "bootstrap/b4/rebuild.zp"
import "bootstrap/b4/runner.zp"
let lexer = rebuild_stage("lexer", "source", "tokens", "zepa")
let parser = rebuild_stage("parser", "tokens", "ast", "zepa")
let plan = rebuild_plan("platform-seed-0", [lexer, parser])
let good_handoff = runner_artifact_handoff(lexer, "source-digest", "token-digest")
let bad_handoff = runner_artifact_handoff(lexer, "", "token-digest")
let good_stage = runner_execute_stage(lexer, "source", "source-digest", "token-digest")
let bad_input = runner_execute_stage(lexer, "source", "", "token-digest")
let bad_output = runner_execute_stage(lexer, "source", "source-digest", "")
let bad_plan = runner_execute_plan(plan, "source", "", ["token-digest", "ast-digest"])
let good_plan = runner_execute_plan(plan, "source", "source-digest", ["token-digest", "ast-digest"])
say runner_digest_valid("source-digest")
say runner_digest_valid(" ")
say good_handoff["status"]
say bad_handoff["status"]
say bad_handoff["error"]
say good_stage["status"]
say bad_input["status"]
say bad_input["error"]
say bad_output["status"]
say bad_output["error"]
say bad_plan["status"]
say bad_plan["error"]
say good_plan["status"]
say good_plan["final_kind"]
ZP
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi >"$out"
# Bash 3.2 (the system Bash on macOS runners) does not provide mapfile.
lines=()
while IFS= read -r line; do
  lines+=("$line")
done < <(sed '/^[[:space:]]*$/d' "$out")
if [[ "${lines[*]}" != "true false produced rejected digest_missing executed rejected digest_missing rejected digest_missing rejected digest_missing executed ast" ]]; then
  echo "unexpected runner digest output: ${lines[*]}" >&2
  exit 1
fi
printf 'B4 runner digest-boundary gate passed: valid handoff and deterministic missing-digest rejection\n'
