#!/usr/bin/env bash
set -euo pipefail
ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-}}"; [ -n "$ZEPA_BIN" ] && [ -x "$ZEPA_BIN" ] || { echo "FAIL: ZEPA_BIN required"; exit 1; }
command -v python3 >/dev/null || { echo "FAIL: python3 required"; exit 1; }
cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
d=$(mktemp -d); trap 'rm -rf "$d"' EXIT; mkdir -p "$d/tools"
cp examples/python-bridge/tools/analyze.py "$d/tools/"; cp examples/python-bridge/main.zp "$d/"
printf '{"items":[1,2,3]}' > "$d/input.json"
out=$(cd "$d" && "$ZEPA_BIN" run main.zp); echo "$out" | grep -q '"sum": 6\|"sum":6'
# negative: bad script path must fail via success=false handling in a variant
printf 'let r = process_run("python3", ["tools/missing.py"])\nassert(r["success"] == false, "missing must fail")\nsay "neg-ok"\n' > "$d/neg.zp"
(cd "$d" && "$ZEPA_BIN" run neg.zp) | grep -q neg-ok
echo "python bridge gate PASS (interim file-JSON; stdin/timeout/env = future python_run)"
