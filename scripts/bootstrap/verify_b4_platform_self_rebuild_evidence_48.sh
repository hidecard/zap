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
runner=$(mktemp "$ROOT_DIR/.zepa-a12-a13-evidence.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'ZP'
import "bootstrap/b4/seed_pipeline.zp"
let targets = ["linux-x86_64", "macos-arm64", "windows-x86_64"]
let valid = [seed_platform_record_evidence("linux-x86_64", "artifact", "digest", "executed", "source-digest", "toolchain-digest", "clean", "bootstrap-artifact"), seed_platform_record_evidence("macos-arm64", "artifact", "digest", "executed", "source-digest", "toolchain-digest", "clean", "bootstrap-artifact"), seed_platform_record_evidence("windows-x86_64", "artifact", "digest", "executed", "source-digest", "toolchain-digest", "clean", "bootstrap-artifact")]
let dirty = [seed_platform_record_evidence("linux-x86_64", "artifact", "digest", "executed", "source-digest", "toolchain-digest", "dirty", "bootstrap-artifact"), seed_platform_record_evidence("macos-arm64", "artifact", "digest", "executed", "source-digest", "toolchain-digest", "clean", "bootstrap-artifact"), seed_platform_record_evidence("windows-x86_64", "artifact", "digest", "executed", "source-digest", "toolchain-digest", "clean", "bootstrap-artifact")]
let first = {"artifact": "bytecode-v1", "digest": "digest-v1"}
let second = {"artifact": "bytecode-v1", "digest": "digest-v1"}
let mismatch = {"artifact": "bytecode-v2", "digest": "digest-v2"}
let ok = seed_self_rebuild_evidence(first, second, valid, targets)
let blocked = seed_self_rebuild_evidence(first, mismatch, dirty, targets)
say seed_platform_evidence_matrix_valid(valid, targets)
say seed_platform_evidence_matrix_valid(dirty, targets)
say ok["status"]
say ok["supported"]
say ok["native_independent"]
say blocked["status"]
say blocked["supported"]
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
if [[ "${lines[*]}" != "true false candidate_self_rebuild_evidence true false candidate_self_rebuild_blocked false" ]]; then
  echo "unexpected A12/A13 evidence output: ${lines[*]}" >&2
  exit 1
fi
printf 'A12/A13 candidate evidence gate passed: clean-platform provenance fields, cross-target matrix rejection, deterministic two-pass byte equality, and blocked mismatch status\n'
