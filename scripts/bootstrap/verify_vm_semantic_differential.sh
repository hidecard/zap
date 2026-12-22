#!/usr/bin/env bash
# VM semantic + differential gate (compiler maturity plan 7.6 / 9.1).
#
# Opcode coverage (66/66, 31/31 builtins) is already pinned by
# verify_b4_vm_opcode_coverage.sh. This gate pins BEHAVIOR:
#
#   pin tier   Programs with hand-derived expected stdout, run on the
#              Rust reference binary ($ZEPA_BIN). Categories: integer /
#              numeric, string encoding, empty + nested collections,
#              mutation, recursion / call stack, closure lifetime,
#              exception propagation, option/result, short-circuit,
#              large input, deterministic map/json output.
#   diff tier  Programs whose exact surface is deliberately NOT pinned
#              here (number formatting, division by zero, unicode len,
#              aliasing print form, option print form). When a genuine
#              Zepa-produced seed is supplied via $ZEPA_SEED_BIN, stdout
#              (CRLF-normalized) and exit class must match the Rust
#              reference exactly. Without a seed this tier is counted
#              as skipped, never silently passed: wire this gate into
#              a job that produces the seed (c-backend / platform
#              evidence) with ZEPA_SEED_BIN set, or the diff tier
#              proves nothing. Pin tier also runs differentially
#              when a seed is present.
#   error tier Invalid operations must fail nonzero with a diagnostic
#              on the reference; on the seed they must fail nonzero or
#              print an "error:" line (declared divergence: seed
#              dispatch reports guest errors on stdout).
#
# Determinism: every pin program runs twice on $ZEPA_BIN; normalized
# stdout must be byte-identical.
#
# Requires ZEPA_BIN (CI quality job sets it); SKIP-exits only when no
# binary exists, mirroring verify_parser_conformance.sh. CI wiring
# must guard with test -x "$ZEPA_BIN" so a missing binary cannot
# false-green. This gate does not certify anything by itself.
set -uo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
[ -x "$ZEPA_BIN" ] || ZEPA_BIN="$ZEPA_BIN.exe"
if [ ! -x "$ZEPA_BIN" ]; then echo "SKIP: no Zepa binary"; exit 0; fi
SEED_BIN="${ZEPA_SEED_BIN:-${ZAP_SEED_BIN:-}}"
if [ -n "$SEED_BIN" ] && [ ! -x "$SEED_BIN" ]; then
  echo "FAIL: ZEPA_SEED_BIN set but not executable: $SEED_BIN"; exit 1
fi
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
pass=0; fail=0; skipped=0

normalize() { tr -d '\r'; }

# run_capture <bin> <file> ; sets OUT (normalized stdout+stderr merged
# only where noted) -- here stdout only, ERR separate, CODE exit code.
run_capture() {
  local bin="$1" file="$2"
  OUT="$("$bin" run "$file" 2>"$TMP/stderr.txt" | normalize)"
  CODE="${PIPESTATUS[0]}"
  ERR="$(normalize < "$TMP/stderr.txt")"
}

pin() { # name expected_stdout ; program on stdin
  local name="$1" expected="$2"
  cat > "$TMP/$name.zp"
  run_capture "$ZEPA_BIN" "$TMP/$name.zp"
  local first_out="$OUT" first_code="$CODE"
  run_capture "$ZEPA_BIN" "$TMP/$name.zp"
  if [ "$first_code" -eq 0 ] && [ "$first_out" = "$expected" ] && [ "$OUT" = "$first_out" ]; then
    pass=$((pass+1)); echo "PASS pin:$name"
  else
    fail=$((fail+1))
    echo "FAIL pin:$name expected=[$expected] got=[$first_out] code=$first_code err=[$ERR]"
  fi
  if [ -n "$SEED_BIN" ]; then
    run_capture "$SEED_BIN" "$TMP/$name.zp"
    if [ "$CODE" -eq 0 ] && [ "$OUT" = "$expected" ]; then
      pass=$((pass+1)); echo "PASS diff-pin:$name"
    else
      fail=$((fail+1))
      echo "FAIL diff-pin:$name seed expected=[$expected] got=[$OUT] code=$CODE err=[$ERR]"
    fi
  fi
}

