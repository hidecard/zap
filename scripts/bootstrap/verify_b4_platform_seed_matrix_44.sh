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
runner=$(mktemp "$ROOT_DIR/.zepa-b4-platform-seed.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'ZP'
import "bootstrap/b4/seed_pipeline.zp"
let targets = ["linux-x86_64", "macos-arm64", "windows-x86_64"]
let valid = [seed_platform_record("linux-x86_64", "bytecode-v1", "digest-v1", "executed"), seed_platform_record("macos-arm64", "bytecode-v1", "digest-v1", "executed"), seed_platform_record("windows-x86_64", "bytecode-v1", "digest-v1", "executed")]
let wrong_bytes = [seed_platform_record("linux-x86_64", "bytecode-v1", "digest-v1", "executed"), seed_platform_record("macos-arm64", "bytecode-v2", "digest-v2", "executed"), seed_platform_record("windows-x86_64", "bytecode-v1", "digest-v1", "executed")]
let wrong_status = [seed_platform_record("linux-x86_64", "bytecode-v1", "digest-v1", "executed"), seed_platform_record("macos-arm64", "bytecode-v1", "digest-v1", "failed"), seed_platform_record("windows-x86_64", "bytecode-v1", "digest-v1", "executed")]
let missing_target = [seed_platform_record("linux-x86_64", "bytecode-v1", "digest-v1", "executed"), seed_platform_record("macos-arm64", "bytecode-v1", "digest-v1", "executed")]
let acceptance = seed_platform_acceptance("platform-seed-0", valid, targets)
say seed_platform_matrix_valid(valid, targets)
say acceptance["artifact_equal"]
say acceptance["native_independent"]
say acceptance["status"]
say acceptance["targets"]
say seed_platform_matrix_valid(wrong_bytes, targets)
say seed_platform_matrix_valid(wrong_status, targets)
say seed_platform_matrix_valid(missing_target, targets)
say seed_platform_matrix_valid(valid, ["linux-x86_64", "macos-arm64", "linux-x86_64"])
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
if [[ "${lines[*]}" != "true true false contract_only 3 false false false false" ]]; then
  echo "unexpected platform matrix output: ${lines[*]}" >&2
  exit 1
fi
printf 'B4 platform-seed matrix gate passed: target coverage, artifact byte/digest equality, status validation, and mismatch rejection\n'
