#!/usr/bin/env bash
# Parser conformance gate (compiler maturity P0, increment 1).
# Valid corpus: programs must run and print expected stdout.
# Invalid corpus: programs must fail nonzero with a diagnostic mentioning
# a location (line:col) or an error keyword; never crash silently.
# Requires ZEPA_BIN (CI quality job sets it); SKIP-exits only when unset
# AND no default binary exists, mirroring other bootstrap gates.
set -uo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
[ -x "$ZEPA_BIN" ] || ZEPA_BIN="$ZEPA_BIN.exe"
if [ ! -x "$ZEPA_BIN" ]; then echo "SKIP: no Zepa binary"; exit 0; fi
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
pass=0; fail=0
valid() { # name expected_stdout ; program on stdin
  local name="$1" expected="$2"
  cat > "$TMP/$name.zp"
  local out
  if out="$("$ZEPA_BIN" run "$TMP/$name.zp" 2>"$TMP/$name.err")" && [ "$out" = "$expected" ]; then
    pass=$((pass+1)); echo "PASS valid:$name"
  else
    fail=$((fail+1)); echo "FAIL valid:$name expected=[$expected] got=[$out] err=[$(cat "$TMP/$name.err")]"
  fi
}
invalid() { # name ; program on stdin
  local name="$1"
  cat > "$TMP/$name.zp"
  local out
  if out="$("$ZEPA_BIN" run "$TMP/$name.zp" 2>&1)"; then
    fail=$((fail+1)); echo "FAIL invalid:$name unexpectedly succeeded out=[$out]"
  elif echo "$out" | grep -qiE '[0-9]+:[0-9]+|error|invalid|unexpected|expected'; then
    pass=$((pass+1)); echo "PASS invalid:$name"
  else
    fail=$((fail+1)); echo "FAIL invalid:$name no diagnostic out=[$out]"
  fi
}

valid nested_blocks "3" <<'EOF'
let total = 0
for i in range(3):
    if i > 0:
        for j in range(i):
            total = total + 1
say total
EOF

valid nested_fn_closure "15" <<'EOF'
fn make_adder(n):
    fn add(x):
        return x + n
    return add
let add5 = make_adder(5)
say add5(10)
EOF

valid closure_capture_loop "3" <<'EOF'
let fns = []
for i in range(3):
    fn get():
        return i
    fns = append(fns, get)
say len(fns)
EOF

valid class_method_field "Hello, Zepa" <<'EOF'
class User:
    fn init(self, name):
        self.name = name
    fn greet(self):
        return "Hello, " + self.name
let user = new("User", "Zepa")
say user.greet()
EOF

valid class_extends_override "woof" <<'EOF'
class Animal:
    fn speak(self):
        return "sound"
class Dog extends Animal:
    fn speak(self):
        return "woof"
let dog = new("Dog")
say dog.speak()
EOF

valid generic_fn "zepa" <<'EOF'
fn identity<T>(value: T) -> T:
    return value
say identity("zepa")
EOF

valid multiline_list "6" <<'EOF'
let xs = [
    1,
    2,
    3,
]
say sum(xs)
EOF

valid multiline_call "7" <<'EOF'
fn add(a, b):
    return a + b
say add(
    3,
    4,
)
EOF

valid multiline_map "42" <<'EOF'
let m = {
    "score": 42,
    "name": "zepa",
}
say m["score"]
EOF

valid deep_nesting_expr "25" <<'EOF'
say ((1 + 2) * (3 + 4)) + ((5 - 1) * 1)
EOF

valid while_break_continue "3" <<'EOF'
let i = 0
let total = 0
while true:
    i = i + 1
    if i == 3:
        continue
    if i > 4:
        break
    total = total + 1
say total
EOF

valid try_except "caught" <<'EOF'
try:
    raise "boom"
except e:
    say "caught"
EOF

# import/export: module file created beside main
cat > "$TMP/helper_mod.zp" <<'EOF'
export fn double(x):
    return x * 2
EOF
valid import_export "8" <<'EOF'
import "helper_mod.zp"
say double(4)
EOF

# absolute module paths stay rejected (security boundary, not a fixture
# convenience): the same helper by absolute path must fail
invalid absolute_import <<EOF
import "$TMP/helper_mod.zp"
say double(4)
EOF

invalid missing_block <<'EOF'
if true
    say "x"
EOF

invalid unclosed_paren <<'EOF'
say (1 + 2
EOF

invalid unclosed_string <<'EOF'
say "unterminated
EOF

invalid bad_indent <<'EOF'
fn f():
say 1
EOF

invalid invalid_import <<'EOF'
import "no_such_module_xyz.zp"
say 1
EOF

invalid return_outside_fn <<'EOF'
return 5
EOF

invalid break_outside_loop <<'EOF'
break
EOF

invalid generic_empty_params <<'EOF'
fn empty<>(value: number) -> number:
    return value
say empty(1)
EOF

echo "parser conformance: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
