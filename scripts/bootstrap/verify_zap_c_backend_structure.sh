#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

echo "Verifying Zap-owned C backend structure..."

# Check if the Zap C backend module exists
if [ ! -f "bootstrap/b4/c_backend.zp" ]; then
    echo "FAIL: Zap C backend module not found"
    exit 1
fi

echo "PASS: Zap C backend module exists"

for required in \
    'import "bootstrap/b4/backend/result.zp"' \
    'export fn c_backend_validate_bytecode(' \
    'export fn c_backend_emit(' \
    'export fn c_backend_ownership(' \
    'zap_owned_scalar_backend' \
    'result_contract'; do
    if ! grep -Fq "$required" bootstrap/b4/c_backend.zp; then
        echo "FAIL: Zap C backend missing required ownership slice: $required"
        exit 1
    fi
done

echo "PASS: Zap C backend validation and ownership slice present"

if ! grep -Fq 'export fn c_backend_result_contract(' bootstrap/b4/backend/result.zp; then
    echo "FAIL: Result contract module missing ownership export"
    exit 1
fi
if ! grep -Fq 'zap_owned_result_contract_slice' bootstrap/b4/backend/result.zp; then
    echo "FAIL: Result contract must retain its explicit bounded status"
    exit 1
fi
echo "PASS: Zap Result contract boundary present"

# Try to compile the Zap C backend module with the current Zap binary
ZAP_BIN="${ZAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zap}}"
if [ ! -x "$ZAP_BIN" ] && [ -x "$ZAP_BIN.exe" ]; then
    ZAP_BIN="$ZAP_BIN.exe"
fi
if [ ! -x "$ZAP_BIN" ]; then
    echo "SKIP: No Zap binary available for compilation test"
    exit 0
fi

# Create a simple test that imports the C backend module
TEST_FILE=$(mktemp ".zap-c-backend.XXXXXX.zp")
trap 'rm -f "$TEST_FILE"' EXIT

