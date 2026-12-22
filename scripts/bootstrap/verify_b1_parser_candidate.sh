#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT_DIR"
run_zepa() {
  if [[ -x "$ROOT_DIR/bin/zepa" ]]; then
    "$ROOT_DIR/bin/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa" ]]; then
    "$ROOT_DIR/native/target/release/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa.exe" ]]; then
    "$ROOT_DIR/native/target/release/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa" ]]; then
    "$ROOT_DIR/native/target/debug/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa.exe" ]]; then
    "$ROOT_DIR/native/target/debug/zepa.exe" "$@"
  else
    cargo run --quiet --release --locked --manifest-path native/Cargo.toml -- "$@"
  fi
}

# Optional: regenerate missing parser-corpus golden fixtures before the
# existence-check. Disabled by default; enable with
#   ZEPA_REGENERATE_PARSER_FIXTURES=1 bash scripts/bootstrap/verify_b1_parser_candidate.sh
# The capture script requires a working Rust toolchain or a prebuilt binary;
# see bootstrap/fixtures/parser/README.md.
if [[ "${ZEPA_REGENERATE_PARSER_FIXTURES:-${ZAP_REGENERATE_PARSER_FIXTURES:-0}}" == "1" ]]; then
    bash "$ROOT_DIR/scripts/bootstrap/capture_parser_fixtures.sh" --check
fi