diff_only() { # name ; program on stdin. Rust vs seed must agree.
  local name="$1"
  cat > "$TMP/$name.zp"
  if [ -z "$SEED_BIN" ]; then
    skipped=$((skipped+1)); echo "SKIP diff:$name (no ZEPA_SEED_BIN)"; return
  fi
  run_capture "$ZEPA_BIN" "$TMP/$name.zp"
  local ref_out="$OUT" ref_code="$CODE"
  run_capture "$SEED_BIN" "$TMP/$name.zp"
  local ref_class=ok seed_class=ok
  [ "$ref_code" -ne 0 ] && ref_class=err
  [ "$CODE" -ne 0 ] && seed_class=err
  if [ "$OUT" = "$ref_out" ] && [ "$seed_class" = "$ref_class" ]; then
    pass=$((pass+1)); echo "PASS diff:$name"
  else
    fail=$((fail+1))
    echo "FAIL diff:$name rust=[$ref_out] code=$ref_code seed=[$OUT] code=$CODE"
  fi
}

error_case() { # name ; program on stdin
  local name="$1"
  cat > "$TMP/$name.zp"
  run_capture "$ZEPA_BIN" "$TMP/$name.zp"
  if [ "$CODE" -ne 0 ] && echo "$OUT $ERR" | grep -qiE 'error|invalid|out of range|not found|undefined|unknown'; then
    pass=$((pass+1)); echo "PASS error:$name"
  else
    fail=$((fail+1)); echo "FAIL error:$name code=$CODE out=[$OUT] err=[$ERR]"
  fi
  if [ -n "$SEED_BIN" ]; then
    run_capture "$SEED_BIN" "$TMP/$name.zp"
    if [ "$CODE" -ne 0 ] || echo "$OUT" | grep -qi '^error'; then
      pass=$((pass+1)); echo "PASS diff-error:$name"
    else
      fail=$((fail+1)); echo "FAIL diff-error:$name seed code=$CODE out=[$OUT]"
    fi
  fi
}

# ---- pin tier: numeric ----
pin int_arith_precedence "14" <<'EOF'
say 2 + 3 * 4
EOF


pin numeric_compare_logic "true
false" <<'EOF'
say 3 < 4 and 4 <= 4
say 3 > 4 or false
EOF

pin short_circuit_no_eval "safe" <<'EOF'
fn boom():
    raise "must not run"
let ok = true or boom()
say "safe"
EOF

# ---- pin tier: strings ----
pin string_concat_len "zepa!
4" <<'EOF'
let s = "zepa" + "!"
say s
say len(s)
EOF

pin string_ops "true
true
ap" <<'EOF'
say starts_with("zepa-lang", "zepa")
say ends_with("zepa-lang", "lang")
say substring("zepa", 1, 3)
EOF

pin string_split_join "a-b-c" <<'EOF'
let parts = split("a,b,c", ",")
say join(parts, "-")
EOF

# ---- pin tier: collections ----
pin empty_collection "0
0" <<'EOF'
say len([])
say len({})
EOF

pin nested_collection "30" <<'EOF'
let grid = [[1, 2], [3, 4]]
say grid[1][0] * 10
EOF

pin list_mutation_assign "9" <<'EOF'
let xs = [1, 2, 3]
xs[0] = 9
say xs[0]
EOF

pin map_mutation_read "42" <<'EOF'
let m = {"score": 1}
m["score"] = 42
say m["score"]
EOF

pin list_append_sort "a,b,c" <<'EOF'
let xs = sort(["c", "a", "b"])
say join(xs, ",")
EOF

