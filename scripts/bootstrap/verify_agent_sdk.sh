#!/usr/bin/env bash
# Agent SDK gate: starter runs, deny/schema/audit markers, deterministic replay.
set -euo pipefail
ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-}}"
if [ -z "$ZEPA_BIN" ] || [ ! -x "$ZEPA_BIN" ]; then
  echo "FAIL: ZEPA_BIN missing or not executable (never skip)" >&2
  exit 1
fi
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
MAIN="$ROOT/examples/agent-starter/main.zp"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
"$ZEPA_BIN" run "$MAIN" > "$WORK/run1.json"
"$ZEPA_BIN" run "$MAIN" > "$WORK/run2.json"
tr -d '\r' < "$WORK/run1.json" > "$WORK/run1.lf"
tr -d '\r' < "$WORK/run2.json" > "$WORK/run2.lf"
cmp "$WORK/run1.lf" "$WORK/run2.lf" || { echo "FAIL: replay not deterministic" >&2; exit 1; }
for marker in '"sample":"agent-starter"' '"permission":"allowed"' \
              '"permission":"denied"' '"status":"permission_denied"' \
              '"status":"schema_error"' '"seq":4'; do
  grep -qF "$marker" "$WORK/run1.lf" || { echo "FAIL: missing marker $marker" >&2; cat "$WORK/run1.lf" >&2; exit 1; }
done
echo "PASS: agent SDK starter (allowed/denied/schema_error/audit x4, deterministic)"
