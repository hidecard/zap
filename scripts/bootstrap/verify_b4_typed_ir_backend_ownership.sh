#!/usr/bin/env bash
# Verify the explicit Zepa-owned typed-IR -> lowering -> VM boundary.
# This is an ownership wiring gate, not full-language certification.
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
fail() { echo "typed-IR/backend ownership failed: $*" >&2; exit 1; }
DRIVER="bootstrap/b4/compiler_driver.zp"
[[ -f "$DRIVER" ]] || fail "missing $DRIVER"
for required in \
  'import "bootstrap/b2/typed_ir.zp"' \
  'import "bootstrap/b3/lower.zp"' \
  'import "bootstrap/b3/vm.zp"' \
  'export fn driver_typed_ir_backend_ownership(' \
  'export fn driver_typed_ir_ownership(' \
  'export fn driver_typed_ir_expression_coverage_valid(' \
  'export fn driver_typed_ir_expression_metadata_valid(' \
  'export fn driver_typed_ir_node_coverage_valid(' \
  'export fn driver_typed_ir_nodes_coverage_valid(' \
  'export fn driver_finalize_typed_ir(' \
  'export fn driver_promote_typed_ir(' \
  'export fn driver_compile_backend(' \
  '"ownership": "zepa_owned"' \
  '"reference_owner": "zepa"' \
  'typed_ir_promotion_error'; do
  grep -Fq "$required" "$DRIVER" || fail "missing ownership boundary: $required"
done
grep -Fq '"candidate_only": false' "$DRIVER" || fail "promoted typed-IR must clear candidate_only"
grep -Fq 'coverage_valid' "$DRIVER" || fail "typed-IR promotion must expose coverage_valid"
grep -Fq 'metadata_valid' "$DRIVER" || fail "typed-IR promotion must expose metadata_valid"
if grep -n -E '\b(cargo|rustc|rustup)\b|host/zepa-host|native/src' "$DRIVER"; then
  fail "driver contains a forbidden compiler-path fallback"
fi
if ! grep -Fq '"complete_language": false' "$DRIVER"; then
  fail "ownership contract must retain the incomplete-language boundary"
fi
SEED="${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-${ZEPA_BIN:-${ZAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
[[ -x "$SEED" ]] || fail "verified Zepa seed required; set ZEPA_BOOTSTRAP_BIN"
runner=$(mktemp "$ROOT_DIR/.zepa-typed-ir-ownership.XXXXXX.zp")
output=$(mktemp)
trap 'rm -f "$runner" "$output"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b4/compiler_driver.zp"
let promoted = driver_promote_typed_ir("let answer = 1\nsay answer\n", "ownership.zp")
let executed = driver_execute_owned_pipeline("let answer = 1\nsay answer\n", "ownership.zp")
let legacy = {"candidate_only": true, "diagnostics": [], "ir": {"nodes": []}, "kind": "zepa.typed_ir", "schema_version": 3}
let incomplete = {"candidate_only": true, "coverage": "owned_ast_with_checker_inferred_types", "diagnostics": [], "ir": {"nodes": []}, "kind": "zepa.typed_ir", "schema_version": 4, "typed_metadata": false}
let legacy_ownership = driver_typed_ir_ownership(legacy, legacy)
let incomplete_ownership = driver_typed_ir_ownership(incomplete, incomplete)
let unknown_statement = {"kind": "future_statement"}
let unknown_expression = {"kind": "future_expression"}
let list_backend = driver_compile_backend("let items = [1, 2]\nsay len(items)\nsay contains(items, 2)\nsay str(argc())\nsay len(argv())\nlet mapping = {\"a\": 1}\nmapping[\"a\"] = 2\nsay map_get(mapping, \"a\")\nsay has_key(mapping, \"a\")\nsay len(keys(mapping))\nsay values(mapping)[0]\nsay is_some(some(2))\nsay is_none(none())\n", "collections.zp")
say promoted["status"]
say promoted["typed_ir"]["candidate_only"]
say promoted["ownership"]["ownership"]
say promoted["ownership"]["reference_owner"]
say executed["ownership"]
say executed["reference_owner"]
say executed["stage_chain_valid"]
say legacy_ownership["ownership"]
say legacy_ownership["valid"]
say legacy_ownership["candidate_only"]
say incomplete_ownership["ownership"]
say incomplete_ownership["valid"]
say incomplete_ownership["candidate_only"]
say driver_typed_ir_node_coverage_valid(unknown_statement)
say driver_typed_ir_expression_coverage_valid(unknown_expression)
say list_backend["status"]
say list_backend["execution"]["error"]
say list_backend["execution"]["output"][0]
say list_backend["execution"]["output"][1]
say list_backend["execution"]["output"][2]
say list_backend["execution"]["output"][3]
say list_backend["execution"]["output"][4]
say list_backend["execution"]["output"][5]
say list_backend["execution"]["output"][6]
say list_backend["execution"]["output"][7]
say list_backend["execution"]["output"][8]
say list_backend["execution"]["output"][9]
EOF
"$SEED" "$(basename "$runner")" > "$output"
cat > "${output}.expected" <<'EOF'
typed_ir_promoted
false
zepa_owned
zepa
zepa_owned
zepa
true
candidate
false
true
candidate
false
true
false
false
ok
none
2
true
0
0
2
true
1
2
true
true
EOF
cmp "$output" "${output}.expected" || fail "finalized typed-IR/backend propagation changed"
rm -f "${output}.expected"
printf 'typed-IR/backend ownership wiring gate passed: Zepa promotion, lowering, VM propagation, and fail-closed boundary verified\n'
chmod +x "$ROOT_DIR/scripts/bootstrap/verify_b4_typed_ir_backend_ownership.sh"
