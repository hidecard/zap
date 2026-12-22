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
runner=$(mktemp "$ROOT_DIR/.zepa-source-vm-classes.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b4/compiler_driver.zp"
import "bootstrap/b3/vm.zp"
let receiver = driver_seed_compile_source("class Counter:\n    fn get(self):\n        return self\nlet counter = Counter()\nsay counter.get()", "receiver.zp")
let method_args = driver_seed_compile_source("class Calculator:\n    fn add(self, value):\n        return value + 2\nlet calculator = Calculator()\nsay calculator.add(5)", "method_args.zp")
let two_methods = driver_seed_compile_source("class Pair:\n    fn left(self):\n        return 1\n    fn right(self):\n        return 2\nlet pair = Pair()\nsay pair.left()\nsay pair.right()", "two_methods.zp")
let missing_body = driver_seed_compile_source("class Empty:", "missing_body.zp")
let nested_class = driver_seed_compile_source("fn outer():\n    class Inner:\n        fn get(self):\n            return 1\n    return 2", "nested_class.zp")
let receiver_result = vm_run(receiver["instructions"])
let method_result = vm_run(method_args["instructions"])
let two_result = vm_run(two_methods["instructions"])
say receiver_result["error"]
say json(receiver_result["output"][0])
say method_result["output"][0]
say two_result["output"][0]
say two_result["output"][1]
say missing_body["status"]
say missing_body["error"]
say nested_class["status"]
say nested_class["error"]
EOF
cat > "$expected" <<'EOF'
none
{"class_name":"Counter","fields":[],"object":true}
7
1
2
compile_error
missing_class_body
compile_error
nested_class_unsupported
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
cmp "$out" "$expected"
printf 'B4 classes gate passed: class descriptors, instances, receiver frames, method arguments, multiple methods, and diagnostics\n'
