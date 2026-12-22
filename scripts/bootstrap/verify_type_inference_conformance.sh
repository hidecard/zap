#!/usr/bin/env bash
# Type-inference conformance gate (compiler maturity P0, increment 2).
# Valid corpus: `zepa check --json` ok=true AND program runs with expected
# stdout (inference must not reject valid programs, runtime must agree).
# Invalid corpus: `zepa check --json` must fail nonzero with ok=false and a
# TypeError diagnostic (code ZEPA-TYPE-001 where emitted) — static rejection
# before runtime, per TYPECHECK_CONFORMANCE_MATRIX.
# Shapes extend the bounded TC-001..TC-012 fixtures compositionally
# (nested calls, collection elements, generics, narrowing, option/result,
# conditional branches, closure/class/import valid paths).
# Requires ZEPA_BIN (CI quality job sets it); SKIP only when no binary.
set -uo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
[ -x "$ZEPA_BIN" ] || ZEPA_BIN="$ZEPA_BIN.exe"
if [ ! -x "$ZEPA_BIN" ]; then echo "SKIP: no Zepa binary"; exit 0; fi
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
pass=0; fail=0
project() { # name ; main.zp on stdin ; echoes project dir
  local dir="$TMP/$1"; mkdir -p "$dir"
  printf '[package]\nname = "%s"\nversion = "0.1.0"\nmain = "main.zp"\n' "$1" > "$dir/zepa.toml"
  cat > "$dir/main.zp"; echo "$dir"
}
valid() { # name expected_stdout ; program on stdin
  local name="$1" expected="$2" dir out chk
  dir="$(project "$name")"
  chk="$("$ZEPA_BIN" check --json "$dir" 2>&1)"
  if ! echo "$chk" | grep -q '"ok": *true'; then
    fail=$((fail+1)); echo "FAIL valid:$name check rejected: $chk"; return
  fi
  if out="$("$ZEPA_BIN" run "$dir/main.zp" 2>"$TMP/$name.err")" && [ "$out" = "$expected" ]; then
    pass=$((pass+1)); echo "PASS valid:$name"
  else
    fail=$((fail+1)); echo "FAIL valid:$name expected=[$expected] got=[$out] err=[$(cat "$TMP/$name.err")]"
  fi
}
invalid() { # name ; program on stdin
  local name="$1" dir chk
  dir="$(project "$name")"
  if chk="$("$ZEPA_BIN" check --json "$dir" 2>&1)"; then
    fail=$((fail+1)); echo "FAIL invalid:$name check unexpectedly passed: $chk"
  elif echo "$chk" | grep -q '"ok": *false' && echo "$chk" | grep -q 'TypeError'; then
    pass=$((pass+1)); echo "PASS invalid:$name"
  else
    fail=$((fail+1)); echo "FAIL invalid:$name no TypeError diagnostic: $chk"
  fi
}

valid annotated_arith "3" <<'EOF'
let value: number = 1 + 2
say value
EOF

valid nested_call_return "14" <<'EOF'
fn double(value: number) -> number:
    return value * 2
fn quad(value: number) -> number:
    return double(double(value))
let result: number = quad(3) + 2
say result
EOF

valid collection_element "20" <<'EOF'
let values: list<number> = [10, 20, 30]
let second: number = values[1]
say second
EOF

valid nested_collection "7" <<'EOF'
let grid: list<list<number>> = [[1, 2], [7, 8]]
let cell: number = grid[1][0]
say cell
EOF

valid map_element "42" <<'EOF'
let scores: map<text, number> = {"zepa": 42}
let score: number = scores["zepa"]
say score
EOF

valid generic_identity_both "zepa" <<'EOF'
fn identity<T>(value: T) -> T:
    return value
let numeric: number = identity(1)
let textual: text = identity("zepa")
say textual
EOF

valid option_narrowing "7" <<'EOF'
fn need_number(value: number) -> number:
    return value
let maybe: option<number> = some(7)
if is_some(maybe):
    say need_number(maybe)
EOF

valid result_payload "ok" <<'EOF'
let outcome: result<number> = ok(1)
say "ok"
EOF

valid conditional_branches "1" <<'EOF'
let value: number = if true then 1 else 2
say value
EOF

valid closure_capture_typed "15" <<'EOF'
fn make_adder(n: number):
    fn add(x: number) -> number:
        return x + n
    return add
let add5 = make_adder(5)
say add5(10)
EOF

valid class_method_typed "Hello, Zepa" <<'EOF'
class User:
    fn init(self, name):
        self.name = name
    fn greet(self):
        return "Hello, " + self.name
let user = new("User", "Zepa")
say user.greet()
EOF

# import: typed library beside main (cross-module generic shape, TC/A3)
mkdir -p "$TMP/import_typed"
printf '[package]\nname = "import_typed"\nversion = "0.1.0"\nmain = "main.zp"\n' > "$TMP/import_typed/zepa.toml"
cat > "$TMP/import_typed/typed_lib.zp" <<'EOF'
export fn identity<T>(value: T) -> T:
    return value
EOF
cat > "$TMP/import_typed/main.zp" <<'EOF'
import "typed_lib"
let number_value: number = identity(1)
say number_value
EOF
chk="$("$ZEPA_BIN" check --json "$TMP/import_typed" 2>&1)"
out="$("$ZEPA_BIN" run "$TMP/import_typed/main.zp" 2>&1)"
if echo "$chk" | grep -q '"ok": *true' && [ "$out" = "1" ]; then
  pass=$((pass+1)); echo "PASS valid:import_typed"
else
  fail=$((fail+1)); echo "FAIL valid:import_typed chk=[$chk] out=[$out]"
fi

invalid annotation_mismatch <<'EOF'
let value: number = "two"
EOF

invalid arg_mismatch <<'EOF'
fn need_number(value: number):
    return value
let answer: number = need_number("bad")
EOF

invalid nested_call_mismatch <<'EOF'
fn double(value: number) -> number:
    return value * 2
let label: text = double(3)
EOF

invalid collection_element_mismatch <<'EOF'
let values: list<number> = [1, 2]
let first: text = values[0]
EOF

invalid map_element_mismatch <<'EOF'
let scores: map<text, number> = {"zepa": 42}
let label: text = scores["zepa"]
EOF

invalid generic_return_mismatch <<'EOF'
fn broken<T>(value: T) -> T:
    return "wrong"
let value: number = broken(1)
EOF

invalid option_payload_mismatch <<'EOF'
let maybe: option<number> = some("zepa")
EOF

invalid bool_none_mismatch <<'EOF'
let flag: bool = 1
EOF

echo "type inference conformance: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
