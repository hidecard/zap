#!/usr/bin/env bash
# Verify the explicit Result migration boundary without overclaiming full
# Result propagation or unified pointer/tagged-value ownership.
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
fail() { echo "B4 Result contract failed: $*" >&2; exit 1; }
MODULE="bootstrap/b4/backend/result.zp"
BACKEND="bootstrap/b4/c_backend.zp"
[[ -f "$MODULE" ]] || fail "missing $MODULE"
[[ -f "$BACKEND" ]] || fail "missing $BACKEND"
grep -Fq 'export fn c_backend_result_contract(' "$MODULE" || fail "missing contract export"
grep -Fq 'export fn c_backend_result_opcode_supported(' "$MODULE" || fail "missing opcode boundary export"
grep -Fq 'export fn c_backend_result_requires_propagation_migration(' "$MODULE" || fail "missing migration marker export"
grep -Fq '"status": "zepa_owned_result_contract_slice"' "$MODULE" || fail "contract status must remain explicit"
grep -Fq '"propagation": "fail_closed_unwrap"' "$MODULE" || fail "propagation must remain fail-closed"
grep -Fq '"value_representation": "separate_bounded_handle_ranges"' "$MODULE" || fail "bounded representation must remain explicit"
grep -Fq 'import "bootstrap/b4/backend/result.zp"' "$BACKEND" || fail "C backend does not import Result contract"
grep -Fq '"result_contract": c_backend_result_contract()' "$BACKEND" || fail "C backend ownership omits Result contract"
SEED="${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-${ZEPA_BIN:-${ZAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
if [[ ! -x "$SEED" && -x "$SEED.exe" ]]; then SEED="$SEED.exe"; fi
if [[ ! -x "$SEED" ]]; then
  echo "SKIP: no verified Zepa seed available for dynamic Result contract replay"
  echo "PASS: static Result contract boundary verified"
  exit 0
fi
RUNNER=$(mktemp "$ROOT_DIR/.zepa-result-contract.XXXXXX.zp")
OUTPUT=$(mktemp)
trap 'rm -f "$RUNNER" "$OUTPUT"' EXIT
cat > "$RUNNER" <<'EOF'
import "bootstrap/b4/backend/result.zp"
let contract = c_backend_result_contract()
say contract["status"]
say contract["complete_language"]
say contract["propagation"]
say contract["value_representation"]
say c_backend_result_opcode_supported("error_new")
say c_backend_result_opcode_supported("result_propagate")
say c_backend_result_requires_propagation_migration()
EOF
"$SEED" "$(basename "$RUNNER")" > "$OUTPUT"
expected=$(cat <<'EOF'
zepa_owned_result_contract_slice
false
fail_closed_unwrap
separate_bounded_handle_ranges
true
false
true
EOF
)
actual=$(cat "$OUTPUT")
[[ "$actual" == "$expected" ]] || { echo "$actual" >&2; fail "dynamic Result contract replay mismatch"; }
echo "PASS: dynamic Result contract boundary verified"
