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
runner=$(mktemp "$ROOT_DIR/.zepa-b4-owned-pipeline.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'ZP'
import "bootstrap/b4/compiler_driver.zp"
let source = "let value: number = 7\nsay value"
let result = driver_execute_owned_pipeline(source, "owned-pipeline.zp")
let replay = driver_seed_pipeline_replay(source, "owned-pipeline.zp")
let function_result = driver_execute_owned_pipeline("fn add(a, b):\n    return a + b\nsay add(2, 3)", "function-pipeline.zp")
let invalid = driver_execute_owned_pipeline("return 1", "invalid-pipeline.zp")
let invalid_replay = driver_seed_pipeline_replay("return 1", "invalid-pipeline.zp")
say result["status"]
say result["native_independent"]
say result["stage_chain_valid"]
say len(result["stages"])
say len(result["artifacts"])
say result["artifacts"][0]["kind"]
say result["artifacts"][1]["kind"]
say result["stages"][1]["input_digest"] == result["stages"][0]["output_digest"]
say result["stages"][2]["input_digest"] == result["stages"][1]["output_digest"]
say result["execution"]["error"]
say result["execution"]["output"][0]
say replay["status"]
say replay["byte_equal"]
say function_result["status"]
say function_result["execution"]["error"]
say function_result["execution"]["output"][0]
say invalid["status"]
say invalid["stage_chain_valid"]
say invalid["native_independent"]
say invalid_replay["byte_equal"]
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
if [[ "${lines[*]}" != "candidate_pipeline_executed false true 3 2 typed_ir bytecode true true none 7 candidate_pipeline_replay true candidate_pipeline_executed none 5 compile_error false false true" ]]; then
  echo "unexpected owned pipeline output: ${lines[*]}" >&2
  exit 1
fi
printf 'B4 owned-pipeline gate passed: Zepa source to inferred typed-IR to bytecode to VM, digest linkage, deterministic replay, and failure boundary\n'