valid_fixture="bootstrap/fixtures/parser/arithmetic.zp"
valid_expected="bootstrap/fixtures/parser/arithmetic.ast.json"
compound_fixture="bootstrap/fixtures/parser/compound.zp"
compound_expected="bootstrap/fixtures/parser/compound.ast.json"
two_fixture="bootstrap/fixtures/parser/two_declarations.zp"
two_expected="bootstrap/fixtures/parser/two_declarations.ast.json"
unicode_fixture="bootstrap/fixtures/parser/unicode_identifier.zp"
unicode_expected="bootstrap/fixtures/parser/unicode_identifier.ast.json"
number_fixture="bootstrap/fixtures/parser/multi_digit_number.zp"
number_expected="bootstrap/fixtures/parser/multi_digit_number.ast.json"
negative_fixture="bootstrap/fixtures/parser/negative_number.zp"
negative_expected="bootstrap/fixtures/parser/negative_number.ast.json"
decimal_fixture="bootstrap/fixtures/parser/numeric_literals.zp"
decimal_expected="bootstrap/fixtures/parser/numeric_literals.diagnostics.json"
multiplicative_fixture="bootstrap/fixtures/parser/multiplicative_additive.zp"
multiplicative_expected="bootstrap/fixtures/parser/multiplicative_additive.ast.json"
grouped_fixture="bootstrap/fixtures/parser/grouped_expression.zp"
grouped_expected="bootstrap/fixtures/parser/grouped_expression.ast.json"
assignment_fixture="bootstrap/fixtures/parser/assignment_statement.zp"
assignment_expected="bootstrap/fixtures/parser/assignment_statement.ast.json"
logic_fixture="bootstrap/fixtures/parser/logical_comparison_matrix.zp"
logic_expected="bootstrap/fixtures/parser/logical_comparison_matrix.ast.json"
function_fixture="bootstrap/fixtures/parser/simple_function.zp"
function_expected="bootstrap/fixtures/parser/simple_function.ast.json"
loop_fixture="bootstrap/fixtures/parser/simple_loop.zp"
loop_expected="bootstrap/fixtures/parser/simple_loop.ast.json"
class_fixture="bootstrap/fixtures/parser/simple_class.zp"
class_expected="bootstrap/fixtures/parser/simple_class.ast.json"
full_expression_fixture="bootstrap/fixtures/parser/full_expression.zp"
full_expression_expected="bootstrap/fixtures/parser/full_expression.ast.json"
three_declarations_fixture="bootstrap/fixtures/parser/three_declarations.zp"
three_declarations_expected="bootstrap/fixtures/parser/three_declarations.ast.json"
nested_calls_fixture="bootstrap/fixtures/parser/nested_calls.zp"
nested_calls_expected="bootstrap/fixtures/parser/nested_calls.ast.json"
parenthesized_nested_fixture="bootstrap/fixtures/parser/parenthesized_nested.zp"
parenthesized_nested_expected="bootstrap/fixtures/parser/parenthesized_nested.ast.json"
nested_blocks_fixture="bootstrap/fixtures/parser/nested_blocks.zp"
nested_blocks_expected="bootstrap/fixtures/parser/nested_blocks.ast.json"
three_argument_call_fixture="bootstrap/fixtures/parser/three_argument_call.zp"
three_argument_call_expected="bootstrap/fixtures/parser/three_argument_call.ast.json"
control_flow_fixture="bootstrap/fixtures/parser/control_flow.zp"
control_flow_expected="bootstrap/fixtures/parser/control_flow.ast.json"
invalid_indentation_fixture="bootstrap/fixtures/parser/invalid_indentation.zp"
invalid_indentation_expected="bootstrap/fixtures/parser/invalid_indentation.json"
mixed_top_level_fixture="bootstrap/fixtures/parser/mixed_top_level.zp"
mixed_top_level_expected="bootstrap/fixtures/parser/mixed_top_level.ast.json"
nested_function_fixture="bootstrap/fixtures/parser/nested_function_blocks.zp"
nested_function_expected="bootstrap/fixtures/parser/nested_function_blocks.ast.json"
nested_class_method_fixture="bootstrap/fixtures/parser/nested_class_method.zp"
nested_class_method_expected="bootstrap/fixtures/parser/nested_class_method.ast.json"
mixed_recursive_fixture="bootstrap/fixtures/parser/mixed_recursive_sequence.zp"
mixed_recursive_expected="bootstrap/fixtures/parser/mixed_recursive_sequence.ast.json"
while_simple_fixture="bootstrap/fixtures/parser/while_simple.zp"
while_simple_expected="bootstrap/fixtures/parser/while_simple.ast.json"
deep_mixed_fixture="bootstrap/fixtures/parser/deep_mixed_blocks.zp"
deep_mixed_expected="bootstrap/fixtures/parser/deep_mixed_blocks.ast.json"
four_argument_fixture="bootstrap/fixtures/parser/four_argument_call.zp"
four_argument_expected="bootstrap/fixtures/parser/four_argument_call.ast.json"
parenthesized_not_fixture="bootstrap/fixtures/parser/parenthesized_not.zp"
parenthesized_not_expected="bootstrap/fixtures/parser/parenthesized_not.ast.json"
nested_assignment_fixture="bootstrap/fixtures/parser/nested_assignment_block.zp"
nested_assignment_expected="bootstrap/fixtures/parser/nested_assignment_block.ast.json"
invalid_fixture="bootstrap/fixtures/diagnostics/missing_closing_bracket.zp"
invalid_expected="bootstrap/fixtures/diagnostics/missing_closing_bracket.json"
unexpected_fixture="bootstrap/fixtures/diagnostics/unexpected_closing_bracket.zp"
unexpected_expected="bootstrap/fixtures/diagnostics/unexpected_closing_bracket.json"
missing_assignment_fixture="bootstrap/fixtures/diagnostics/missing_assignment.zp"
missing_assignment_expected="bootstrap/fixtures/diagnostics/missing_assignment.json"
missing_function_paren_fixture="bootstrap/fixtures/diagnostics/missing_function_paren.zp"
missing_function_paren_expected="bootstrap/fixtures/diagnostics/missing_function_paren.json"
missing_function_name_fixture="bootstrap/fixtures/diagnostics/missing_function_name.zp"
missing_function_name_expected="bootstrap/fixtures/diagnostics/missing_function_name.json"
missing_if_condition_fixture="bootstrap/fixtures/diagnostics/missing_if_condition.zp"
missing_if_condition_expected="bootstrap/fixtures/diagnostics/missing_if_condition.json"
missing_while_condition_fixture="bootstrap/fixtures/diagnostics/missing_while_condition.zp"
missing_while_condition_expected="bootstrap/fixtures/diagnostics/missing_while_condition.json"
incomplete_assignment_fixture="bootstrap/fixtures/diagnostics/incomplete_assignment.zp"
incomplete_assignment_expected="bootstrap/fixtures/diagnostics/incomplete_assignment.json"
unterminated_expression_fixture="bootstrap/fixtures/diagnostics/unterminated_expression.zp"
unterminated_expression_expected="bootstrap/fixtures/diagnostics/unterminated_expression.json"
unterminated_parameter_list_fixture="bootstrap/fixtures/diagnostics/unterminated_parameter_list.zp"
unterminated_parameter_list_expected="bootstrap/fixtures/diagnostics/unterminated_parameter_list.json"
for_in_list_fixture="bootstrap/fixtures/parser/for_in_list.zp"
for_in_list_expected="bootstrap/fixtures/parser/for_in_list.ast.json"
try_catch_simple_fixture="bootstrap/fixtures/parser/try_catch_simple.zp"
try_catch_simple_expected="bootstrap/fixtures/parser/try_catch_simple.ast.json"
default_named_args_fixture="bootstrap/fixtures/parser/default_named_args.zp"
default_named_args_expected="bootstrap/fixtures/parser/default_named_args.ast.json"
generic_annotated_fn_fixture="bootstrap/fixtures/parser/generic_annotated_fn.zp"
generic_annotated_fn_expected="bootstrap/fixtures/parser/generic_annotated_fn.ast.json"
member_access_fixture="bootstrap/fixtures/parser/member_access.zp"
member_access_expected="bootstrap/fixtures/parser/member_access.ast.json"
postfix_indexing_fixture="bootstrap/fixtures/parser/postfix_indexing.zp"
postfix_indexing_expected="bootstrap/fixtures/parser/postfix_indexing.ast.json"
bool_literals_fixture="bootstrap/fixtures/parser/bool_literals.zp"
bool_literals_expected="bootstrap/fixtures/parser/bool_literals.ast.json"
text_escape_fixture="bootstrap/fixtures/parser/text_escape.zp"
text_escape_expected="bootstrap/fixtures/parser/text_escape.ast.json"
module_import_fixture="bootstrap/fixtures/parser/module_import.zp"
module_import_expected="bootstrap/fixtures/parser/module_import.ast.json"
result_constructors_fixture="bootstrap/fixtures/parser/result_constructors.zp"
result_constructors_expected="bootstrap/fixtures/parser/result_constructors.ast.json"
option_constructors_fixture="bootstrap/fixtures/parser/option_constructors.zp"
option_constructors_expected="bootstrap/fixtures/parser/option_constructors.ast.json"
await_expression_fixture="bootstrap/fixtures/parser/await_expression.zp"
await_expression_expected="bootstrap/fixtures/parser/await_expression.ast.json"
for path in "$valid_fixture" "$valid_expected" "$compound_fixture" "$compound_expected" "$two_fixture" "$two_expected" "$unicode_fixture" "$unicode_expected" "$number_fixture" "$number_expected" "$negative_fixture" "$negative_expected" "$decimal_fixture" "$decimal_expected" "$multiplicative_fixture" "$multiplicative_expected" "$grouped_fixture" "$grouped_expected" "$assignment_fixture" "$assignment_expected" "$logic_fixture" "$logic_expected" "$function_fixture" "$function_expected" "$loop_fixture" "$loop_expected" "$class_fixture" "$class_expected" "$full_expression_fixture" "$full_expression_expected" "$three_declarations_fixture" "$three_declarations_expected" "$nested_calls_fixture" "$nested_calls_expected" "$parenthesized_nested_fixture" "$parenthesized_nested_expected" "$nested_blocks_fixture" "$nested_blocks_expected" "$three_argument_call_fixture" "$three_argument_call_expected" "$control_flow_fixture" "$control_flow_expected" "$invalid_indentation_fixture" "$invalid_indentation_expected" "bootstrap/fixtures/parser/unexpected_indentation.zp" "bootstrap/fixtures/parser/unexpected_indentation.json" "$mixed_top_level_fixture" "$mixed_top_level_expected" "$nested_function_fixture" "$nested_function_expected" "$nested_class_method_fixture" "$nested_class_method_expected" "$mixed_recursive_fixture" "$mixed_recursive_expected" "$while_simple_fixture" "$while_simple_expected" "$deep_mixed_fixture" "$deep_mixed_expected" "$four_argument_fixture" "$four_argument_expected" "$parenthesized_not_fixture" "$parenthesized_not_expected" "$nested_assignment_fixture" "$nested_assignment_expected" "$invalid_fixture" "$invalid_expected" "$unexpected_fixture" "$unexpected_expected" "$missing_assignment_fixture" "$missing_assignment_expected" "$missing_function_paren_fixture" "$missing_function_paren_expected" "$missing_function_name_fixture" "$missing_function_name_expected" "$missing_if_condition_fixture" "$missing_if_condition_expected" "$missing_while_condition_fixture" "$missing_while_condition_expected" "$incomplete_assignment_fixture" "$incomplete_assignment_expected" "$unterminated_expression_fixture" "$unterminated_expression_expected" "$unterminated_parameter_list_fixture" "$unterminated_parameter_list_expected" "$for_in_list_fixture" "$for_in_list_expected" "$try_catch_simple_fixture" "$try_catch_simple_expected" "$default_named_args_fixture" "$default_named_args_expected" "$generic_annotated_fn_fixture" "$generic_annotated_fn_expected" "$member_access_fixture" "$member_access_expected" "$postfix_indexing_fixture" "$postfix_indexing_expected" "$bool_literals_fixture" "$bool_literals_expected" "$text_escape_fixture" "$text_escape_expected" "$module_import_fixture" "$module_import_expected" "$result_constructors_fixture" "$result_constructors_expected" "$option_constructors_fixture" "$option_constructors_expected" "$await_expression_fixture" "$await_expression_expected" "bootstrap/b1/parser.zp"; do
  [[ -f "$path" ]] || { printf 'missing parser candidate fixture: %s\n' "$path" >&2; exit 2; }