pin map_json_sorted_keys '{"a":1,"b":2}' <<'EOF'
say json({"b": 2, "a": 1})
EOF

pin json_roundtrip "zepa" <<'EOF'
let restored = from_json(json({"name": "zepa", "n": 42}))
say restored["name"]
EOF

pin nested_equality "true" <<'EOF'
say [1, [2, 3]] == [1, [2, 3]]
EOF

# ---- pin tier: functions / recursion / closures ----
pin recursion_fib "610" <<'EOF'
fn fib(n):
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)
say fib(15)
EOF

pin mutual_recursion "true" <<'EOF'
fn is_even(n):
    if n == 0:
        return true
    return is_odd(n - 1)
fn is_odd(n):
    if n == 0:
        return false
    return is_even(n - 1)
say is_even(10)
EOF

pin closure_counter_lifetime "1
2" <<'EOF'
fn make_counter():
    let count = 0
    fn inc():
        count = count + 1
        return count
    return inc
let counter = make_counter()
say counter()
say counter()
EOF

pin deep_recursion_moderate "5050" <<'EOF'
fn sum_to(n):
    if n == 0:
        return 0
    return n + sum_to(n - 1)
say sum_to(100)
EOF

# ---- pin tier: exceptions / option / result ----
pin exception_propagation "caught:boom" <<'EOF'
fn inner():
    raise "boom"
fn outer():
    return inner()
try:
    outer()
except e:
    say "caught:" + e
EOF

pin exception_in_loop "3" <<'EOF'
let caught = 0
for i in range(5):
    try:
        if i % 2 == 0:
            raise "even"
    except e:
        caught = caught + 1
say caught
EOF


# ---- pin tier: large input / determinism ----
pin large_range_sum "50005000" <<'EOF'
let total = 0
for i in range(10001):
    total = total + i
say total
EOF

pin large_list_build "1000" <<'EOF'
let xs = []
for i in range(1000):
    xs = append(xs, i)
say len(xs)
EOF

# ---- diff tier: surface deliberately unpinned, Rust vs seed ----
diff_only int_div_mod <<'EOF'
say 7 / 2
say 7 % 2
say -7 / 2
EOF

diff_only option_result_surface <<'EOF'
say option_is_some(some(1))
say option_is_none(option_none())
say is_error(err("failed"))
EOF

diff_only float_format <<'EOF'
say 0.1 + 0.2
EOF

diff_only division_by_zero <<'EOF'
say 1 / 0
EOF

diff_only big_integer_product <<'EOF'
say 123456789 * 987654321
EOF

diff_only unicode_len_substring <<'EOF'
let s = "မြန်မာ"
say len(s)
say substring(s, 0, 2)
EOF

diff_only list_alias_print <<'EOF'
let xs = [1, 2, 3]
let ys = xs
ys[0] = 9
say xs
say ys
EOF

diff_only map_print_form <<'EOF'
say {"b": 2, "a": 1}
EOF

diff_only option_print_form <<'EOF'
say some(42)
say option_none()
EOF

diff_only missing_map_key <<'EOF'
let m = {"a": 1}
say m["missing"]
EOF

diff_only negative_modulo <<'EOF'
say -7 % 3
say 7 % -3
EOF

diff_only text_number_mix <<'EOF'
say "n=" + str(42)
say type(42)
say type("zepa")
EOF

# ---- error tier ----
error_case index_out_of_range <<'EOF'
let xs = [1, 2, 3]
say xs[10]
EOF

error_case unknown_variable <<'EOF'
say no_such_variable_xyz
EOF

error_case unknown_function <<'EOF'
say no_such_function_xyz(1)
EOF

error_case uncaught_raise <<'EOF'
raise "uncaught"
EOF

echo "vm semantic differential: $pass passed, $fail failed, $skipped skipped"
[ "$fail" -eq 0 ]
