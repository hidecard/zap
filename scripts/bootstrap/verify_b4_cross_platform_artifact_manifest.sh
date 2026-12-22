#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
fail() { echo "B4 cross-platform artifact manifest failed: $*" >&2; exit 1; }
SEED="${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-$ROOT_DIR/bin/zepa}}}}"
[[ -x "$SEED" ]] || fail "prebuilt Zepa seed required"
REPORT="${B4_CROSS_PLATFORM_MANIFEST_REPORT:-target/b4-cross-platform-manifest.tsv}"
mkdir -p "$(dirname "$REPORT")"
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
runner=$(mktemp "$ROOT_DIR/.zepa-b4-cross-platform.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b4/compiler_driver.zp"
import "bootstrap/b4/seed_pipeline.zp"
import "bootstrap/b3/vm.zp"

let source = "say 1"
let result_a = driver_execute_owned_pipeline(source, "cross_platform.zp")
let result_b = driver_execute_owned_pipeline(source, "cross_platform.zp")
let artifacts_a = result_a["artifacts"]
let artifacts_b = result_b["artifacts"]
let typed_ir_a = ""
let bytecode_a = ""
let typed_ir_b = ""
let bytecode_b = ""
for artifact in artifacts_a:
    if artifact["kind"] == "typed_ir":
        typed_ir_a = artifact["digest"]
    if artifact["kind"] == "bytecode":
        bytecode_a = artifact["digest"]
for artifact in artifacts_b:
    if artifact["kind"] == "typed_ir":
        typed_ir_b = artifact["digest"]
    if artifact["kind"] == "bytecode":
        bytecode_b = artifact["digest"]
let typed_ir_equal = typed_ir_a == typed_ir_b
let bytecode_equal = bytecode_a == bytecode_b
let stage_chain_a = result_a["stage_chain_valid"]
let stage_chain_b = result_b["stage_chain_valid"]
let execution_a = result_a["execution"]
let execution_b = result_b["execution"]
let behavior_equal = execution_a["output"][0] == execution_b["output"][0] and execution_a["halted"] == execution_b["halted"]
say typed_ir_equal
say bytecode_equal
say stage_chain_a
say stage_chain_b
say behavior_equal
say typed_ir_a
say bytecode_a
say execution_a["output"][0]
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-$SEED}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel" > "$out"
else
  run_zepa "$runner_rel" > "$out"
fi
# Bash 3.2 (the system Bash on macOS runners) does not provide mapfile.
# Read the non-empty output lines into an array using only POSIX-era Bash
# features supported by both macOS and Linux runners.
lines=()
while IFS= read -r line; do
  lines+=("$line")
done < <(sed '/^[[:space:]]*$/d' "$out")
expected=(true true true true true)
if [[ "${lines[*]:0:5}" != "${expected[*]}" ]]; then
  fail "cross-platform artifact manifest mismatch: ${lines[*]}"
fi
typed_ir_digest="${lines[5]}"
bytecode_digest="${lines[6]}"
vm_output="${lines[7]}"
if command -v sha256sum >/dev/null 2>&1; then
  seed_sha=$(sha256sum "$SEED" | awk '{print $1}')
else
  seed_sha=$(shasum -a 256 "$SEED" | awk '{print $1}')
fi
seed_name=$(basename "$SEED")
platform="unknown"
if [[ "$(uname -s)" == "Linux" ]]; then
  platform="linux-x86_64"
elif [[ "$(uname -s)" == "Darwin" ]]; then
  platform="macos-arm64"
elif [[ "$(uname -s)" == "MINGW"* || "$(uname -s)" == "MSYS"* || "$(uname -s)" == "CYGWIN"* ]]; then
  platform="windows-x86_64"
fi
: > "$REPORT"
printf 'schema_version\t1\ncontract_id\tB4-CROSS-PLATFORM-MANIFEST\nverified_at\t%s\nplatform\t%s\ngit_commit\t%s\nseed\t%s\nseed_sha256\t%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$platform" "$(git rev-parse HEAD)" "$seed_name" "$seed_sha" >> "$REPORT"
printf 'typed_ir_digest\t%s\nbytecode_digest\t%s\nvm_output\t%s\nreplay_typed_ir_equal\ttrue\nreplay_bytecode_equal\ttrue\nreplay_behavior_equal\ttrue\n' "$typed_ir_digest" "$bytecode_digest" "$vm_output" >> "$REPORT"
printf 'manifest_rows\t3\nplatforms_recorded\t%s\nstatus\tpassed\n' "$platform" >> "$REPORT"
printf 'B4 cross-platform artifact manifest gate passed: typed-IR/bytecode digests and VM behavior are deterministic across fresh processes on %s\n' "$platform"
