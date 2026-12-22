#!/usr/bin/env bash
# zepa check --json schema v1 gate. Requires ZEPA_BIN.
set -euo pipefail
: "${ZEPA_BIN:=${ZAP_BIN:-}}"
: "${ZEPA_BIN:?ZEPA_BIN required}"
root=$(mktemp -d); trap 'rm -rf "$root"' EXIT
mkdir -p "$root/ok" "$root/bad"
printf '[package]\nname = "ok"\nversion = "0.1.0"\nmain = "main.zp"\n' > "$root/ok/zepa.toml"
printf 'fn main() -> number:\n    return 1\n' > "$root/ok/main.zp"
printf '[package]\nname = "bad"\nversion = "0.1.0"\nmain = "main.zp"\n' > "$root/bad/zepa.toml"
printf 'fn bad(value: unknown_type) -> number:\n    return 1\n' > "$root/bad/main.zp"
check() { python3 -c 'import json,sys; d=json.load(sys.stdin); assert eval(sys.argv[1]), d' "$1"; }
"$ZEPA_BIN" check --json "$root/ok" | check 'd["ok"] and d["schema"]=="zepa.check" and d["schema_version"]==1 and d["diagnostics"]==[]'
"$ZEPA_BIN" check "$root/ok" --json | check 'd["ok"]'
"$ZEPA_BIN" check --json "$root/ok/main.zp" | check 'd["ok"] and d["diagnostics"]==[]'
set +e; out=$("$ZEPA_BIN" check --json "$root/bad"); st=$?; set -e
[ "$st" -eq 1 ]; printf '%s' "$out" | check 'not d["ok"] and d["schema_version"]==1 and d["code"]=="ZEPA-TYPE-001" and d["diagnostics"][0]["code"]==d["code"] and d["diagnostics"][0]["line"]==d["line"]'
set +e; out=$("$ZEPA_BIN" check --json --bogus); st=$?; set -e
[ "$st" -eq 2 ]; printf '%s' "$out" | check 'd["code"]=="ZEPA-USAGE-001" and d["diagnostics"][0]["kind"]=="UsageError"'

# Single-file error paths must match project-check diagnostics parity.
printf 'fn bad(value: unknown_type) -> number:\n    return 1\n' > "$root/single_type.zp"
set +e; out=$("$ZEPA_BIN" check --json "$root/single_type.zp"); st=$?; set -e
[ "$st" -eq 1 ]; printf '%s' "$out" | check 'd["code"]=="ZEPA-TYPE-001" and d["diagnostics"][0]["line"]==1 and d["kind"] and d["severity"] and "notes" in d and "help" in d and "error" in d'
printf 'if true\n    say "x"\n' > "$root/single_syntax.zp"
set +e; out=$("$ZEPA_BIN" check --json "$root/single_syntax.zp"); st=$?; set -e
[ "$st" -eq 1 ]; printf '%s' "$out" | check 'd["code"]=="ZEPA-SYNTAX-001" and d["diagnostics"][0]["line"]>=1'
printf 'fn load() -> number:\n    return "x"\n' > "$root/single_return.zp"
set +e; out=$("$ZEPA_BIN" check --json "$root/single_return.zp"); st=$?; set -e
[ "$st" -eq 1 ]; printf '%s' "$out" | check 'd["code"]=="ZEPA-TYPE-001"'
"$ZEPA_BIN" check --json "$root/ok" | check '"project" in d'
set +e; "$ZEPA_BIN" check --bogus >/dev/null 2>&1; st=$?; set -e
[ "$st" -eq 2 ]
set +e; out=$("$ZEPA_BIN" check --json a b); st=$?; set -e
[ "$st" -eq 2 ]; printf '%s' "$out" | check 'd["code"]=="ZEPA-USAGE-001"'
set +e; out=$("$ZEPA_BIN" check --json '--x"'); st=$?; set -e
[ "$st" -eq 2 ]; printf '%s' "$out" | check 'd["code"]=="ZEPA-USAGE-001"'
echo "cli check --json schema v1 passed"
