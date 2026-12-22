#!/usr/bin/env bash
# Sample projects gate: each sample runs, exits 0, prints its marker JSON,
# and is deterministic across two runs. Requires ZEPA_BIN (no false-green).
set -u
ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-}}"
if [ -z "$ZEPA_BIN" ] || [ ! -x "$ZEPA_BIN" ]; then
  echo "FAIL: ZEPA_BIN not set/executable" >&2; exit 1
fi
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
fail=0
check() {
  name="$1"; marker="$2"
  work="$(mktemp -d)"
  out1="$(cd "$work" && "$ZEPA_BIN" run "$ROOT/examples/$name/main.zp" 2>&1)"; s1=$?
  out2="$(cd "$work" && "$ZEPA_BIN" run "$ROOT/examples/$name/main.zp" 2>&1)"; s2=$?
  rm -rf "$work"
  if [ "$s1" -ne 0 ] || [ "$s2" -ne 0 ]; then echo "FAIL $name exit $s1/$s2: $out1"; fail=1; return; fi
  case "$out1" in *"$marker"*) ;; *) echo "FAIL $name marker $marker missing: $out1"; fail=1; return;; esac
  if [ "$out1" != "$out2" ]; then echo "FAIL $name nondeterministic"; fail=1; return; fi
  echo "PASS $name"
}
check todo-cli '"sample":"todo-cli"'
check json-api '"sample":"json-api"'
check sqlite-crud '"sample":"sqlite-crud"'
exit "$fail"
