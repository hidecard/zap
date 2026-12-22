#!/usr/bin/env bash
# Typed IR generalization gate (compiler maturity P0).
# General programs (not bounded fixtures) through the Zepa-owned candidate
# producer: emit_inferred_program_typed_ir twice per program, then
# typed_ir_general_contract must report valid (schema/spans/node shapes +
# deterministic repeat emission). A failing category is a real
# generalization gap in bootstrap/b2/typed_ir.zp — fix there, do not
# weaken this gate.
set -uo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/native/target/release/zepa}}}}"
[ -x "$ZEPA_BIN" ] || ZEPA_BIN="$ROOT_DIR/bin/zepa"
[ -x "$ZEPA_BIN" ] || ZEPA_BIN="$ZEPA_BIN.exe"
if [ ! -x "$ZEPA_BIN" ]; then echo "SKIP: no Zepa binary"; exit 0; fi
runner="$(mktemp "$ROOT_DIR/.zepa-typed-ir-general.XXXXXX.zp")"
out="$(mktemp)"
trap 'rm -f "$runner" "$out"' EXIT
cat > "$runner" <<'ZP'
import "bootstrap/b2/typed_ir.zp"
fn check(name, source):
    let first = from_json(emit_inferred_program_typed_ir(source, name + ".zp"))
    let second = from_json(emit_inferred_program_typed_ir(source, name + ".zp"))
    let contract = typed_ir_general_contract(first, second)
    say name + ":" + str(contract["valid"]) + ":" + str(contract["node_count"])
check("simple_fn", "fn add(a: number, b: number) -> number:\n    return a + b\nsay add(1, 2)")
check("nested_fn", "fn outer(x):\n    fn inner(y):\n        return y * 2\n    return inner(x)\nsay outer(3)")
check("recursive_fn", "fn fact(n):\n    if n <= 1:\n        return 1\n    return n * fact(n - 1)\nsay fact(5)")
check("loop_conditional", "let total = 0\nfor i in range(5):\n    if i > 1:\n        total = total + i\nsay total")
check("while_break", "let i = 0\nwhile true:\n    i = i + 1\n    if i > 3:\n        break\nsay i")
check("class_method", "class User:\n    fn init(self, name):\n        self.name = name\n    fn greet(self):\n        return self.name\nlet user = new(\"User\", \"Zepa\")\nsay user.greet()")
check("closure_capture", "fn make_adder(n):\n    fn add(x):\n        return x + n\n    return add\nlet add5 = make_adder(5)\nsay add5(10)")
check("try_raise", "try:\n    raise \"boom\"\nexcept e:\n    say \"caught\"")
check("generic_collection", "fn identity<T>(value: T) -> T:\n    return value\nlet xs = [identity(1), identity(2)]\nsay sum(xs)")
ZP
if ! "$ZEPA_BIN" "$(basename "$runner")" > "$out" 2>&1; then
  echo "FAIL typed-ir generalization runner:"; cat "$out"; exit 1
fi
cat "$out"
fail=0
for name in simple_fn nested_fn recursive_fn loop_conditional while_break class_method closure_capture try_raise generic_collection; do
  if grep -qE "^${name}:true:[1-9][0-9]*" "$out"; then
    echo "PASS typed-ir:$name"
  else
    echo "FAIL typed-ir:$name"; fail=1
  fi
done
[ "$fail" -eq 0 ] && echo "typed IR generalization gate passed: 9 general programs"
exit "$fail"
