#!/usr/bin/env bash
# AI-agent tooling gate: zap doctor / fmt --check / lint --json envelopes.
# Requires a real zap binary in ZAP_BIN; missing binary is a FAILURE,
# never a silent skip (false-green trap).
set -u
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
ZAP_BIN="${ZAP_BIN:-}"
if [[ -z "$ZAP_BIN" || ! -x "$ZAP_BIN" ]]; then
  echo "FAIL: ZAP_BIN must point to an executable zap binary (got '${ZAP_BIN:-unset}')" >&2
  exit 1
fi
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
fail=0
check() { # name expected_status actual_status
  if [[ "$2" != "$3" ]]; then echo "FAIL: $1 status $3 != $2" >&2; fail=1; fi
}
has() { # name haystack needle
  case "$2" in *"$3"*) ;; *) echo "FAIL: $1 missing: $3" >&2; fail=1;; esac
}

# Fixtures: clean, tab+trailing, project with/without manifest main.
printf 'say "hi"\n' > "$TMP/clean.zp"
printf 'say "hi"\t \n' > "$TMP/dirty.zp"
mkdir -p "$TMP/proj" "$TMP/empty"
printf '[package]\nname = "demo"\nversion = "0.1.0"\nmain = "main.zp"\n' > "$TMP/proj/zap.toml"
printf 'say "hi"\n' > "$TMP/proj/main.zp"

# doctor: project ok, empty explicit dir fails, usage exits 2.
out="$("$ZAP_BIN" doctor --json "$TMP/proj")"; check doctor-proj 0 $?
has doctor-schema "$out" '"schema":"zap.doctor","schema_version":1'
has doctor-ok "$out" '"ok":true'
has doctor-main "$out" '"name":"main","status":"ok"'
out="$("$ZAP_BIN" doctor --json "$TMP/empty")"; check doctor-empty 1 $?
has doctor-empty-ok "$out" '"ok":false'
has doctor-manifest-fail "$out" '"name":"manifest","status":"fail"'
out="$("$ZAP_BIN" doctor --json --bogus)"; check doctor-usage 2 $?
has doctor-usage-code "$out" '"code":"ZAP-USAGE-001"'
out="$("$ZAP_BIN" doctor "$TMP/proj")"; check doctor-human 0 $?
has doctor-human-ok "$out" 'doctor ok'

# fmt --check: clean ok, dirty exit 1 and file unchanged; write then ok.
out="$("$ZAP_BIN" fmt --check --json "$TMP/clean.zp")"; check fmt-clean 0 $?
has fmt-schema "$out" '"schema":"zap.fmt","schema_version":1'
has fmt-clean-changed "$out" '"changed":false'
before="$(cat "$TMP/dirty.zp")"
out="$("$ZAP_BIN" fmt "$TMP/dirty.zp" --check --json)"; check fmt-dirty 1 $?
has fmt-dirty-changed "$out" '"changed":true'
[[ "$(cat "$TMP/dirty.zp")" == "$before" ]] || { echo "FAIL: fmt --check wrote file" >&2; fail=1; }
"$ZAP_BIN" fmt --json "$TMP/dirty.zp" >/dev/null; check fmt-write 0 $?
out="$("$ZAP_BIN" fmt --check "$TMP/dirty.zp")"; check fmt-after 0 $?
has fmt-after-ok "$out" 'fmt ok:'
out="$("$ZAP_BIN" fmt --json)"; check fmt-usage 2 $?
has fmt-usage-code "$out" '"code":"ZAP-USAGE-001"'

# lint --json: clean ok, dirty codes mirror LSP STYLE-001/002, legacy text.
printf 'say "hi"\t \n' > "$TMP/dirty.zp"
out="$("$ZAP_BIN" lint --json "$TMP/clean.zp")"; check lint-clean 0 $?
has lint-schema "$out" '"schema":"zap.lint","schema_version":1'
has lint-clean-diag "$out" '"diagnostics":[]'
out="$("$ZAP_BIN" lint "$TMP/dirty.zp" --json)"; check lint-dirty 1 $?
has lint-style1 "$out" '"code":"ZAP-STYLE-001"'
has lint-style2 "$out" '"code":"ZAP-STYLE-002"'
has lint-line "$out" '"line":1'
out="$("$ZAP_BIN" lint "$TMP/clean.zp")"; check lint-human 0 $?
has lint-human-ok "$out" 'lint ok:'
out="$("$ZAP_BIN" lint --json "$TMP/missing.zp")"; check lint-missing 1 $?
has lint-io-code "$out" '"code":"ZAP-IO-001"'
out="$("$ZAP_BIN" lint --json --check "$TMP/clean.zp")"; check lint-usage 2 $?

if [[ "$fail" != 0 ]]; then echo "ai-tools gate FAILED" >&2; exit 1; fi
echo "ai-tools gate passed: doctor/fmt/lint envelopes"
