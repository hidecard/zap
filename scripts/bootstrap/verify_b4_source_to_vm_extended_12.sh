#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "${BASH_SOURCE[0]%/*}/../.." && pwd)"
cd "$ROOT_DIR"
run_zepa() {
  if [[ -x "$ROOT_DIR/bin/zepa.exe" ]]; then "$ROOT_DIR/bin/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa.exe" ]]; then "$ROOT_DIR/native/target/release/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa.exe" ]]; then "$ROOT_DIR/native/target/debug/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/bin/zepa" ]]; then "$ROOT_DIR/bin/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa" ]]; then "$ROOT_DIR/native/target/release/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa" ]]; then "$ROOT_DIR/native/target/debug/zepa" "$@"
  else cargo run --quiet --release --locked --manifest-path native/Cargo.toml -- "$@"
  fi
}
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env" || true
runner=$(mktemp "$ROOT_DIR/.zepa-source-vm-extended.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b4/compiler_driver.zp"
import "bootstrap/b3/vm.zp"
let variables = driver_seed_compile_source("let base: number = 20\nlet extra: number = 22\nsay base + extra", "variables.zp")
let identity = driver_seed_compile_source("say identity(42)", "identity.zp")
let absolute = driver_seed_compile_source("say abs(-7)", "abs.zp")
let text = driver_seed_compile_source("say \"Zepa\"", "text.zp")
let boolean = driver_seed_compile_source("say true and false", "boolean.zp")
let negation = driver_seed_compile_source("say not false", "negation.zp")
let list_literal = driver_seed_compile_source("say [1, 2]", "list.zp")
let map_literal = driver_seed_compile_source("say {\"ok\": true}", "map.zp")
let bad = driver_seed_compile_source("say missing", "bad.zp")
let rebuilt = driver_seed_self_rebuild("say 2 * 3", "rebuild.zp")
let identity_state = vm_run(identity["instructions"])
let text_state = vm_run(text["instructions"])
let negation_state = vm_run(negation["instructions"])
let list_state = vm_run(list_literal["instructions"])
let map_state = vm_run(map_literal["instructions"])
say variables["status"]
say identity["status"]
say identity_state["halted"]
say identity_state["output"][0]
say text["status"]
say text_state["output"][0]
say negation["status"]
say negation_state["output"][0]
say absolute["status"]
say boolean["status"]
say list_literal["status"]
say json(list_state["output"][0])
say map_literal["status"]
say json(map_state["output"][0])
say bad["status"]
say bad["error"]
say rebuilt["status"]
EOF
cat > "$expected" <<'EOF'
compiled_slice
compiled_slice
true
42
compiled_slice
Zepa
compiled_slice
true
compile_error
compiled_slice
compiled_slice
[1,2]
compiled_slice
{"entries":[{"key":"ok","value":true}],"vm_map":true}
compile_error
typed_ir_promotion_error
reproducible
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then "$ZEPA_BIN" "$runner_rel"; else run_zepa "$runner_rel"; fi > "$out"
cmp "$out" "$expected"
printf 'B4 extended source-to-VM gate passed: driver-owned supported execution, explicit unsupported-feature failures, and self-rebuild determinism\n'
