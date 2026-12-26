#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT_DIR"

run_zepa() {
  if [[ -x "$ROOT_DIR/bin/zepa" ]]; then
    "$ROOT_DIR/bin/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa" ]]; then
    "$ROOT_DIR/native/target/release/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa" ]]; then
    "$ROOT_DIR/native/target/debug/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa.exe" ]]; then
    local args=()
    for arg in "$@"; do
      if [[ "$arg" == /* ]]; then
        args+=("$(windows_path "$arg")")
      else
        args+=("$arg")
      fi
    done
    "$ROOT_DIR/native/target/release/zepa.exe" "${args[@]}"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa.exe" ]]; then
    local args=()
    for arg in "$@"; do
      if [[ "$arg" == /* ]]; then
        args+=("$(windows_path "$arg")")
      else
        args+=("$arg")
      fi
    done
    "$ROOT_DIR/native/target/debug/zepa.exe" "${args[@]}"
  else
    cargo run --quiet --release --locked --manifest-path native/Cargo.toml -- "$@"
  fi
}

# Convert MSYS2/Git Bash paths to Windows paths for zepa.exe
windows_path() {
  if command -v cygpath >/dev/null 2>&1; then
    cygpath -w "$1"
  else
    echo "$1" | sed 's|^/mnt/\([a-z]\)/|\1:/|'
  fi
}

valid_ir_fixture="bootstrap/fixtures/typecheck/annotated.zp"
valid_ir_expected="bootstrap/fixtures/typecheck/annotated.typed-ir.json"
generic_ir_fixture="bootstrap/fixtures/typecheck/generic_identity.zp"
generic_ir_expected="bootstrap/fixtures/typecheck/generic_identity.typed-ir.json"
for path in "$valid_ir_fixture" "$valid_ir_expected" "$generic_ir_fixture" "$generic_ir_expected" bootstrap/fixtures/typecheck/incompatible.zp bootstrap/fixtures/typecheck/conditional.zp bootstrap/fixtures/typecheck/function.zp bootstrap/fixtures/typecheck/function_incompatible.zp bootstrap/fixtures/typecheck/collection_incompatible.zp bootstrap/fixtures/typecheck/nested_collection.zp bootstrap/fixtures/typecheck/nested_collection_incompatible.zp bootstrap/fixtures/typecheck/map_collection.zp bootstrap/fixtures/typecheck/map_collection_incompatible.zp bootstrap/fixtures/typecheck/branch_narrowing.zp bootstrap/fixtures/typecheck/branch_narrowing_incompatible.zp bootstrap/fixtures/typecheck/loop_narrowing.zp bootstrap/fixtures/typecheck/loop_narrowing_incompatible.zp bootstrap/fixtures/typecheck/else_narrowing.zp bootstrap/fixtures/typecheck/else_narrowing_incompatible.zp bootstrap/fixtures/typecheck/bool_annotation.zp bootstrap/fixtures/typecheck/bool_annotation_incompatible.zp bootstrap/fixtures/typecheck/none_annotation.zp bootstrap/fixtures/typecheck/none_annotation_incompatible.zp bootstrap/fixtures/typecheck/list_annotation.zp bootstrap/fixtures/typecheck/list_annotation_incompatible.zp bootstrap/fixtures/typecheck/map_annotation.zp bootstrap/fixtures/typecheck/map_annotation_incompatible.zp bootstrap/fixtures/typecheck/option_annotation.zp bootstrap/fixtures/typecheck/option_annotation_incompatible.zp bootstrap/fixtures/typecheck/expression_number_add.zp bootstrap/fixtures/typecheck/expression_number_add_incompatible.zp bootstrap/fixtures/typecheck/expression_text_add.zp bootstrap/fixtures/typecheck/expression_text_add_incompatible.zp bootstrap/fixtures/typecheck/expression_comparison_bool.zp bootstrap/fixtures/typecheck/expression_boolean_logic.zp bootstrap/fixtures/typecheck/expression_boolean_logic_incompatible.zp bootstrap/fixtures/typecheck/expression_result_constructor.zp bootstrap/fixtures/typecheck/expression_result_constructor_incompatible.zp bootstrap/fixtures/typecheck/collection_expression_list.zp bootstrap/fixtures/typecheck/collection_expression_list_incompatible.zp bootstrap/fixtures/typecheck/collection_expression_map.zp bootstrap/fixtures/typecheck/collection_expression_map_incompatible.zp bootstrap/fixtures/typecheck/generic_identity.zp bootstrap/fixtures/typecheck/generic_return_mismatch.zp bootstrap/fixtures/typecheck/generic_multiple_params.zp bootstrap/fixtures/typecheck/generic_option_wrapper.zp bootstrap/fixtures/typecheck/generic_result_wrapper.zp bootstrap/fixtures/typecheck/generic_arity_mismatch.zp bootstrap/fixtures/typecheck/generic_runtime_wrappers.zp bootstrap/fixtures/typecheck/generic_nested_option_list.zp bootstrap/fixtures/typecheck/generic_nested_option_list_incompatible.zp bootstrap/fixtures/typecheck/generic_scope_positive.zp bootstrap/fixtures/typecheck/generic_scope_external_incompatible.zp bootstrap/fixtures/typecheck/generic_scope_parameter_incompatible.zp bootstrap/fixtures/typecheck/generic_empty_params.zp bootstrap/fixtures/typecheck/generic_duplicate_params.zp bootstrap/fixtures/typecheck/generic_invalid_param.zp bootstrap/fixtures/typecheck/generic_list_wrapper.zp bootstrap/fixtures/typecheck/generic_list_wrapper_incompatible.zp bootstrap/fixtures/typecheck/generic_map_wrapper.zp bootstrap/fixtures/typecheck/generic_map_wrapper_incompatible.zp bootstrap/fixtures/typecheck/generic_cross_module_library.zp bootstrap/fixtures/typecheck/generic_cross_module.zp bootstrap/fixtures/typecheck/generic_cross_module_incompatible.zp bootstrap/fixtures/typecheck/generic_cross_module_body_library.zp bootstrap/fixtures/typecheck/generic_cross_module_body.zp bootstrap/fixtures/typecheck/generic_constraint_colon.zp bootstrap/fixtures/typecheck/generic_constraint_extends.zp bootstrap/fixtures/typecheck/generic_constraint_where.zp bootstrap/fixtures/typecheck/generic_explicit_call_deferred.zp bootstrap/fixtures/typecheck/generic_class_deferred.zp bootstrap/fixtures/typecheck/generic_alias_deferred.zp; do
  [[ -f "$path" ]] || { printf 'missing B2 fixture: %s\n' "$path" >&2; exit 2; }
done

mkdir -p "$ROOT_DIR/.tmp"
first=$(mktemp "$ROOT_DIR/.tmp/zepa-b2-typed-ir-first.XXXXXX")
second=$(mktemp "$ROOT_DIR/.tmp/zepa-b2-typed-ir-second.XXXXXX")
generic_first=$(mktemp "$ROOT_DIR/.tmp/zepa-b2-generic-typed-ir-first.XXXXXX")
generic_second=$(mktemp "$ROOT_DIR/.tmp/zepa-b2-generic-typed-ir-second.XXXXXX")
root=$(mktemp -d "$ROOT_DIR/.tmp/zepa-b2-typecheck-projects.XXXXXX")
trap 'rm -f "$first" "$second" "$generic_first" "$generic_second"; rm -rf "$root"' EXIT

run_zepa bootstrap typed-ir "$valid_ir_fixture" > "$first"
run_zepa bootstrap typed-ir "$valid_ir_fixture" > "$second"
cmp "$first" "$second"
python3 - "$first" "$valid_ir_expected" <<'PY'
import json
import pathlib
import sys

def normalize_source_name(source_name):
    if not isinstance(source_name, str):
        return source_name
    source_name = source_name.replace("\\", "/")
    return source_name

def normalize_paths(obj):
    if isinstance(obj, dict):
        for key, value in list(obj.items()):
            if key == "source_name":
                obj[key] = normalize_source_name(value)
            else:
                normalize_paths(value)
    elif isinstance(obj, list):
        for item in obj:
            normalize_paths(item)

actual_path = pathlib.Path(sys.argv[1])
expected_path = pathlib.Path(sys.argv[2])
actual_data = json.loads(actual_path.read_text(encoding="utf-8"))
normalize_paths(actual_data)
actual_path.write_text(json.dumps(actual_data, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
actual_path.write_text(actual_path.read_text(encoding="utf-8") + "\n", encoding="utf-8")

expected_data = json.loads(expected_path.read_text(encoding="utf-8"))
normalize_paths(expected_data)
expected_path.write_text(json.dumps(expected_data, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
expected_path.write_text(expected_path.read_text(encoding="utf-8") + "\n", encoding="utf-8")
PY
cmp "$first" "$valid_ir_expected"
python3 scripts/bootstrap/jq_check.py '.kind == "zepa.typed_ir" and .schema_version == 1 and .reference_only == true and .ir.nodes[0].annotation == "number" and .ir.nodes[0].inferred_type == "number"' "$first" >/dev/null
printf 'B2 typed-IR reference reproducibility passed: annotated declaration\n'
run_zepa bootstrap typed-ir "$generic_ir_fixture" > "$generic_first"
run_zepa bootstrap typed-ir "$generic_ir_fixture" > "$generic_second"
cmp "$generic_first" "$generic_second"
python3 - "$generic_first" "$generic_ir_expected" <<'PY'
import json
import pathlib
import sys

def normalize_source_name(source_name):
    if not isinstance(source_name, str):
        return source_name
    source_name = source_name.replace("\\", "/")
    return source_name

def normalize_paths(obj):
    if isinstance(obj, dict):
        for key, value in list(obj.items()):
            if key == "source_name":
                obj[key] = normalize_source_name(value)
            else:
                normalize_paths(value)
    elif isinstance(obj, list):
        for item in obj:
            normalize_paths(item)

actual_path = pathlib.Path(sys.argv[1])
expected_path = pathlib.Path(sys.argv[2])
actual_data = json.loads(actual_path.read_text(encoding="utf-8"))
normalize_paths(actual_data)
actual_path.write_text(json.dumps(actual_data, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
actual_path.write_text(actual_path.read_text(encoding="utf-8") + "\n", encoding="utf-8")

expected_data = json.loads(expected_path.read_text(encoding="utf-8"))
normalize_paths(expected_data)
expected_path.write_text(json.dumps(expected_data, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
expected_path.write_text(expected_path.read_text(encoding="utf-8") + "\n", encoding="utf-8")
PY
cmp "$generic_first" "$generic_ir_expected"
python3 scripts/bootstrap/jq_check.py '.kind == "zepa.typed_ir" and .schema_version == 1 and .reference_only == true and .ir.nodes[0].kind == "function" and .ir.nodes[0].name == "identity" and .ir.nodes[0].type_params == ["T"] and .ir.nodes[1].inferred_type == "number" and .ir.nodes[2].inferred_type == "text"' "$generic_first" >/dev/null
printf 'A3 typed-IR reference reproducibility passed: generic identity metadata and substituted calls\n'

run_check() {
  local name=$1
  mkdir -p "$root/$name"
  printf '[package]\nname = "%s"\nversion = "0.1.0"\nmain = "main.zp"\n' "$name" > "$root/$name/zepa.toml"
  cp "bootstrap/fixtures/typecheck/$name.zp" "$root/$name/main.zp"
  run_zepa check --json "$root/$name"
}

run_cross_module_check() {
  local name=$1
  mkdir -p "$root/$name"
  printf '[package]\nname = "%s"\nversion = "0.1.0"\nmain = "main.zp"\n' "$name" > "$root/$name/zepa.toml"
  cp "bootstrap/fixtures/typecheck/$name.zp" "$root/$name/main.zp"
  cp bootstrap/fixtures/typecheck/generic_cross_module_library.zp "$root/$name/generic_cross_module_library.zp"
  run_zepa check --json "$root/$name"
}

run_cross_module_body_check() {
  local name=$1
  mkdir -p "$root/$name"
  printf '[package]\nname = "%s"\nversion = "0.1.0"\nmain = "main.zp"\n' "$name" > "$root/$name/zepa.toml"
  cp "bootstrap/fixtures/typecheck/$name.zp" "$root/$name/main.zp"
  cp bootstrap/fixtures/typecheck/generic_cross_module_body_library.zp "$root/$name/generic_cross_module_body_library.zp"
  run_zepa check --json "$root/$name"
}

annotated=$(run_check annotated)
printf '%s\n' "$annotated" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: annotated\n'

conditional=$(run_check conditional)
printf '%s\n' "$conditional" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: conditional expression\n'

set +e
incompatible=$(run_check incompatible 2>/tmp/zepa-b2-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
printf '%s\n' "$incompatible" | python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("expects number, got text"))' >/dev/null
printf 'B2 type-check rejection passed: incompatible annotation\n'

function_check=$(run_check function)
printf '%s\n' "$function_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: annotated function and call\n'

set +e
function_incompatible=$(run_check function_incompatible 2>/tmp/zepa-b2-function-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'function_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
printf '%s\n' "$function_incompatible" | python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 3 and .column == 22 and (.message | test("argument .* for .* expects number, got text"))' >/dev/null
printf 'B2 type-check rejection passed: incompatible function call\n'

set +e
collection_incompatible=$(run_check collection_incompatible 2>/tmp/zepa-b2-collection-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'collection_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 2 and .column == 1 and (.message | contains("variable '\''first'\'' expects text, got number"))' <<<"$collection_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible collection element\n'

nested_collection_check=$(run_check nested_collection)
printf '%s\n' "$nested_collection_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: nested collection element\n'

set +e
nested_collection_incompatible=$(run_check nested_collection_incompatible 2>/tmp/zepa-b2-nested-collection-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'nested_collection_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 2 and .column == 1 and (.message | contains("variable '\''first'\'' expects text, got number"))' <<<"$nested_collection_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible nested collection element\n'

map_collection_check=$(run_check map_collection)
printf '%s\n' "$map_collection_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: bounded map element\n'

set +e
map_collection_incompatible=$(run_check map_collection_incompatible 2>/tmp/zepa-b2-map-collection-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'map_collection_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 2 and .column == 1 and (.message | contains("variable '\''result'\'' expects text, got number"))' <<<"$map_collection_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible bounded map element\n'

branch_narrowing_check=$(run_check branch_narrowing)
printf '%s\n' "$branch_narrowing_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: bounded branch-local option narrowing\n'

set +e
branch_narrowing_incompatible=$(run_check branch_narrowing_incompatible 2>/tmp/zepa-b2-branch-narrowing-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'branch_narrowing_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 5 and .column == 1 and (.message | contains("variable '\''inside'\'' expects text, got number"))' <<<"$branch_narrowing_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible bounded branch-local narrowing\n'

loop_narrowing_check=$(run_check loop_narrowing)
printf '%s\n' "$loop_narrowing_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: bounded loop-body narrowing\n'

set +e
loop_narrowing_incompatible=$(run_check loop_narrowing_incompatible 2>/tmp/zepa-b2-loop-narrowing-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'loop_narrowing_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 4 and .column == 1 and (.message | contains("variable '\''after_loop'\'' expects number, got option<number>"))' <<<"$loop_narrowing_incompatible" >/dev/null
printf 'B2 type-check rejection passed: loop-boundary wrapper restoration\n'

else_narrowing_check=$(run_check else_narrowing)
printf '%s\n' "$else_narrowing_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: bounded is_option_none else-branch narrowing\n'

set +e
else_narrowing_incompatible=$(run_check else_narrowing_incompatible 2>/tmp/zepa-b2-else-narrowing-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'else_narrowing_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 5 and .column == 1 and (.message | contains("variable '\''payload'\'' expects text, got number"))' <<<"$else_narrowing_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible bounded is_option_none else-branch narrowing\n'

bool_annotation_check=$(run_check bool_annotation)
printf '%s\n' "$bool_annotation_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: bool literal annotation\n'

set +e
bool_annotation_incompatible=$(run_check bool_annotation_incompatible 2>/tmp/zepa-b2-bool-annotation-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'bool_annotation_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("variable '\''enabled'\'' expects bool, got number"))' <<<"$bool_annotation_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible bool annotation\n'

none_annotation_check=$(run_check none_annotation)
printf '%s\n' "$none_annotation_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: none literal annotation\n'

set +e
none_annotation_incompatible=$(run_check none_annotation_incompatible 2>/tmp/zepa-b2-none-annotation-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'none_annotation_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("variable '\''missing'\'' expects none, got number"))' <<<"$none_annotation_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible none annotation\n'

list_annotation_check=$(run_check list_annotation)
printf '%s\n' "$list_annotation_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: direct list literal annotation\n'

set +e
list_annotation_incompatible=$(run_check list_annotation_incompatible 2>/tmp/zepa-b2-list-annotation-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'list_annotation_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects text, got list<number>"))' <<<"$list_annotation_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible direct list annotation\n'

map_annotation_check=$(run_check map_annotation)
printf '%s\n' "$map_annotation_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: direct map literal annotation\n'

set +e
map_annotation_incompatible=$(run_check map_annotation_incompatible 2>/tmp/zepa-b2-map-annotation-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'map_annotation_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects text, got map<text,number>"))' <<<"$map_annotation_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible direct map annotation\n'

option_annotation_check=$(run_check option_annotation)
printf '%s\n' "$option_annotation_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: direct option constructor annotation\n'

set +e
option_annotation_incompatible=$(run_check option_annotation_incompatible 2>/tmp/zepa-b2-option-annotation-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'option_annotation_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects text, got option<number>"))' <<<"$option_annotation_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible direct option annotation\n'

expression_number_add_check=$(run_check expression_number_add)
printf '%s\n' "$expression_number_add_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: exact numeric addition expression\n'

set +e
expression_number_add_incompatible=$(run_check expression_number_add_incompatible 2>/tmp/zepa-b2-expression-number-add-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'expression_number_add_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects text, got number"))' <<<"$expression_number_add_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible exact numeric addition expression\n'

expression_text_add_check=$(run_check expression_text_add)
printf '%s\n' "$expression_text_add_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: exact text addition expression\n'

set +e
expression_text_add_incompatible=$(run_check expression_text_add_incompatible 2>/tmp/zepa-b2-expression-text-add-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'expression_text_add_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects number, got text"))' <<<"$expression_text_add_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible exact text addition expression\n'

expression_comparison_bool_check=$(run_check expression_comparison_bool)
printf '%s\n' "$expression_comparison_bool_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: exact comparison bool expression\n'

expression_boolean_logic_check=$(run_check expression_boolean_logic)
printf '%s\n' "$expression_boolean_logic_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: exact boolean logic expression\n'

set +e
expression_boolean_logic_incompatible=$(run_check expression_boolean_logic_incompatible 2>/tmp/zepa-b2-expression-boolean-logic-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'expression_boolean_logic_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects text, got bool"))' <<<"$expression_boolean_logic_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible exact boolean logic expression\n'

expression_result_constructor_check=$(run_check expression_result_constructor)
printf '%s\n' "$expression_result_constructor_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: exact result constructor expression\n'

set +e
expression_result_constructor_incompatible=$(run_check expression_result_constructor_incompatible 2>/tmp/zepa-b2-expression-result-constructor-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'expression_result_constructor_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects text, got result<number>"))' <<<"$expression_result_constructor_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible exact result constructor expression\n'

collection_expression_list_check=$(run_check collection_expression_list)
printf '%s\n' "$collection_expression_list_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: exact list arithmetic expression\n'

set +e
collection_expression_list_incompatible=$(run_check collection_expression_list_incompatible 2>/tmp/zepa-b2-collection-expression-list-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'collection_expression_list_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects list<text>, got list<number>"))' <<<"$collection_expression_list_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible exact list arithmetic expression\n'

collection_expression_map_check=$(run_check collection_expression_map)
printf '%s\n' "$collection_expression_map_check" | python3 scripts/bootstrap/jq_check.py '.ok == true' >/dev/null
printf 'B2 type-check acceptance passed: exact map arithmetic expression\n'

set +e
collection_expression_map_incompatible=$(run_check collection_expression_map_incompatible 2>/tmp/zepa-b2-collection-expression-map-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'collection_expression_map_incompatible fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects map<text,text>, got map<text,number>"))' <<<"$collection_expression_map_incompatible" >/dev/null
printf 'B2 type-check rejection passed: incompatible exact map arithmetic expression\n'
generic_identity_check=$(run_check generic_identity)
printf '%s\n' "$generic_identity_check" | python3 scripts/bootstrap/jq_check.py '.ok == true and .code? == null' >/dev/null
printf 'A3 type-check acceptance passed: generic identity substitution\n'
set +e
generic_conflict=$(run_check generic_conflict 2>/tmp/zepa-a3-generic-conflict-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'generic_conflict fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 4 and .column == 19 and (.message | contains("generic argument substitution for '\''same'\'' is inconsistent"))' <<<"$generic_conflict" >/dev/null
printf 'A3 type-check rejection passed: conflicting generic substitution\n'
set +e
generic_return_mismatch=$(run_check generic_return_mismatch 2>/tmp/zepa-a3-generic-return-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'generic_return_mismatch fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 2 and .column == 1 and (.message | contains("return from '\''broken'\'' expects T, got text"))' <<<"$generic_return_mismatch" >/dev/null
printf 'A3 type-check rejection passed: generic return mismatch\n'
generic_multiple_params_check=$(run_check generic_multiple_params)
printf '%s\n' "$generic_multiple_params_check" | python3 scripts/bootstrap/jq_check.py '.ok == true and .code? == null' >/dev/null
printf 'A3 type-check acceptance passed: multiple generic substitutions\n'
set +e
generic_option_wrapper=$(run_check generic_option_wrapper 2>/tmp/zepa-a3-generic-option-typecheck-error)
status=$?
set -e
if [[ "$status" -eq 0 ]]; then
  printf 'generic_option_wrapper fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 5 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects text, got option<number>"))' <<<"$generic_option_wrapper" >/dev/null
printf 'A3 type-check rejection passed: generic option-wrapper substitution mismatch\n'
set +e
generic_result_wrapper=$(run_check generic_result_wrapper 2>/tmp/zepa-a3-generic-result-typecheck-error)
result_wrapper_status=$?
set -e
if [[ "$result_wrapper_status" -eq 0 ]]; then
  printf 'generic_result_wrapper fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 5 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects number, got result<text>"))' <<<"$generic_result_wrapper" >/dev/null
printf 'A3 type-check rejection passed: generic result-wrapper substitution mismatch\n'
set +e
generic_arity_mismatch=$(run_check generic_arity_mismatch 2>/tmp/zepa-a3-generic-arity-typecheck-error)
arity_status=$?
set -e
if [[ "$arity_status" -eq 0 ]]; then
  printf 'generic_arity_mismatch fixture unexpectedly passed\n' >&2
  exit 1
fi
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 4 and .column == 21 and (.message | contains("function '\''first'\'' expects 2 to 2 arguments, got 1"))' <<<"$generic_arity_mismatch" >/dev/null
printf 'A3 type-check rejection passed: generic function arity\n'
generic_runtime_wrappers=$(run_check generic_runtime_wrappers)
printf '%s\n' "$generic_runtime_wrappers" | python3 scripts/bootstrap/jq_check.py '.ok == true and .code? == null' >/dev/null
printf 'A3 type-check acceptance passed: generic runtime wrapper corpus\n'
runtime_output=$(run_zepa run "$root/generic_runtime_wrappers/main.zp" 2>/tmp/zepa-a3-generic-runtime-error)
[[ -z "$runtime_output" ]] || { printf 'generic runtime fixture unexpectedly emitted output: %s\n' "$runtime_output" >&2; exit 1; }
printf 'A3 runtime substitution passed: generic option/result wrapper corpus\n'
generic_nested_option_list=$(run_check generic_nested_option_list)
printf '%s\n' "$generic_nested_option_list" | python3 scripts/bootstrap/jq_check.py '.ok == true and .code? == null' >/dev/null
nested_option_list_runtime_output=$(run_zepa run "$root/generic_nested_option_list/main.zp" 2>/tmp/zepa-a3-generic-nested-option-list-runtime-error)
[[ -z "$nested_option_list_runtime_output" ]] || { printf 'generic nested option/list runtime fixture unexpectedly emitted output: %s\n' "$nested_option_list_runtime_output" >&2; exit 1; }
printf 'A3 reference-only acceptance passed: nested option/list generic substitution\n'
set +e
generic_nested_option_list_incompatible=$(run_check generic_nested_option_list_incompatible 2>/tmp/zepa-a3-generic-nested-option-list-incompatible-error)
nested_option_list_incompatible_status=$?
set -e
[[ "$nested_option_list_incompatible_status" -ne 0 ]] || { printf 'generic_nested_option_list_incompatible fixture unexpectedly passed\n' >&2; exit 1; }
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 4 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects text, got option<list<number>>"))' <<<"$generic_nested_option_list_incompatible" >/dev/null
printf 'A3 reference-only rejection passed: nested option/list generic substitution\n'
generic_scope_positive=$(run_check generic_scope_positive)
printf '%s\n' "$generic_scope_positive" | python3 scripts/bootstrap/jq_check.py '.ok == true and .code? == null' >/dev/null
printf 'A3 reference-only acceptance passed: generic declaration scope\n'
set +e
generic_scope_external_incompatible=$(run_check generic_scope_external_incompatible 2>/tmp/zepa-a3-generic-scope-external-error)
generic_scope_external_status=$?
set -e
[[ "$generic_scope_external_status" -ne 0 ]] || { printf 'generic_scope_external_incompatible fixture unexpectedly passed\n' >&2; exit 1; }
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 4 and .column == 1 and (.message | contains("unknown type annotation '\''T'\''"))' <<<"$generic_scope_external_incompatible" >/dev/null
printf 'A3 reference-only rejection passed: external generic parameter scope\n'
set +e
generic_scope_parameter_incompatible=$(run_check generic_scope_parameter_incompatible 2>/tmp/zepa-a3-generic-scope-parameter-error)
generic_scope_parameter_status=$?
set -e
[[ "$generic_scope_parameter_status" -ne 0 ]] || { printf 'generic_scope_parameter_incompatible fixture unexpectedly passed\n' >&2; exit 1; }
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 1 and .column == 1 and (.message | contains("unknown type annotation '\''T'\''"))' <<<"$generic_scope_parameter_incompatible" >/dev/null
printf 'A3 reference-only rejection passed: undeclared generic parameter scope\n'
generic_list_wrapper=$(run_check generic_list_wrapper)
printf '%s\n' "$generic_list_wrapper" | python3 scripts/bootstrap/jq_check.py '.ok == true and .code? == null' >/dev/null
printf 'A3 type-check acceptance passed: generic list wrapper\n'
list_runtime_output=$(run_zepa run "$root/generic_list_wrapper/main.zp" 2>/tmp/zepa-a3-generic-list-runtime-error)
[[ -z "$list_runtime_output" ]] || { printf 'generic list runtime fixture unexpectedly emitted output: %s\n' "$list_runtime_output" >&2; exit 1; }
printf 'A3 runtime substitution passed: generic list wrapper\n'
set +e
generic_list_wrapper_incompatible=$(run_check generic_list_wrapper_incompatible 2>/tmp/zepa-a3-generic-list-incompatible-error)
list_incompatible_status=$?
set -e
[[ "$list_incompatible_status" -ne 0 ]] || { printf 'generic_list_wrapper_incompatible fixture unexpectedly passed\n' >&2; exit 1; }
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 4 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects text, got list<number>"))' <<<"$generic_list_wrapper_incompatible" >/dev/null
printf 'A3 type-check rejection passed: generic list-wrapper substitution mismatch\n'
generic_map_wrapper=$(run_check generic_map_wrapper)
printf '%s\n' "$generic_map_wrapper" | python3 scripts/bootstrap/jq_check.py '.ok == true and .code? == null' >/dev/null
printf 'A3 type-check acceptance passed: generic map wrapper\n'
map_runtime_output=$(run_zepa run "$root/generic_map_wrapper/main.zp" 2>/tmp/zepa-a3-generic-map-runtime-error)
[[ -z "$map_runtime_output" ]] || { printf 'generic map runtime fixture unexpectedly emitted output: %s\n' "$map_runtime_output" >&2; exit 1; }
printf 'A3 runtime substitution passed: generic map wrapper\n'
set +e
generic_map_wrapper_incompatible=$(run_check generic_map_wrapper_incompatible 2>/tmp/zepa-a3-generic-map-incompatible-error)
map_incompatible_status=$?
set -e
[[ "$map_incompatible_status" -ne 0 ]] || { printf 'generic_map_wrapper_incompatible fixture unexpectedly passed\n' >&2; exit 1; }
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 4 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects text, got map<text,number>"))' <<<"$generic_map_wrapper_incompatible" >/dev/null
printf 'A3 type-check rejection passed: generic map-wrapper substitution mismatch\n'
generic_cross_module=$(run_cross_module_check generic_cross_module)
printf '%s\n' "$generic_cross_module" | python3 scripts/bootstrap/jq_check.py '.ok == true and .code? == null' >/dev/null
printf 'A3 type-check acceptance passed: imported generic identity substitution\n'
cross_module_runtime_output=$(run_zepa run "$root/generic_cross_module/main.zp" 2>/tmp/zepa-a3-cross-module-runtime-error)
[[ -z "$cross_module_runtime_output" ]] || { printf 'generic cross-module runtime fixture unexpectedly emitted output: %s\n' "$cross_module_runtime_output" >&2; exit 1; }
printf 'A3 runtime substitution passed: imported generic identity\n'
set +e
generic_cross_module_incompatible=$(run_cross_module_check generic_cross_module_incompatible 2>/tmp/zepa-a3-cross-module-incompatible-error)
cross_module_incompatible_status=$?
set -e
[[ "$cross_module_incompatible_status" -ne 0 ]] || { printf 'generic_cross_module_incompatible fixture unexpectedly passed\n' >&2; exit 1; }
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 3 and .column == 1 and (.message | contains("variable '\''wrong'\'' expects text, got number"))' <<<"$generic_cross_module_incompatible" >/dev/null
printf 'A3 type-check rejection passed: imported generic substitution mismatch\n'
generic_cross_module_body=$(run_cross_module_body_check generic_cross_module_body)
printf '%s\n' "$generic_cross_module_body" | python3 scripts/bootstrap/jq_check.py '.ok == true and .code? == null' >/dev/null
set +e
cross_module_body_runtime=$(run_zepa run "$root/generic_cross_module_body/main.zp" 2>/tmp/zepa-a3-cross-module-body-runtime-error)
cross_module_body_runtime_status=$?
set -e
[[ "$cross_module_body_runtime_status" -ne 0 ]] || { printf 'generic_cross_module_body runtime fixture unexpectedly passed\n' >&2; exit 1; }
grep -F "type mismatch for return: expected number, got text" /tmp/zepa-a3-cross-module-body-runtime-error >/dev/null || { printf 'imported generic body runtime diagnostic changed unexpectedly\n' >&2; cat /tmp/zepa-a3-cross-module-body-runtime-error >&2; exit 1; }
printf 'A3 reference-only imported-body boundary passed: static signature acceptance and runtime body mismatch\n'
generic_explicit_call_deferred=$(run_check generic_explicit_call_deferred)
printf '%s\n' "$generic_explicit_call_deferred" | python3 scripts/bootstrap/jq_check.py '.ok == true and .code? == null' >/dev/null
printf 'A3 deferred syntax probe passed: explicit generic call statically accepted by current reference path\n'
set +e
run_zepa run "$root/generic_explicit_call_deferred/main.zp" >/tmp/zepa-a3-explicit-call-runtime-output 2>/tmp/zepa-a3-explicit-call-runtime-error
explicit_call_runtime_status=$?
set -e
[[ "$explicit_call_runtime_status" -ne 0 ]] || { printf 'explicit generic call deferred fixture unexpectedly ran successfully\n' >&2; exit 1; }
grep -F "undefined variable: number" /tmp/zepa-a3-explicit-call-runtime-error >/dev/null || { printf 'explicit generic call runtime diagnostic changed unexpectedly\n' >&2; cat /tmp/zepa-a3-explicit-call-runtime-error >&2; exit 1; }
printf 'A3 deferred syntax probe passed: explicit generic call runtime rejection preserved\n'
set +e
generic_class_deferred=$(run_check generic_class_deferred 2>/tmp/zepa-a3-generic-class-error)
generic_class_status=$?
set -e
[[ "$generic_class_status" -ne 0 ]] || { printf 'generic class deferred fixture unexpectedly passed\n' >&2; exit 1; }
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-SYNTAX-001" and .kind == "SyntaxError" and .severity == "error" and .line == 1 and .column == 6 and (.message | contains("unexpected token after expression"))' <<<"$generic_class_deferred" >/dev/null
printf 'A3 deferred class probe passed: generic class header rejected by zepa check like the runtime\n'
set +e
run_zepa run "$root/generic_class_deferred/main.zp" >/tmp/zepa-a3-generic-class-runtime-output 2>/tmp/zepa-a3-generic-class-runtime-error
generic_class_runtime_status=$?
set -e
[[ "$generic_class_runtime_status" -ne 0 ]] || { printf 'generic class deferred fixture unexpectedly ran successfully\n' >&2; exit 1; }
grep -F "unexpected token after expression at 1:6" /tmp/zepa-a3-generic-class-runtime-error >/dev/null || { printf 'generic class runtime diagnostic changed unexpectedly\n' >&2; cat /tmp/zepa-a3-generic-class-runtime-error >&2; exit 1; }
printf 'A3 deferred class probe passed: generic class runtime rejection preserved\n'
set +e
generic_alias_deferred=$(run_check generic_alias_deferred 2>/tmp/zepa-a3-generic-alias-error)
generic_alias_status=$?
set -e
[[ "$generic_alias_status" -ne 0 ]] || { printf 'generic alias deferred fixture unexpectedly passed\n' >&2; exit 1; }
python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-TYPE-001" and .kind == "TypeError" and .severity == "error" and .line == 3 and .column == 1 and (.message | contains("unknown type annotation '\''NumberBox<number>'\''"))' <<<"$generic_alias_deferred" >/dev/null
printf 'A3 deferred alias probe passed: generic alias annotation rejection preserved\n'
for malformed in empty_params duplicate_params invalid_param; do
  set +e
  malformed_output=$(run_check "generic_${malformed}" 2>/tmp/zepa-a3-malformed-generic-error)
  malformed_status=$?
  set -e
  [[ "$malformed_status" -ne 0 ]] || { printf 'generic_%s fixture unexpectedly passed\n' "$malformed" >&2; exit 1; }
  printf '%s\n' "$malformed_output" | python3 scripts/bootstrap/jq_check.py '.ok == false and .code == "ZEPA-SYNTAX-001" and .kind == "SyntaxError" and .severity == "error" and .line == 1 and .column == 1' >/dev/null
  printf 'A3 parser rejection passed: generic_%s\n' "$malformed"
done
printf '%s\n' "$(run_check generic_empty_params 2>/dev/null || true)" | python3 scripts/bootstrap/jq_check.py '(.message == "generic type-parameter list cannot be empty")' >/dev/null
printf '%s\n' "$(run_check generic_duplicate_params 2>/dev/null || true)" | python3 scripts/bootstrap/jq_check.py '(.message == "duplicate generic type parameter: T")' >/dev/null
python3 scripts/bootstrap/jq_check.py '(.message == "invalid generic type parameter '\''t'\''")' <<<"$(run_check generic_invalid_param 2>/dev/null || true)" >/dev/null