done

runner=$(mktemp "$ROOT_DIR/.zepa-b1-parser-candidate-runner.XXXXXX.zp")
runner_rel=$(basename "$runner")
output=$(mktemp "${TMPDIR:-/tmp}/zepa-b1-parser-candidate-output.XXXXXX")
expected=$(mktemp "${TMPDIR:-/tmp}/zepa-b1-parser-candidate-expected.XXXXXX")
normalized_output=$(mktemp "${TMPDIR:-/tmp}/zepa-b1-parser-candidate-normalized.XXXXXX")
normalized_expected=$(mktemp "${TMPDIR:-/tmp}/zepa-b1-parser-candidate-expected-normalized.XXXXXX")
trap 'rm -f "$runner" "$output" "$expected" "$normalized_output" "$normalized_expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b1/lexer.zp"
import "bootstrap/b1/parser.zp"
let valid = read_text("bootstrap/fixtures/parser/arithmetic.zp")
let compound = read_text("bootstrap/fixtures/parser/compound.zp")
let two = read_text("bootstrap/fixtures/parser/two_declarations.zp")
let unicode = read_text("bootstrap/fixtures/parser/unicode_identifier.zp")
let number = read_text("bootstrap/fixtures/parser/multi_digit_number.zp")
let negative = read_text("bootstrap/fixtures/parser/negative_number.zp")
let decimal = read_text("bootstrap/fixtures/parser/numeric_literals.zp")
let multiplicative = read_text("bootstrap/fixtures/parser/multiplicative_additive.zp")
let grouped = read_text("bootstrap/fixtures/parser/grouped_expression.zp")
let assignment = read_text("bootstrap/fixtures/parser/assignment_statement.zp")
let logic = read_text("bootstrap/fixtures/parser/logical_comparison_matrix.zp")
let function = read_text("bootstrap/fixtures/parser/simple_function.zp")
let loop = read_text("bootstrap/fixtures/parser/simple_loop.zp")
let class_source = read_text("bootstrap/fixtures/parser/simple_class.zp")
let full_expression = read_text("bootstrap/fixtures/parser/full_expression.zp")
let three_declarations = read_text("bootstrap/fixtures/parser/three_declarations.zp")
let nested_calls = read_text("bootstrap/fixtures/parser/nested_calls.zp")
let parenthesized_nested = read_text("bootstrap/fixtures/parser/parenthesized_nested.zp")
let nested_blocks = read_text("bootstrap/fixtures/parser/nested_blocks.zp")
let three_argument_call = read_text("bootstrap/fixtures/parser/three_argument_call.zp")
let control_flow = read_text("bootstrap/fixtures/parser/control_flow.zp")
let invalid_indentation = read_text("bootstrap/fixtures/parser/invalid_indentation.zp")
let unexpected_indentation = read_text("bootstrap/fixtures/parser/unexpected_indentation.zp")
let mixed_top_level = read_text("bootstrap/fixtures/parser/mixed_top_level.zp")
let nested_function = read_text("bootstrap/fixtures/parser/nested_function_blocks.zp")
let nested_class_method = read_text("bootstrap/fixtures/parser/nested_class_method.zp")
let mixed_recursive = read_text("bootstrap/fixtures/parser/mixed_recursive_sequence.zp")
let while_simple = read_text("bootstrap/fixtures/parser/while_simple.zp")
let deep_mixed = read_text("bootstrap/fixtures/parser/deep_mixed_blocks.zp")
let four_argument = read_text("bootstrap/fixtures/parser/four_argument_call.zp")
let parenthesized_not = read_text("bootstrap/fixtures/parser/parenthesized_not.zp")
let nested_assignment = read_text("bootstrap/fixtures/parser/nested_assignment_block.zp")
let invalid = read_text("bootstrap/fixtures/diagnostics/missing_closing_bracket.zp")
let unexpected = read_text("bootstrap/fixtures/diagnostics/unexpected_closing_bracket.zp")
let missing_assignment = read_text("bootstrap/fixtures/diagnostics/missing_assignment.zp")
let missing_function_paren = read_text("bootstrap/fixtures/diagnostics/missing_function_paren.zp")
let missing_function_name = read_text("bootstrap/fixtures/diagnostics/missing_function_name.zp")
let missing_if_condition = read_text("bootstrap/fixtures/diagnostics/missing_if_condition.zp")
let missing_while_condition = read_text("bootstrap/fixtures/diagnostics/missing_while_condition.zp")
let incomplete_assignment = read_text("bootstrap/fixtures/diagnostics/incomplete_assignment.zp")
let unterminated_expression = read_text("bootstrap/fixtures/diagnostics/unterminated_expression.zp")
let unterminated_parameter_list = read_text("bootstrap/fixtures/diagnostics/unterminated_parameter_list.zp")
let for_in_list = read_text("bootstrap/fixtures/parser/for_in_list.zp")
let try_catch_simple = read_text("bootstrap/fixtures/parser/try_catch_simple.zp")
let default_named_args = read_text("bootstrap/fixtures/parser/default_named_args.zp")
let generic_annotated_fn = read_text("bootstrap/fixtures/parser/generic_annotated_fn.zp")
let member_access = read_text("bootstrap/fixtures/parser/member_access.zp")
let postfix_indexing = read_text("bootstrap/fixtures/parser/postfix_indexing.zp")
let bool_literals = read_text("bootstrap/fixtures/parser/bool_literals.zp")
let text_escape = read_text("bootstrap/fixtures/parser/text_escape.zp")
let module_import = read_text("bootstrap/fixtures/parser/module_import.zp")
let result_constructors = read_text("bootstrap/fixtures/parser/result_constructors.zp")
let option_constructors = read_text("bootstrap/fixtures/parser/option_constructors.zp")
let await_expression = read_text("bootstrap/fixtures/parser/await_expression.zp")
let valid_tokens = from_json(lex(valid, "bootstrap/fixtures/parser/arithmetic.zp"))
let compound_tokens = from_json(lex(compound, "bootstrap/fixtures/parser/compound.zp"))
let two_tokens = from_json(lex(two, "bootstrap/fixtures/parser/two_declarations.zp"))
let unicode_tokens = from_json(lex(unicode, "bootstrap/fixtures/parser/unicode_identifier.zp"))
let number_tokens = from_json(lex(number, "bootstrap/fixtures/parser/multi_digit_number.zp"))
let negative_tokens = from_json(lex(negative, "bootstrap/fixtures/parser/negative_number.zp"))
let decimal_tokens = from_json(lex(decimal, "bootstrap/fixtures/parser/numeric_literals.zp"))
let multiplicative_tokens = from_json(lex(multiplicative, "bootstrap/fixtures/parser/multiplicative_additive.zp"))
let grouped_tokens = from_json(lex(grouped, "bootstrap/fixtures/parser/grouped_expression.zp"))
let assignment_tokens = from_json(lex(assignment, "bootstrap/fixtures/parser/assignment_statement.zp"))
let logic_tokens = from_json(lex(logic, "bootstrap/fixtures/parser/logical_comparison_matrix.zp"))
let function_tokens = from_json(lex(function, "bootstrap/fixtures/parser/simple_function.zp"))
let loop_tokens = from_json(lex(loop, "bootstrap/fixtures/parser/simple_loop.zp"))
let class_tokens = from_json(lex(class_source, "bootstrap/fixtures/parser/simple_class.zp"))
let full_expression_tokens = from_json(lex(full_expression, "bootstrap/fixtures/parser/full_expression.zp"))
let three_declarations_tokens = from_json(lex(three_declarations, "bootstrap/fixtures/parser/three_declarations.zp"))
let nested_calls_tokens = from_json(lex(nested_calls, "bootstrap/fixtures/parser/nested_calls.zp"))
let parenthesized_nested_tokens = from_json(lex(parenthesized_nested, "bootstrap/fixtures/parser/parenthesized_nested.zp"))
let nested_blocks_tokens = from_json(lex(nested_blocks, "bootstrap/fixtures/parser/nested_blocks.zp"))
let three_argument_call_tokens = from_json(lex(three_argument_call, "bootstrap/fixtures/parser/three_argument_call.zp"))
let control_flow_tokens = from_json(lex(control_flow, "bootstrap/fixtures/parser/control_flow.zp"))
let invalid_indentation_tokens = from_json(lex(invalid_indentation, "bootstrap/fixtures/parser/invalid_indentation.zp"))
let unexpected_indentation_tokens = from_json(lex(unexpected_indentation, "bootstrap/fixtures/parser/unexpected_indentation.zp"))
let mixed_top_level_tokens = from_json(lex(mixed_top_level, "bootstrap/fixtures/parser/mixed_top_level.zp"))
let nested_function_tokens = from_json(lex(nested_function, "bootstrap/fixtures/parser/nested_function_blocks.zp"))
let nested_class_method_tokens = from_json(lex(nested_class_method, "bootstrap/fixtures/parser/nested_class_method.zp"))
let mixed_recursive_tokens = from_json(lex(mixed_recursive, "bootstrap/fixtures/parser/mixed_recursive_sequence.zp"))
let while_simple_tokens = from_json(lex(while_simple, "bootstrap/fixtures/parser/while_simple.zp"))
let deep_mixed_tokens = from_json(lex(deep_mixed, "bootstrap/fixtures/parser/deep_mixed_blocks.zp"))
let four_argument_tokens = from_json(lex(four_argument, "bootstrap/fixtures/parser/four_argument_call.zp"))
let parenthesized_not_tokens = from_json(lex(parenthesized_not, "bootstrap/fixtures/parser/parenthesized_not.zp"))
let nested_assignment_tokens = from_json(lex(nested_assignment, "bootstrap/fixtures/parser/nested_assignment_block.zp"))
let invalid_tokens = from_json(lex(invalid, "bootstrap/fixtures/diagnostics/missing_closing_bracket.zp"))
let unexpected_tokens = from_json(lex(unexpected, "bootstrap/fixtures/diagnostics/unexpected_closing_bracket.zp"))
let missing_assignment_tokens = from_json(lex(missing_assignment, "bootstrap/fixtures/diagnostics/missing_assignment.zp"))
let missing_function_paren_tokens = from_json(lex(missing_function_paren, "bootstrap/fixtures/diagnostics/missing_function_paren.zp"))
let missing_function_name_tokens = from_json(lex(missing_function_name, "bootstrap/fixtures/diagnostics/missing_function_name.zp"))
let missing_if_condition_tokens = from_json(lex(missing_if_condition, "bootstrap/fixtures/diagnostics/missing_if_condition.zp"))
let missing_while_condition_tokens = from_json(lex(missing_while_condition, "bootstrap/fixtures/diagnostics/missing_while_condition.zp"))
let incomplete_assignment_tokens = from_json(lex(incomplete_assignment, "bootstrap/fixtures/diagnostics/incomplete_assignment.zp"))
let unterminated_expression_tokens = from_json(lex(unterminated_expression, "bootstrap/fixtures/diagnostics/unterminated_expression.zp"))
let unterminated_parameter_list_tokens = from_json(lex(unterminated_parameter_list, "bootstrap/fixtures/diagnostics/unterminated_parameter_list.zp"))
let for_in_list_tokens = from_json(lex(for_in_list, "bootstrap/fixtures/parser/for_in_list.zp"))
let try_catch_simple_tokens = from_json(lex(try_catch_simple, "bootstrap/fixtures/parser/try_catch_simple.zp"))
let default_named_args_tokens = from_json(lex(default_named_args, "bootstrap/fixtures/parser/default_named_args.zp"))
let generic_annotated_fn_tokens = from_json(lex(generic_annotated_fn, "bootstrap/fixtures/parser/generic_annotated_fn.zp"))
let member_access_tokens = from_json(lex(member_access, "bootstrap/fixtures/parser/member_access.zp"))
let postfix_indexing_tokens = from_json(lex(postfix_indexing, "bootstrap/fixtures/parser/postfix_indexing.zp"))
let bool_literals_tokens = from_json(lex(bool_literals, "bootstrap/fixtures/parser/bool_literals.zp"))
let text_escape_tokens = from_json(lex(text_escape, "bootstrap/fixtures/parser/text_escape.zp"))
let module_import_tokens = from_json(lex(module_import, "bootstrap/fixtures/parser/module_import.zp"))
let result_constructors_tokens = from_json(lex(result_constructors, "bootstrap/fixtures/parser/result_constructors.zp"))
let option_constructors_tokens = from_json(lex(option_constructors, "bootstrap/fixtures/parser/option_constructors.zp"))
let await_expression_tokens = from_json(lex(await_expression, "bootstrap/fixtures/parser/await_expression.zp"))
say parse_or_diagnostics(valid, valid_tokens["tokens"], "bootstrap/fixtures/parser/arithmetic.zp")
say parse_or_diagnostics(compound, compound_tokens["tokens"], "bootstrap/fixtures/parser/compound.zp")
say parse_or_diagnostics(two, two_tokens["tokens"], "bootstrap/fixtures/parser/two_declarations.zp")
say parse_or_diagnostics(unicode, unicode_tokens["tokens"], "bootstrap/fixtures/parser/unicode_identifier.zp")
say parse_or_diagnostics(number, number_tokens["tokens"], "bootstrap/fixtures/parser/multi_digit_number.zp")
say parse_or_diagnostics(negative, negative_tokens["tokens"], "bootstrap/fixtures/parser/negative_number.zp")
say parse_or_diagnostics(decimal, decimal_tokens["tokens"], "bootstrap/fixtures/parser/numeric_literals.zp")
say parse_or_diagnostics(multiplicative, multiplicative_tokens["tokens"], "bootstrap/fixtures/parser/multiplicative_additive.zp")
say parse_or_diagnostics(grouped, grouped_tokens["tokens"], "bootstrap/fixtures/parser/grouped_expression.zp")
say parse_or_diagnostics(assignment, assignment_tokens["tokens"], "bootstrap/fixtures/parser/assignment_statement.zp")
say parse_or_diagnostics(logic, logic_tokens["tokens"], "bootstrap/fixtures/parser/logical_comparison_matrix.zp")
say parse_or_diagnostics(function, function_tokens["tokens"], "bootstrap/fixtures/parser/simple_function.zp")
say parse_or_diagnostics(loop, loop_tokens["tokens"], "bootstrap/fixtures/parser/simple_loop.zp")
say parse_or_diagnostics(class_source, class_tokens["tokens"], "bootstrap/fixtures/parser/simple_class.zp")
say parse_or_diagnostics(full_expression, full_expression_tokens["tokens"], "bootstrap/fixtures/parser/full_expression.zp")
say parse_or_diagnostics(three_declarations, three_declarations_tokens["tokens"], "bootstrap/fixtures/parser/three_declarations.zp")
say parse_or_diagnostics(nested_calls, nested_calls_tokens["tokens"], "bootstrap/fixtures/parser/nested_calls.zp")
say parse_or_diagnostics(parenthesized_nested, parenthesized_nested_tokens["tokens"], "bootstrap/fixtures/parser/parenthesized_nested.zp")
say parse_or_diagnostics(nested_blocks, nested_blocks_tokens["tokens"], "bootstrap/fixtures/parser/nested_blocks.zp")
say parse_or_diagnostics(three_argument_call, three_argument_call_tokens["tokens"], "bootstrap/fixtures/parser/three_argument_call.zp")
say parse_or_diagnostics(control_flow, control_flow_tokens["tokens"], "bootstrap/fixtures/parser/control_flow.zp")
say parse_or_diagnostics(invalid_indentation, invalid_indentation_tokens["tokens"], "bootstrap/fixtures/parser/invalid_indentation.zp")
say parse_or_diagnostics(unexpected_indentation, unexpected_indentation_tokens["tokens"], "bootstrap/fixtures/parser/unexpected_indentation.zp")
say parse_or_diagnostics(mixed_top_level, mixed_top_level_tokens["tokens"], "bootstrap/fixtures/parser/mixed_top_level.zp")
say parse_or_diagnostics(nested_function, nested_function_tokens["tokens"], "bootstrap/fixtures/parser/nested_function_blocks.zp")
say parse_or_diagnostics(nested_class_method, nested_class_method_tokens["tokens"], "bootstrap/fixtures/parser/nested_class_method.zp")
say parse_or_diagnostics(mixed_recursive, mixed_recursive_tokens["tokens"], "bootstrap/fixtures/parser/mixed_recursive_sequence.zp")
say parse_or_diagnostics(while_simple, while_simple_tokens["tokens"], "bootstrap/fixtures/parser/while_simple.zp")
say parse_or_diagnostics(deep_mixed, deep_mixed_tokens["tokens"], "bootstrap/fixtures/parser/deep_mixed_blocks.zp")
say parse_or_diagnostics(four_argument, four_argument_tokens["tokens"], "bootstrap/fixtures/parser/four_argument_call.zp")
say parse_or_diagnostics(parenthesized_not, parenthesized_not_tokens["tokens"], "bootstrap/fixtures/parser/parenthesized_not.zp")
say parse_or_diagnostics(nested_assignment, nested_assignment_tokens["tokens"], "bootstrap/fixtures/parser/nested_assignment_block.zp")
say parse_or_diagnostics(invalid, invalid_tokens["tokens"], "bootstrap/fixtures/diagnostics/missing_closing_bracket.zp")
say parse_or_diagnostics(unexpected, unexpected_tokens["tokens"], "bootstrap/fixtures/diagnostics/unexpected_closing_bracket.zp")
say parse_or_diagnostics(missing_assignment, missing_assignment_tokens["tokens"], "bootstrap/fixtures/diagnostics/missing_assignment.zp")
say parse_or_diagnostics(missing_function_paren, missing_function_paren_tokens["tokens"], "bootstrap/fixtures/diagnostics/missing_function_paren.zp")
say parse_or_diagnostics(missing_function_name, missing_function_name_tokens["tokens"], "bootstrap/fixtures/diagnostics/missing_function_name.zp")
say parse_or_diagnostics(missing_if_condition, missing_if_condition_tokens["tokens"], "bootstrap/fixtures/diagnostics/missing_if_condition.zp")
say parse_or_diagnostics(missing_while_condition, missing_while_condition_tokens["tokens"], "bootstrap/fixtures/diagnostics/missing_while_condition.zp")
say parse_or_diagnostics(incomplete_assignment, incomplete_assignment_tokens["tokens"], "bootstrap/fixtures/diagnostics/incomplete_assignment.zp")
say parse_or_diagnostics(unterminated_expression, unterminated_expression_tokens["tokens"], "bootstrap/fixtures/diagnostics/unterminated_expression.zp")
say parse_or_diagnostics(unterminated_parameter_list, unterminated_parameter_list_tokens["tokens"], "bootstrap/fixtures/diagnostics/unterminated_parameter_list.zp")
say parse_or_diagnostics(for_in_list, for_in_list_tokens["tokens"], "bootstrap/fixtures/parser/for_in_list.zp")
say parse_or_diagnostics(try_catch_simple, try_catch_simple_tokens["tokens"], "bootstrap/fixtures/parser/try_catch_simple.zp")
say parse_or_diagnostics(default_named_args, default_named_args_tokens["tokens"], "bootstrap/fixtures/parser/default_named_args.zp")
say parse_or_diagnostics(generic_annotated_fn, generic_annotated_fn_tokens["tokens"], "bootstrap/fixtures/parser/generic_annotated_fn.zp")
say parse_or_diagnostics(member_access, member_access_tokens["tokens"], "bootstrap/fixtures/parser/member_access.zp")
say parse_or_diagnostics(postfix_indexing, postfix_indexing_tokens["tokens"], "bootstrap/fixtures/parser/postfix_indexing.zp")
say parse_or_diagnostics(bool_literals, bool_literals_tokens["tokens"], "bootstrap/fixtures/parser/bool_literals.zp")
say parse_or_diagnostics(text_escape, text_escape_tokens["tokens"], "bootstrap/fixtures/parser/text_escape.zp")
say parse_or_diagnostics(module_import, module_import_tokens["tokens"], "bootstrap/fixtures/parser/module_import.zp")
say parse_or_diagnostics(result_constructors, result_constructors_tokens["tokens"], "bootstrap/fixtures/parser/result_constructors.zp")
say parse_or_diagnostics(option_constructors, option_constructors_tokens["tokens"], "bootstrap/fixtures/parser/option_constructors.zp")
say parse_or_diagnostics(await_expression, await_expression_tokens["tokens"], "bootstrap/fixtures/parser/await_expression.zp")
EOF
{
  cat "$valid_expected"
  cat "$compound_expected"
  cat "$two_expected"
  cat "$unicode_expected"
  cat "$number_expected"
  cat "$negative_expected"
  cat "$decimal_expected"
  cat "$multiplicative_expected"
  cat "$grouped_expected"
  cat "$assignment_expected"
  cat "$logic_expected"
  cat "$function_expected"
  cat "$loop_expected"
  cat "$class_expected"
  cat "$full_expression_expected"
  cat "$three_declarations_expected"
  cat "$nested_calls_expected"
  cat "$parenthesized_nested_expected"
  cat "$nested_blocks_expected"
  cat "$three_argument_call_expected"
  cat "$control_flow_expected"
  cat "$invalid_indentation_expected"
  cat "bootstrap/fixtures/parser/unexpected_indentation.json"
  cat "$mixed_top_level_expected"
  cat "$nested_function_expected"
  cat "$nested_class_method_expected"
  cat "$mixed_recursive_expected"
  cat "$while_simple_expected"
  cat "$deep_mixed_expected"
  cat "$four_argument_expected"
  cat "$parenthesized_not_expected"
  cat "$nested_assignment_expected"
  cat "$invalid_expected"
  cat "$unexpected_expected"
  cat "$missing_assignment_expected"
  cat "$missing_function_paren_expected"
  cat "$missing_function_name_expected"
  cat "$missing_if_condition_expected"
  cat "$missing_while_condition_expected"
  cat "$incomplete_assignment_expected"
  cat "$unterminated_expression_expected"
  cat "$unterminated_parameter_list_expected"
  cat "$for_in_list_expected"
  cat "$try_catch_simple_expected"
  cat "$default_named_args_expected"
  cat "$generic_annotated_fn_expected"
  cat "$member_access_expected"
  cat "$postfix_indexing_expected"
  cat "$bool_literals_expected"
  cat "$text_escape_expected"
  cat "$module_import_expected"
  cat "$result_constructors_expected"
  cat "$option_constructors_expected"
  cat "$await_expression_expected"
} > "$expected"
run_zepa "$runner_rel" > "$output"
python3 - "$output" "$expected" "$normalized_output" "$normalized_expected" <<'PY'
import json
import pathlib
import sys

