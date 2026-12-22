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
runner=$(mktemp "$ROOT_DIR/.zepa-source-vm-control-flow.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b4/compiler_driver.zp"
import "bootstrap/b3/vm.zp"
let yes = driver_seed_compile_source("if true:\n    say 7\nelse:\n    say 9", "yes.zp")
let no = driver_seed_compile_source("if false:\n    say 7\nelse:\n    say 9", "no.zp")
let no_else = driver_seed_compile_source("if false:\n    say 7\nsay 3", "no_else.zp")
let nested = driver_seed_compile_source("if false:\n    if true:\n        say 1\n    else:\n        say 2\nelse:\n    say 3", "nested.zp")
let missing = driver_seed_compile_source("if true:\nsay 1", "missing.zp")
let rebuilt = driver_seed_self_rebuild("if false:\n    say 1\nelse:\n    say 2", "rebuild.zp")
say yes["status"]
if yes["status"] == "compiled_slice":
    say vm_run(yes["instructions"])["output"][0]
else:
    say "compile_error"
say no["status"]
if no["status"] == "compiled_slice":
    say vm_run(no["instructions"])["output"][0]
else:
    say "compile_error"
say no_else["status"]
if no_else["status"] == "compiled_slice":
    say vm_run(no_else["instructions"])["output"][0]
else:
    say "compile_error"
say nested["status"]
if nested["status"] == "compiled_slice":
    say vm_run(nested["instructions"])["output"][0]
else:
    say "compile_error"
say missing["status"]
if missing["status"] == "compile_error":
    say "diagnostic_present"
else:
    say "diagnostic_missing"
say rebuilt["status"]
say rebuilt["byte_equal"]
EOF
cat > "$expected" <<'EOF'
compiled_slice
7
compiled_slice
9
compiled_slice
3
compiled_slice
3
compile_error
diagnostic_present
reproducible
true
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
cmp "$out" "$expected"
printf 'B4 control-flow source-to-VM gate passed: if/else, nested branches, fall-through, diagnostics, and deterministic rebuild\n'
