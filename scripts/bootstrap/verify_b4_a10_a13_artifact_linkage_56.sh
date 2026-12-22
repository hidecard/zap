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
runner=$(mktemp "$ROOT_DIR/.zepa-a10-a13-artifacts.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'ZP'
import "bootstrap/b4/compiler_driver.zp"
import "bootstrap/b3/vm.zp"
let source = "let value: number = 7\nsay value"
let pipeline = driver_execute_owned_pipeline(source, "main.zp")
let pipeline_contract = driver_seed_owned_pipeline_contract(pipeline)
let package = driver_build_package("zepa_app", "1.0.0", "main.zp", [], [], source, "main.zp")
let package_contract = driver_seed_package_artifact_contract(package["artifact_bytes"], package["artifact_digest"])
let vm_contract = vm_execution_contract([{"op": "const", "value": 7}, {"op": "print"}, {"op": "halt"}])
say pipeline_contract["status"]
say pipeline_contract["valid"]
say pipeline_contract["artifact_count"]
say pipeline_contract["stage_count"]
say package["status"]
say package_contract["status"]
say package_contract["valid"]
say vm_contract["valid"]
say pipeline["artifacts"][0]["kind"]
say pipeline["artifacts"][1]["kind"]
say pipeline["execution"]["output"][0]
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
if [[ "${lines[*]}" != "candidate_owned_pipeline_contract true 2 3 driver_package_build_executed candidate_package_artifact_contract true true typed_ir bytecode 7" ]]; then
  echo "unexpected A10-A13 artifact linkage output: ${lines[*]}" >&2
  exit 1
fi
printf 'A10-A13 artifact linkage gate passed: typed-IR/bytecode digest records, stage chain, package artifact, and VM contract\n'