def normalize_source_name(source_name):
    if not isinstance(source_name, str):
        return source_name
    source_name = source_name.replace("\\", "/")
    if source_name.startswith("/"):
        parts = source_name.split("/")
        if "bootstrap" in parts:
            idx = parts.index("bootstrap")
            source_name = "/".join(parts[idx:])
    return source_name

def normalize_paths(obj):
    if isinstance(obj, dict):
        for key, value in obj.items():
            if key == "source_name":
                obj[key] = normalize_source_name(value)
            else:
                normalize_paths(value)
    elif isinstance(obj, list):
        for item in obj:
            normalize_paths(item)

output_path = pathlib.Path(sys.argv[1])
expected_path = pathlib.Path(sys.argv[2])
normalized_output_path = pathlib.Path(sys.argv[3])
normalized_expected_path = pathlib.Path(sys.argv[4])

def normalize_and_dump(path, out_path):
    lines = []
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        data = json.loads(line)
        normalize_paths(data)
        lines.append(json.dumps(data, ensure_ascii=False, separators=(",", ":"), sort_keys=True))
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")

normalize_and_dump(output_path, normalized_output_path)
normalize_and_dump(expected_path, normalized_expected_path)
PY
if cmp "$normalized_output" "$normalized_expected"; then
    printf 'B1 Zepa parser candidate differential passed: arithmetic AST, compound AST, and token-driven delimiter diagnostics\n'
else
    printf 'B1 Zepa parser candidate differential failed\n' >&2
    python3 -c "
import sys
a = open(sys.argv[1]).read()
b = open(sys.argv[2]).read()
al = a.splitlines()
bl = b.splitlines()
for i, (la, lb) in enumerate(zip(al, bl)):
    if la != lb:
        print(f'First diff at line {i}:')
        for j, (ca, cb) in enumerate(zip(la, lb)):
            if ca != cb:
                print(f'  actual={repr(la[max(0,j-80):j+80])}')
                print(f'  expected={repr(lb[max(0,j-80):j+80])}')
                break
        break
" "$normalized_output" "$normalized_expected"
    exit 1
fi
rm -f "$normalized_output" "$normalized_expected"
