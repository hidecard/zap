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
runner=$(mktemp "$ROOT_DIR/.zepa-a13-supported-evidence.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'ZP'
import "bootstrap/b4/compiler_driver.zp"
import "bootstrap/b4/seed_pipeline.zp"
let sources = ["let value: number = 7\nsay value", "let value: number = 0\nif value == 0:\n    say 1\nelse:\n    say 2", "fn add(a, b):\n    return a + b\nsay add(2, 3)"]
let names = ["literal.zp", "branch.zp", "function.zp"]
let targets = ["linux-x86_64", "macos-arm64", "windows-x86_64"]
let records = [driver_seed_platform_record_evidence("linux-x86_64", "artifact", "digest", "executed", "source", "toolchain", "clean", "bootstrap-artifact"), driver_seed_platform_record_evidence("macos-arm64", "artifact", "digest", "executed", "source", "toolchain", "clean", "bootstrap-artifact"), driver_seed_platform_record_evidence("windows-x86_64", "artifact", "digest", "executed", "source", "toolchain", "clean", "bootstrap-artifact")]
let evidence = driver_seed_a13_supported_rebuild_evidence(sources, names, records, targets)
say evidence["status"]
say evidence["native_independent"]
say evidence["source_count"]
say evidence["byte_equal"]
say evidence["platform_evidence"]
say evidence["supported"]
say evidence["vm_outputs"][0]["execution"]["output"][0]
say evidence["vm_outputs"][1]["execution"]["output"][0]
say evidence["vm_outputs"][2]["execution"]["output"][0]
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
if [[ "${lines[*]}" != "candidate_a13_supported_rebuild false 3 true true true 7 1 5" ]]; then
  echo "unexpected A13 supported rebuild output: ${lines[*]}" >&2
  exit 1
fi
printf 'A13 candidate supported-rebuild gate passed: three source forms, deterministic two-pass rebuild, VM output parity, and platform provenance linkage\n'
