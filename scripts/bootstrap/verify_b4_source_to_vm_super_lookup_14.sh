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
runner=$(mktemp "$ROOT_DIR/.zepa-source-vm-super-lookup.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b4/compiler_driver.zp"
import "bootstrap/b3/vm.zp"
let chain = driver_seed_compile_source("class Base:\n    fn value(self):\n        return 1\n    fn __init__(self, value):\n        set self.value = value\n        return self\nclass Middle extends Base:\n    fn value(self):\n        return super().value() + 1\nclass Child extends Middle:\n    fn value(self):\n        return super().value() + 1\n    fn __init__(self, value):\n        super().__init__(value)\n        return self\nlet child = Child(7)\nsay child.value()\nsay child.value", "chain.zp")
let override = driver_seed_compile_source("class Base:\n    fn value(self):\n        return 1\nclass Child extends Base:\n    fn value(self):\n        return super().value() + 4\nlet child = Child()\nsay child.value()", "override.zp")
let no_parent = driver_seed_compile_source("class Base:\n    fn value(self):\n        return super().value()\nlet base = Base()\nsay base.value()", "no_parent.zp")
let canonical = driver_seed_compile_ast_source("class Base:\n    fn value(self):\n        return 1\n    fn __init__(self, value):\n        self.value = value\n        return self\nclass Middle extends Base:\n    fn value(self):\n        return super().value() + 1\nclass Child extends Middle:\n    fn value(self):\n        return super().value() + 1\n    fn __init__(self, value):\n        super().__init__(value)\n        return self\nlet child = Child(7)\nsay child.value()\nsay child.value", "canonical.zp")
let chain_result = vm_run(chain["instructions"])
let override_result = vm_run(override["instructions"])
let no_parent_result = vm_run(no_parent["instructions"])
let canonical_result = vm_run(canonical["instructions"])
say chain_result["error"]
say chain_result["output"][0]
say chain_result["output"][1]
say override_result["output"][0]
say no_parent_result["error"]
say canonical["status"]
say canonical_result["error"]
say canonical_result["output"][0]
say canonical_result["output"][1]
EOF
cat > "$expected" <<'EOF'
none
3
7
5
super_no_parent:Base
compiled_ast_slice
none
3
7
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
cmp "$out" "$expected"
printf 'B4 super lookup gate passed: multi-level parent dispatch, super method/constructor calls, overrides, canonical AST path, and no-parent diagnostics\n'
