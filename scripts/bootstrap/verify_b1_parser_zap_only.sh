#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT_DIR"

RUNNER="scripts/bootstrap/_run_parser.py"

echo "=== B1 Zepa parser no-Rust proof ==="
echo "Python host: python3 $RUNNER"

pass=0
fail=0
skip=0

run_parser() {
  local mode=$1
  local fixture=$2
  local expected=$3

  if [[ ! -f "$fixture" ]]; then
    echo "SKIP $fixture (missing)"
    skip=$((skip + 1))
    return
  fi
  if [[ ! -f "$expected" ]]; then
    echo "SKIP $fixture (expected artifact missing: $expected)"
    skip=$((skip + 1))
    return
  fi

  # Remove any stale output first: if the runner fails without writing,
  # the previous fixture's actual must not be compared as this one's.
  rm -f "$ROOT_DIR/.zepa-parser-actual.txt"
  python3 "$RUNNER" "$mode" "$fixture" 2>/dev/null || true

  if [[ ! -f "$ROOT_DIR/.zepa-parser-actual.txt" ]]; then
    echo "FAIL $fixture (invalid JSON output)"
    fail=$((fail + 1))
    return
  fi

  if python3 -c "
import json
import sys

def normalize_source_name(source_name):
    if not isinstance(source_name, str):
        return source_name
    source_name = source_name.replace('\\\\', '/')
    if source_name.startswith('/'):
        parts = source_name.split('/')
        if 'bootstrap' in parts:
            idx = parts.index('bootstrap')
            source_name = '/'.join(parts[idx:])
    return source_name

def normalize_paths(obj):
    if isinstance(obj, dict):
        for key, value in obj.items():
            if key == 'source_name':
                obj[key] = normalize_source_name(value)
            else:
                normalize_paths(value)
    elif isinstance(obj, list):
        for item in obj:
            normalize_paths(item)

with open(sys.argv[1], encoding='utf-8') as f:
    expected = json.load(f)
with open(sys.argv[2], encoding='utf-8') as f:
    actual = json.load(f)
normalize_paths(expected)
normalize_paths(actual)
sys.exit(0 if expected == actual else 1)
" "$expected" "$ROOT_DIR/.zepa-parser-actual.txt" 2>/dev/null; then
    echo "PASS $fixture"
    pass=$((pass + 1))
  else
    echo "FAIL $fixture (output mismatch)"
    fail=$((fail + 1))
  fi
}

echo ""
echo "--- AST fixtures ---"
for fixture in bootstrap/fixtures/parser/*.zp; do
  [[ -f "$fixture" ]] || continue
  base=$(basename "$fixture" .zp)
  expected="bootstrap/fixtures/parser/${base}.python.ast.json"
  run_parser "ast" "$fixture" "$expected"
done

echo ""
echo "--- Diagnostic fixtures ---"
for fixture in bootstrap/fixtures/diagnostics/*.zp; do
  [[ -f "$fixture" ]] || continue
  base=$(basename "$fixture" .zp)
  expected="bootstrap/fixtures/diagnostics/${base}.python.json"
  run_parser "diagnostics" "$fixture" "$expected"
done

rm -f "$ROOT_DIR/.zepa-parser-actual.txt"

echo ""
echo "=== Summary ==="
echo "pass=$pass fail=$fail skip=$skip"

if [[ "$fail" -gt 0 ]]; then
  exit 1
fi

# A gate that compared nothing must never report success.
if [[ "$pass" -eq 0 ]]; then
  echo "FAIL no fixtures were compared (pass=0)"
  exit 1
fi