cat > "$TEST_FILE" <<'EOF'
import "bootstrap/b4/c_backend.zp"
let test_bytecode = [{"op": "const", "value": true}, {"op": "dup"}, {"op": "const", "value": false}, {"op": "and"}, {"op": "const", "value": false}, {"op": "not"}, {"op": "or"}, {"op": "halt"}]
let result = c_backend_generate(test_bytecode)
let unknown = c_backend_validate_bytecode([{"op": "future_opcode"}])
let malformed = c_backend_validate_bytecode([{"op": "const"}])
let string_validation = c_backend_validate_bytecode([{"op": "const", "value": "hello"}])
let string_runtime = c_backend_emit([{"op": "const", "value": "hello"}, {"op": "const", "value": " world"}, {"op": "str_concat"}, {"op": "print"}, {"op": "halt"}])
let mixed_runtime = c_backend_emit([{"op": "const", "value": "hello"}, {"op": "const", "value": " world"}, {"op": "add"}, {"op": "pop"}, {"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "make_list", "count": 2}, {"op": "dup"}, {"op": "const", "value": 2}, {"op": "list_contains"}, {"op": "pop"}, {"op": "list_reverse"}, {"op": "halt"}])
let generic_runtime = c_backend_emit([{"op": "const", "value": "a"}, {"op": "const", "value": "b"}, {"op": "less"}, {"op": "pop"}, {"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "make_list", "count": 2}, {"op": "dup"}, {"op": "const", "value": 1}, {"op": "in"}, {"op": "pop"}, {"op": "const", "value": 0}, {"op": "index"}, {"op": "halt"}])
let option_error_runtime = c_backend_emit([{"op": "option_none"}, {"op": "dup"}, {"op": "option_is_none"}, {"op": "pop"}, {"op": "const", "value": 7}, {"op": "option_some"}, {"op": "dup"}, {"op": "option_is_some"}, {"op": "pop"}, {"op": "dup"}, {"op": "option_unwrap"}, {"op": "pop"}, {"op": "const", "value": 0}, {"op": "option_unwrap_or"}, {"op": "pop"}, {"op": "const", "value": "bad"}, {"op": "error_new"}, {"op": "dup"}, {"op": "error_is_error"}, {"op": "pop"}, {"op": "error_message"}, {"op": "pop"}, {"op": "halt"}])
let locals_runtime = c_backend_emit([{"op": "const", "value": 7}, {"op": "store", "name": "x"}, {"op": "load", "name": "x"}, {"op": "print"}, {"op": "halt"}])
let function_runtime = c_backend_emit([{"op": "function_def", "name": "add", "params": ["a", "b"], "entry": 1, "end": 5}, {"op": "load", "name": "a"}, {"op": "load", "name": "b"}, {"op": "add"}, {"op": "return_value"}, {"op": "const", "value": 2}, {"op": "const", "value": 3}, {"op": "call", "name": "add", "argc": 2}, {"op": "print"}, {"op": "halt"}])
let closure_runtime = c_backend_emit([{"op": "const", "value": 10}, {"op": "store", "name": "n"}, {"op": "function_def", "name": "add", "binding": "f", "captures": ["n"], "params": ["x"], "entry": 4, "end": 8}, {"op": "load", "name": "f"}, {"op": "load", "name": "x"}, {"op": "load", "name": "n"}, {"op": "add"}, {"op": "return_value"}, {"op": "const", "value": 5}, {"op": "call", "name": "f", "argc": 1}, {"op": "print"}, {"op": "halt"}])
let control_flow = c_backend_emit([{"op": "const", "value": true}, {"op": "jump_if_false", "target": 4}, {"op": "jump", "target": 4}, {"op": "halt"}])
let list_runtime = c_backend_emit([{"op": "const", "value": 10}, {"op": "const", "value": 20}, {"op": "make_list", "count": 2}, {"op": "dup"}, {"op": "list_len"}, {"op": "pop"}, {"op": "const", "value": 0}, {"op": "list_get"}, {"op": "pop"}, {"op": "const", "value": 1}, {"op": "const", "value": 30}, {"op": "list_set"}, {"op": "const", "value": 40}, {"op": "list_append"}, {"op": "halt"}])
let map_runtime = c_backend_emit([{"op": "make_map"}, {"op": "const", "value": 1}, {"op": "const", "value": 10}, {"op": "map_set_pair"}, {"op": "dup"}, {"op": "const", "value": 1}, {"op": "map_get"}, {"op": "pop"}, {"op": "dup"}, {"op": "map_keys"}, {"op": "pop"}, {"op": "dup"}, {"op": "map_values"}, {"op": "pop"}, {"op": "const", "value": 2}, {"op": "const", "value": 20}, {"op": "map_set"}, {"op": "struct_new"}, {"op": "const", "value": 3}, {"op": "const", "value": 30}, {"op": "struct_set"}, {"op": "halt"}])
let builtin_runtime = c_backend_emit([{"op": "const", "value": 42}, {"op": "call", "name": "str", "argc": 1}, {"op": "print"}, {"op": "const", "value": "7"}, {"op": "call", "name": "int", "argc": 1}, {"op": "print"}, {"op": "const", "value": "zap"}, {"op": "call", "name": "len_str", "argc": 1}, {"op": "print"}, {"op": "const", "value": "a"}, {"op": "const", "value": "b"}, {"op": "make_list", "count": 2}, {"op": "const", "value": ","}, {"op": "call", "name": "join", "argc": 2}, {"op": "print"}, {"op": "const", "value": 5}, {"op": "call", "name": "some", "argc": 1}, {"op": "dup"}, {"op": "call", "name": "is_some", "argc": 1}, {"op": "print"}, {"op": "pop"}, {"op": "call", "name": "unwrap", "argc": 1}, {"op": "print"}, {"op": "call", "name": "none", "argc": 0}, {"op": "call", "name": "is_none", "argc": 1}, {"op": "print"}, {"op": "halt"}])
let list_concat_runtime = c_backend_emit([{"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "make_list", "count": 2}, {"op": "const", "value": 3}, {"op": "const", "value": 4}, {"op": "make_list", "count": 2}, {"op": "list_concat"}, {"op": "list_len"}, {"op": "print"}, {"op": "halt"}])
let file_json_runtime = c_backend_emit([{"op": "const", "value": 42}, {"op": "call", "name": "json", "argc": 1}, {"op": "print"}, {"op": "const", "value": "zap.txt"}, {"op": "const", "value": "hello"}, {"op": "call", "name": "write_file", "argc": 2}, {"op": "print"}, {"op": "const", "value": "zap.txt"}, {"op": "call", "name": "exists", "argc": 1}, {"op": "print"}, {"op": "const", "value": "zap.txt"}, {"op": "call", "name": "read_file", "argc": 1}, {"op": "print"}, {"op": "const", "value": "ZAP-DIAG-001"}, {"op": "const", "value": "bad input"}, {"op": "call", "name": "diagnostic", "argc": 2}, {"op": "print"}, {"op": "halt"}])
let file_arity_mismatch = c_backend_emit([{"op": "const", "value": "x"}, {"op": "call", "name": "write_file", "argc": 1}, {"op": "halt"}])
let unknown_builtin = c_backend_emit([{"op": "call", "name": "no_such_builtin", "argc": 0}, {"op": "halt"}])
let builtin_arity_mismatch = c_backend_emit([{"op": "const", "value": 1}, {"op": "call", "name": "str", "argc": 2}, {"op": "halt"}])
say "Generated C lines: " + str(len(result))
say "First line: " + result[0]
say "Has halt: " + str(contains(result, "  return 0;"))
say "Has dup: " + str(contains(result, "  { long value = zap_pop(); zap_push(value); zap_push(value); }"))
say "Has and: " + str(contains(result, "  { long rhs = zap_pop(); long lhs = zap_pop(); zap_push(lhs && rhs); }"))
say "Has not: " + str(contains(result, "  { long value = zap_pop(); zap_push(!value); }"))
say "Has or: " + str(contains(result, "  { long rhs = zap_pop(); long lhs = zap_pop(); zap_push(lhs || rhs); }"))
say "Rejects unknown: " + str(unknown["status"] == "rejected")
say "Rejects malformed const: " + str(malformed["status"] == "rejected")
say "Accepts string validation: " + str(string_validation["status"] == "validated")
say "Emits string runtime: " + str(string_runtime["status"] != "rejected" and contains(json(string_runtime["lines"]), "static long zap_string_new") and contains(json(string_runtime["lines"]), "zap_string_concat(lhs, rhs)") and contains(json(string_runtime["lines"]), "zap_is_string(value)"))
say "Emits mixed runtime: " + str(mixed_runtime["status"] != "rejected" and contains(json(mixed_runtime["lines"]), "zap_add(lhs, rhs)") and contains(json(mixed_runtime["lines"]), "zap_value_equal(zap_lists[list][index], needle)") and contains(json(mixed_runtime["lines"]), "zap_list_append(reversed"))
say "Emits generic runtime: " + str(generic_runtime["status"] != "rejected" and contains(json(generic_runtime["lines"]), "zap_less(lhs, rhs)") and contains(json(generic_runtime["lines"]), "zap_index(handle, index)") and contains(json(generic_runtime["lines"]), "zap_contains(handle, needle)") and contains(json(generic_runtime["lines"]), "zap_is_map(handle)"))
say "Emits option/error runtime: " + str(option_error_runtime["status"] != "rejected" and contains(json(option_error_runtime["lines"]), "zap_option_new(0, 0)") and contains(json(option_error_runtime["lines"]), "zap_option_some") and contains(json(option_error_runtime["lines"]), "zap_error_new(zap_pop())") and contains(json(option_error_runtime["lines"]), "zap_is_error(zap_pop())"))
say "Emits locals runtime: " + str(locals_runtime["status"] != "rejected" and contains(json(locals_runtime["lines"]), "zap_store(") and contains(json(locals_runtime["lines"]), "zap_load("))
say "Emits function runtime: " + str(function_runtime["status"] != "rejected" and contains(json(function_runtime["lines"]), "zap_frame_depth += 1") and contains(json(function_runtime["lines"]), "zap_return_labels") and contains(json(function_runtime["lines"]), "switch (zap_return)") and contains(json(function_runtime["lines"]), "goto zap_label_1;"))
say "Emits closure runtime: " + str(closure_runtime["status"] != "rejected" and contains(json(closure_runtime["lines"]), "zap_closure_new(1") and contains(json(closure_runtime["lines"]), "zap_closure_get(zap_closure, 0)") and contains(json(closure_runtime["lines"]), "zap_store("))
say "Emits jump_if_false: " + str(contains(control_flow["lines"], "  if (!zap_pop()) goto zap_label_4;"))
say "Emits jump: " + str(contains(control_flow["lines"], "  goto zap_label_4;"))
say "Emits list runtime: " + str(contains(json(list_runtime["lines"]), "static long zap_list_get(long handle, long index)") and contains(json(list_runtime["lines"]), "static long zap_value_len(long handle)") and contains(json(list_runtime["lines"]), "zap_value_len(zap_pop())") and contains(json(list_runtime["lines"]), "zap_list_append(handle, value)"))
say "Emits map/object runtime: " + str(contains(json(map_runtime["lines"]), "static void zap_map_set(long handle, long key, long value)") and contains(json(map_runtime["lines"]), "zap_map_keys_list(zap_pop())") and contains(json(map_runtime["lines"]), "zap_map_values_list(zap_pop())"))
say "Emits builtin runtime: " + str(builtin_runtime["status"] != "rejected" and contains(json(builtin_runtime["lines"]), "zap_str_value(value)") and contains(json(builtin_runtime["lines"]), "zap_int_value(value)") and contains(json(builtin_runtime["lines"]), "static long zap_value_len(long handle)") and contains(json(builtin_runtime["lines"]), "zap_value_len(value)") and contains(json(builtin_runtime["lines"]), "zap_list_join(handle, sep)") and contains(json(builtin_runtime["lines"]), "zap_option_new(zap_pop(), 1)") and contains(json(builtin_runtime["lines"]), "zap_option_new(0, 0)"))
say "Emits list_concat runtime: " + str(list_concat_runtime["status"] != "rejected" and contains(json(list_concat_runtime["lines"]), "zap_lists[left][index]") and contains(json(list_concat_runtime["lines"]), "zap_lists[right][index]") and contains(json(list_concat_runtime["lines"]), "list_concat requires lists or strings"))
say "Emits file/json runtime: " + str(file_json_runtime["status"] != "rejected" and contains(json(file_json_runtime["lines"]), "zap_json_value(zap_pop())") and contains(json(file_json_runtime["lines"]), "zap_read_file(zap_pop())") and contains(json(file_json_runtime["lines"]), "zap_write_file(path, content)") and contains(json(file_json_runtime["lines"]), "zap_file_exists(zap_pop())") and contains(json(file_json_runtime["lines"]), "zap_diagnostic(code, message)") and contains(json(file_json_runtime["lines"]), "static void zap_json_scalar") and contains(json(file_json_runtime["lines"]), "static long zap_read_file"))
say "Rejects write_file arity mismatch: " + str(file_arity_mismatch["status"] == "rejected")
say "Rejects unknown builtin: " + str(unknown_builtin["status"] == "rejected")
say "Rejects builtin arity mismatch: " + str(builtin_arity_mismatch["status"] == "rejected")
EOF

ZAP_TEST_FILE="$TEST_FILE"

if output=$("$ZAP_BIN" "$TEST_FILE" 2>&1); then
    printf '%s\n' "$output"
    for expected in 'Has halt: true' 'Has dup: true' 'Has and: true' 'Has not: true' 'Has or: true' 'Rejects unknown: true' 'Rejects malformed const: true' 'Accepts string validation: true' 'Emits string runtime: true' 'Emits mixed runtime: true' 'Emits generic runtime: true' 'Emits option/error runtime: true' 'Emits locals runtime: true' 'Emits function runtime: true' 'Emits closure runtime: true' 'Emits jump_if_false: true' 'Emits jump: true' 'Emits list runtime: true' 'Emits map/object runtime: true' 'Emits builtin runtime: true' 'Emits list_concat runtime: true' 'Emits file/json runtime: true' 'Rejects write_file arity mismatch: true' 'Rejects unknown builtin: true' 'Rejects builtin arity mismatch: true'; do
        if ! grep -Fq "$expected" <<<"$output"; then
            echo "FAIL: C backend boolean emission check missing: $expected"
            exit 1
        fi
    done
    echo "PASS: Zap C backend module compiles successfully"
else
    printf '%s\n' "$output" >&2
    echo "FAIL: Zap C backend module compilation failed"
    exit 1
fi

echo "Zap-owned C backend structure verification passed"
