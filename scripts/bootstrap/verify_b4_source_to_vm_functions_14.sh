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
runner=$(mktemp "$ROOT_DIR/.zepa-source-vm-functions.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b4/compiler_driver.zp"
import "bootstrap/b3/vm.zp"
let add = driver_seed_compile_source("fn add(a, b):\n    return a + b\nsay add(2, 3)", "add.zp")
let implicit = driver_seed_compile_source("fn implicit():\n    say 4\nsay implicit()", "implicit.zp")
let nested = driver_seed_compile_source("fn inner(value):\n    return value + 1\nfn outer(value):\n    return inner(value)\nsay outer(4)", "nested.zp")
let factorial = driver_seed_compile_source("fn factorial(n):\n    if n == 0:\n        return 1\n    return n * factorial(n - 1)\nsay factorial(5)", "factorial.zp")
let cross_frame = driver_seed_compile_source("fn raise_number():\n    raise 7\ntry:\n    say raise_number()\ncatch err:\n    say err\nsay 9", "cross_frame.zp")
let safe = driver_seed_compile_source("fn safe():\n    try:\n        raise 6\n    catch err:\n        return err\nsay safe()", "safe.zp")
let arity = driver_seed_compile_source("fn one(value):\n    return value\nsay one()", "arity.zp")
let outside = driver_seed_compile_source("return 1", "outside.zp")
let nested_function = driver_seed_compile_source("fn outer():\n    fn inner():\n        return 1\n    return 2", "nested_function.zp")
let add_result = vm_run(add["instructions"])
let implicit_result = vm_run(implicit["instructions"])
let nested_result = vm_run(nested["instructions"])
let factorial_result = vm_run(factorial["instructions"])
let cross_result = vm_run(cross_frame["instructions"])
let safe_result = vm_run(safe["instructions"])
let arity_result = vm_run(arity["instructions"])
say add_result["error"]
say add_result["output"][0]
say len(implicit_result["output"])
say implicit_result["output"][0]
say implicit_result["output"][1]
say nested_result["output"][0]
say factorial_result["output"][0]
say cross_result["output"][0]
say cross_result["output"][1]
say safe_result["output"][0]
say arity["error"]
say outside["status"]
say outside["error"]
say nested_function["status"]
EOF
cat > "$expected" <<'EOF'
none
5
2
4
none
5
120
7
9
6
typed_ir_promotion_error
compile_error
return_outside_function
compiled_slice
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
cmp "$out" "$expected"
printf 'B4 functions gate passed: return, named calls, implicit none, recursion, frame-crossing catch, arity diagnostics, and scope boundaries\n'
