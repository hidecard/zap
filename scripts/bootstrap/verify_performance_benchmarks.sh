#!/usr/bin/env bash
# Performance benchmark suite (compiler maturity plan P1 runtime).
#
# 10 self-contained benches: startup, int loop, recursion, string,
# list append/sort, map, JSON, closure, nested loop. Every run must
# print the exact hand-derived checksum (CRLF-normalized) or FAIL --
# a faster-but-wrong change cannot pass. Timing is median wall-clock
# ms over ZEPA_BENCH_RUNS runs (default 3) after 1 warmup.
#
# Output: BENCH lines + one JSON summary line
#   {"schema":"zepa.bench","schema_version":1,"results":[...]}
# Optional regression gate: ZEPA_BENCH_BASELINE=<previous summary
# .json> fails any bench slower than baseline * ZEPA_BENCH_MAX_RATIO
# (default 2.0, loose for shared CI runners). No baseline = report
# only, never an invented threshold pass.
# Optional ZEPA_SEED_BIN: same benches on the Zepa-produced seed,
# checksum must match; timings reported as bench-seed (data, not a
# threshold). Requires ZEPA_BIN; SKIP-exits only when no binary
# exists -- CI wiring must guard test -x "$ZEPA_BIN" (false-green).
# This suite measures; it certifies nothing. self_hosted=false.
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
RUNS="${ZEPA_BENCH_RUNS:-${ZAP_BENCH_RUNS:-3}}"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
pass=0; fail=0
RESULTS="$TMP/results.tsv"; : > "$RESULTS"

now_ms() {
  if date +%s%N >/dev/null 2>&1 && [ "$(date +%N)" != "%N" ]; then
    echo $(( $(date +%s%N) / 1000000 ))
  else
    python3 -c 'import time; print(int(time.time()*1000))'
  fi
}
median() { sort -n | awk '{a[NR]=$1} END {print (NR%2)? a[(NR+1)/2] : int((a[NR/2]+a[NR/2+1])/2)}'; }

bench() { # name expected ; program on stdin
  local name="$1" expected="$2"
  cat > "$TMP/$name.zp"
  local label bin
  for label in ref seed; do
    bin="$ZEPA_BIN"; [ "$label" = seed ] && bin="$SEED_BIN"
    [ "$label" = seed ] && [ -z "$SEED_BIN" ] && continue
    local times="" ok=1 i start end out code
    for i in $(seq 0 "$RUNS"); do  # i=0 is warmup, untimed
      start=$(now_ms)
      out="$("$bin" run "$TMP/$name.zp" 2>"$TMP/err.txt" | tr -d '\r')"
      code="${PIPESTATUS[0]}"
      end=$(now_ms)
      if [ "$code" -ne 0 ] || [ "$out" != "$expected" ]; then
        ok=0; echo "FAIL bench-$label:$name expected=[$expected] got=[$out] code=$code err=[$(tr -d '\r' < "$TMP/err.txt")]"
        break
      fi
      [ "$i" -gt 0 ] && times="$times $((end-start))"
    done
    if [ "$ok" -eq 1 ]; then
      local med; med=$(echo $times | tr ' ' '\n' | median)
      pass=$((pass+1))
      echo "BENCH $label:$name median_ms=$med runs=$RUNS checksum=ok"
      [ "$label" = ref ] && printf '%s\t%s\n' "$name" "$med" >> "$RESULTS"
    else
      fail=$((fail+1))
    fi
  done
}

bench closure_counter "10000" <<'EOF'
fn make_counter():
    let count = 0
    fn inc():
        count = count + 1
        return count
    return inc
let counter = make_counter()
let last = 0
for i in range(10000):
    last = counter()
say last
EOF

bench fib_recursion "6765" <<'EOF'
fn fib(n):
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)
say fib(20)
EOF

bench int_loop_sum "935003" <<'EOF'
let total = 0
for i in range(100000):
    total = (total + i) % 1000003
say total
EOF

bench json_roundtrip "124750" <<'EOF'
let total = 0
for i in range(500):
    let restored = from_json(json({"name": "zepa", "n": i}))
    total = total + restored["n"]
say total
EOF

bench list_append "9999" <<'EOF'
let xs = []
for i in range(5000):
    xs = append(xs, i)
say len(xs) + xs[4999]
EOF

bench list_sort "1001" <<'EOF'
let xs = []
for i in range(1000):
    xs = append(xs, 1000 - i)
let sorted = sort(xs)
say sorted[0] + sorted[999]
EOF

bench map_insert_lookup "60001" <<'EOF'
let m = {"a": 1, "b": 2, "c": 3}
let total = 0
for i in range(10000):
    m["a"] = m["a"] + 1
    total = total + m["b"] + m["c"]
say m["a"] + total
EOF

bench nested_loop_matrix "8812" <<'EOF'
let total = 0
for i in range(200):
    for j in range(200):
        total = (total + i * j) % 1000003
say total
EOF

bench startup_hello "hello" <<'EOF'
say "hello"
EOF

bench string_concat "3000" <<'EOF'
let s = ""
for i in range(1000):
    s = s + "zepa"
say len(s)
EOF

# JSON summary (schema zepa.bench v1) for CI artifacts / agents.
SUMMARY=$(python3 - "$RESULTS" <<'PYEOF'
import json, sys
rows = []
for line in open(sys.argv[1]):
    name, ms = line.rstrip("\n").split("\t")
    rows.append({"name": name, "median_ms": int(ms)})
print(json.dumps({"schema": "zepa.bench", "schema_version": 1,
                  "results": rows}, separators=(",", ":")))
PYEOF
)
echo "$SUMMARY"
ZEPA_BENCH_OUT="${ZEPA_BENCH_OUT:-${ZAP_BENCH_OUT:-}}"
[ -n "$ZEPA_BENCH_OUT" ] && echo "$SUMMARY" > "$ZEPA_BENCH_OUT"

# Optional regression gate against a previous summary.
ZEPA_BENCH_BASELINE="${ZEPA_BENCH_BASELINE:-${ZAP_BENCH_BASELINE:-}}"
if [ -n "$ZEPA_BENCH_BASELINE" ]; then
  if python3 - "$ZEPA_BENCH_BASELINE" "$RESULTS" "${ZEPA_BENCH_MAX_RATIO:-${ZAP_BENCH_MAX_RATIO:-2.0}}" <<'PYEOF'
import json, sys
base = {r["name"]: r["median_ms"] for r in json.load(open(sys.argv[1]))["results"]}
ratio = float(sys.argv[3]); bad = 0
for line in open(sys.argv[2]):
    name, ms = line.rstrip("\n").split("\t"); ms = int(ms)
    if name in base and base[name] > 0 and ms > base[name] * ratio:
        print(f"FAIL regression:{name} {ms}ms > baseline {base[name]}ms x{ratio}")
        bad += 1
sys.exit(1 if bad else 0)
PYEOF
  then echo "PASS regression (ratio <= ${ZEPA_BENCH_MAX_RATIO:-${ZAP_BENCH_MAX_RATIO:-2.0}})"; pass=$((pass+1))
  else fail=$((fail+1)); fi
fi

echo "benchmarks: pass=$pass fail=$fail"
[ "$fail" -eq 0 ]
