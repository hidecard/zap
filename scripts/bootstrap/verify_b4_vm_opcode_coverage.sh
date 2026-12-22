#!/usr/bin/env bash
# Verify the Zepa-owned VM opcode-coverage increment (blocker sub-step (a),
# first increment).
#
# Static part: bootstrap/b3/vm.zp must dispatch the seed-dialect list/map
# opcodes wired in this increment (list_concat, list_set, map_get, map_set,
# map_has_key, map_keys, map_values, list_len, list_get, list_append,
# list_contains, list_reverse, map_set_pair, in, str_concat), keep the
# count-less seed-dialect make_map form, and stay free of Rust toolchain
# references. The pre-existing b3-dialect ops (class_def, method_call,
# field_load, try_begin, ...) must remain dispatched.
# Evidence increment: guest string/list/json/file builtins
# (starts_with/ends_with/substring/char_at/trim/split/replace/sort/
# range/from_json/type/read_text/write_text) dispatch in the VM and
# exist in the C seed runtime, so the compiler-driver chain runs on
# the Zepa-produced seed. Semantics follow the Rust reference.
# Dynamic part: run hand-built bytecode programs through vm_run under a
# verified Zepa binary and compare output/error byte-for-byte with values
# hand-computed from the reference semantics in
# host/zepa-bootstrap/c_backend.py (vconcat, index_get/index_set,
# contains_value, map_get/map_set/map_has_key/map_keys/map_values) and
# host/zepa-bootstrap/compile.py (operand order; make_map + map_set_pair).
# Known deliberate divergence: vm_map_get returns none for a missing key
# (existing vm convention, same as the index op); the C backend returns "".
# Increment (a2) adds option/error/struct opcodes (46->61/66) and the
# pure builtins push/reverse/len_str/equal/is_error/error/error_message/
# option_is_some/option_is_none/option_unwrap_or (13->23/31). Canonical
# semantics follow c_backend.py: option_is_some/option_is_none/
# error_is_error push "true"/"false" strings, error values carry a
# message, struct is a map. Increment (a3.1) adds the pure builtins
# int/join/diagnostic (23->26/31, no VM state): int parses an optional
# leading "-" plus digits only (any other character, a leading "+", or
# empty input yields "0") and pushes the canonical decimal string; join
# delegates to host join after a list check and fails closed with
# join_non_list; diagnostic pushes code + " " + message with default
# code ZEPA-DIAG-000 for an empty code and no 512-byte truncation
# (decision D4). Increment (a3.2) adds the task registry: async_new /
# await opcodes (61->63/66) and async / await builtins (26->28/31).
# Canonical semantics follow c_backend.py: async_new stores the
# already-evaluated payload in a 256-entry task table and pushes a task
# value; await pushes the stored payload ("" for an unknown id). This
# is an evaluated-payload box, not concurrency (decision D1); cap
# exhaustion fails closed as task_registry_exhausted and await on a
# non-task fails closed as await_non_task instead of reading a task id
# off an arbitrary value. Increment (a3.3) adds the module registry:
# import_module / import_symbol / export_value (63->66/66, all seed
# opcodes dispatched). Canonical semantics follow c_backend.py:
# import_module creates/returns the named module map (64-entry cap,
# exhaustion fails closed as module_registry_exhausted) and makes it
# active; export_value writes the active module's export map (creating
# __main__ first when no module exists); import_symbol reads the module
# map handed back by import_module. The C export/import asymmetry is
# replicated and pinned by fixture: an exported symbol is NOT visible
# via import_symbol. Module maps are registry snapshots: map_set_pair
# on a returned map does not alias back into the registry (same
# aliasing divergence class as index_store/struct_set). No file
# loading happens here; that belongs to the runner sub-step.
# Increment (a3.4) adds the file builtins read_file / write_file /
# exists (28->31/31, all seed builtins dispatched), completing opcode
# + builtin coverage closure. They delegate to the host Zepa
# read_text / write_text / exists, inheriting host path confinement
# (decision D3) instead of the C backend's unconfined I/O, while
# keeping the C-canonical surface: exists and write_file push
# "true"/"false" strings and a missing read_file pushes the error
# value read_file_failed (pre-checked via host exists, since host
# read errors are hard). A host write failure is likewise a hard host
# error rather than "false"; that divergence is documented here, not
# pinned by fixture. Runner increment r1 (blocker sub-step (b)) adds
# end-to-end fixtures: bootstrap/b4/runner_entry.zp compiles single-file
# Zepa source with the Zepa-owned seed frontend and executes it on this VM;
# vm_step now guards the optional function_def binding key (seed lowering
# emits function_def without binding/captures). Runner increment r2 adds
# import resolution: top-level import lines are resolved recursively and
# inlined at the import position (shared global scope, each path once --
# the cycle guard), export prefixes are stripped, and a missing import
# fails closed as import_not_found:<path>. Runner increment r3 adds
# guest argv: the VM registries carry an argv list (vm_run_with_argv),
# argv()/argc() builtins return it, and the runner forwards a
# caller-supplied argument list (plain entry points pass []).
# Differential increment s2 adds a corpus of guest programs run through
# the seed/runner path and compared with Rust-zepa reference semantics
# (arithmetic, comparison, logic, strings, lists, maps, loops,
# recursion, argv forwarding). Declared divergences from Rust zepa,
# pinned by the bytecode/seed fixtures above where noted: async is an
# evaluated-payload box, not concurrency; export_value writes are not
# visible via import_symbol (C asymmetry replicated); module maps are
# registry snapshots, not aliases; option/error/file predicates push
# "true"/"false" strings; a missing map key reads none, not "";
# VM map values print in VM map form; unsupported guest constructs
# may be silent-dropped by the bounded seed frontend instead of
# producing Rust diagnostics; and the native process exit code is
# not yet mapped from result exit_code (C exit surface pending, s3).
# Index assignment mutates in place, matching the C backend
# (index_set/list_set mutate the container object; seed lowering
# emits load + list_set + pop, discarding the pushed reference):
# the VM list_set op writes the updated container back to every
# binding whose current value structurally equals the target, so
# aliases observe the mutation. Declared divergence: a distinct
# but structurally equal container binding is written back too,
# since VM values carry no object identity.
# Frontend f2 adds break/continue in while/for to the seed frontend
# (loop-context threading in seed_lowering.zp; break/continue emit
# try_end per enclosing try inside the loop, then a sentinel jump
# patched by the innermost loop; outside a loop they are silently
# dropped). Runner fixtures below pin while/for break and continue,
# nested-loop inner-only break, break inside if inside while, a loop
# inside a function, continue inside try (handler popped, so a later
# raise is uncaught), and the outside-loop silent drop.
# Frontend f3 adds field access / method call to the seed frontend
# ("." OP token in seed_frontend.zp, postfix .field / .method(args)
# in seed_parser.zp, receiver-name lowering in seed_lowering.zp:
# x.y -> field_load, x.y.z -> field_load_path, <expr>.y ->
# field_load_value, x.y = v -> field_store, x.y.z = v ->
# field_store_path, x.m(args) -> method_call with args pushed
# first; a non-variable method receiver is compiled into a
# __zepa_recv_<base> temporary because the VM has no
# method_call_value). VM field/method ops act on objects
# ({class_name, fields, object}), not maps, and guest source
# cannot construct an object until f4 (class def), so the
# positive semantics are pinned below with direct VM programs
# over const-constructed objects (field_load / field_load_path /
# field_load_value, field_store then read incl. a new field,
# field_store_path creating a nested Dynamic object, method_call
# resolving through class_def + owner function_def with the
# receiver bound as the first parameter), while the frontend
# paths are pinned with runner fixtures whose VM errors are
# deterministic from vm.zp (unknown_local for an unbound receiver,
# not_object for a nested path on a map, unknown_call for a
# method on a map receiver, which has no class_name, and for a
# call-expression receiver). A "." after a number literal stays
# trailing input ("1.5" reads as 1), exactly as before f3.
# Frontend f4 adds class def + methods + constructor call to the
# seed frontend (class/extends statement, fn/def methods with
# self auto-inserted and init renamed to __init__, let field
# declarations as an __init__ field_store prologue, class_def +
# owner function_def emission in definition order, method
# epilogues -- load self + return_value for __init__ so field
# stores survive the VM constructor dispatch, return_none for
# other methods -- new("Name", args) rewritten to the plain
# class-name call the VM constructor dispatch handles, and
# super.method(args) lowered to super_call). Runner fixtures
# below pin construction + field read, field write on a
# constructed instance, a method reading self, auto-inserted
# self, two independent instances, the new() form, field
# defaults with a synthesised __init__, zero-arg construction
# with no init, init arity and unknown-class errors,
# inheritance with super.init, mutating-method value semantics
# (unassigned bump() leaves the instance unchanged, reassigned
# bump() persists), and the VM quirk that __init__ return
# leaves `self` bound in the caller. The f4 fix (coverage CI
# 49949680372 host index-out-of-range on the first class
# program; no ideal-semantics trace reproduces it) removes the
# lexically nested `for` loops from class emission in
# seed_compile_program (explicit-index while loops, identical
# emitted instructions), guards class/method headers at EOF
# (empty class / empty method body, pinned below), and makes
# this gate print the partial fixture output on a host crash
# so the triggering fixture is the next line in source order.
# Frontend f5 adds import/export statement lowering + nested-fn
# closures to the seed frontend (seed_lowering.zp only). File
# loading stays with the runner: top-level imports are inlined
# and top-level export prefixes stripped before compilation, so
# the f5 lowering is pinned below by direct seed_compile_program
# fixtures (bypassing runner preprocessing) plus runner fixtures
# for the forms the runner leaves alone (nested import, nested
# fn). import "path" lowers to const + import_module + pop: the
# VM registers/activates the module and pushes its empty module
# map, loading no file and binding no names (a missing file is
# not an error at this layer; the runner import_not_found above
# remains the fail-closed path, and module-provided names stay
# unbound). export let / export fn additionally emit const name
# + load name + export_value (active module's export map,
# __main__ created when no import ran; the export/import_symbol
# asymmetry stays pinned by the direct VM fixtures -- there is
# no guest import_symbol syntax). A nested fn lowers inline to
# function_def {binding, captures, mangled name} + body +
# return_none: captures are the body's free names (variable
# references and assignment roots minus params and let/for/
# nested-fn-bound names, collected through nested bodies; call
# names are not captured), snapshotted at the definition point
# (the Rust reference reads live -- the snapshot divergence is
# pinned), bound in the callee and synced back into the
# caller's closure value on return, so returned counters keep
# state and two counters stay independent. Recursion through
# the nested fn's own name does not resolve (mangled definition
# name; unknown_call pinned), and break inside a nested fn
# cannot break an enclosing loop (context reset, pinned).
# Frontend f4 diagnostic (coverage CI 49970135655: partial output
# ends at f3_number_dot_unchanged, then host `index out of range`;
# trigger is the first f4 fixture, f4_construct_field_read). Two
# static traces plus the Rust host semantics (append clones, for
# iterates a snapshot, substring clamps, and/or short-circuit,
# index-out-of-range only from list[number] past the end) found no
# out-of-bounds index in the class parse/lower/VM path, so instead
# of a blind fix the gate now stages that fixture: compile-only
# probe (program length + opcode sequence), vm_run of the compiled
# program, a hand-built equivalent VM program, then runner
# class-only / construct-only / construct+read-x, each preceded by
# an f4_diag_stage marker. On a host crash the partial output's
# last marker names the failing stage in one CI cycle. The probes
# carry exact expected lines, so a green run also pins the staged
# semantics; remove them once the root cause is fixed.
# Frontend f4 fix3 (coverage CI 49984604048: crash inside
# seed_compile_program, after f4_diag_stage:compile): root cause
# is host while-condition evaluation against a stale vars snapshot
# (evaluator syncs vars only at statement start; assignment writes
# the frame), so `while index < len(xs): ... index = index + 1`
# runs one extra iteration and indexes xs[len]. The f4-fix
# explicit-index while loops introduced exactly that shape. Fix:
# while-true + internal guard (re-syncs at the guard statement),
# the idiom every older seed loop uses; applied to the field,
# method, class-method and new()-arg index loops in
# seed_lowering.zp. Diagnostic stage markers kept until
# runner_full passes. Proper host sync fix is separate.
# Gate file fixtures use fixed relative paths
# Guest sources containing "=" are bound with let first: the host
# line parser treats a bare "=" in an expression-statement call line
# (even inside a string literal) as an assignment and rejects it.
# inside the repository-root confinement, removed before the run and
# by the exit trap. This gate does not certify B4.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

fail() { echo "B4 VM opcode coverage failed: $*" >&2; exit 1; }

MODULE="bootstrap/b3/vm.zp"
[[ -f "$MODULE" ]] || fail "missing $MODULE"

for required in \
    'export fn vm_contains_value(' \
    'if op == "list_concat" or op == "str_concat":' \
    'if op == "list_len":' \
    'if op == "list_get":' \
    'if op == "list_set":' \
    'export fn vm_write_back_mutation(' \
    'if op == "list_append":' \
    'if op == "list_reverse":' \
    'if op == "list_contains":' \
    'if op == "in":' \
    'if op == "map_get":' \
    'if op == "map_set" or op == "map_set_pair":' \
    'if op == "map_has_key":' \
    'if op == "map_keys":' \
    'if op == "map_values":' \
    'export fn vm_is_error(' \
    'if op == "option_some":' \
    'if op == "option_none":' \
    'if op == "option_is_some":' \
    'if op == "option_is_none":' \
    'if op == "option_unwrap":' \
    'if op == "option_unwrap_or":' \
    'if op == "error_new":' \
    'if op == "error_is_error":' \
    'if op == "error_message":' \
    'if op == "error_unwrap":' \
    'if op == "struct_new":' \
    'if op == "struct_get":' \
    'if op == "struct_set":' \
    'if op == "struct_has_field":' \
    'if op == "struct_field_names":' \
    'if name == "push":' \
    'if name == "reverse":' \
    'if name == "len_str":' \
    'if name == "equal":' \
    'if name == "int":' \
    'if name == "join":' \
    'if name == "diagnostic":' \
    'export fn vm_is_task(' \
    'if op == "async_new":' \
    'if op == "await":' \
    'if name == "async":' \
    'if name == "await":' \
    'export fn vm_import_module(' \
    'if op == "import_module":' \
    'if op == "import_symbol":' \
    'if op == "export_value":' \
    'if name == "exists":' \
    'if name == "read_file":' \
    'if name == "write_file":' \
    'export fn vm_int_value(' \
    'if name == "option_unwrap_or":' \
    'if not contains(json(instruction), "\"count\""):' \
    'if op == "class_def" or op == "trait_def":' \
    'if op == "method_call":' \
    'if op == "field_load":' \
    'if op == "try_begin":' \
    'return vm_fail(advanced, "unknown_opcode:" + op)'; do
    if ! grep -Fq "$required" "$MODULE"; then
        echo "FAIL: vm missing required opcode dispatch: $required" >&2
        exit 1
    fi
done

if grep -n -E '\b(cargo|rustc|rustup)\b' "$MODULE"; then
    fail "vm contains a forbidden Rust/native fallback"
fi

RUNNER_ENTRY="bootstrap/b4/runner_entry.zp"
[[ -f "$RUNNER_ENTRY" ]] || fail "missing $RUNNER_ENTRY"
for required in \
    'import "bootstrap/b4/seed_lowering.zp"' \
    'import "bootstrap/b3/vm.zp"' \
    'export fn runner_run_source(' \
    'export fn runner_run_file(' \
    'export fn runner_run_source_with_argv(' \
    'export fn runner_run_file_with_argv(' \
    'export fn runner_resolve_imports(' \
    'seed_compile_program(resolved["source"])' \
    '"import_not_found:" + import_path' \
    'vm_run_with_argv(program, argv)' \
    '"file_not_found:" + path'; do
    if ! grep -Fq "$required" "$RUNNER_ENTRY"; then
        echo "FAIL: runner entry missing required structure: $required" >&2
        exit 1
    fi
done
if grep -n -E '\b(cargo|rustc|rustup)\b' "$RUNNER_ENTRY"; then
    fail "runner entry contains a forbidden Rust/native fallback"
fi

SEED_ENTRY="bootstrap/b4/seed_entry.zp"
[[ -f "$SEED_ENTRY" ]] || fail "missing $SEED_ENTRY"
for required in \
    'import "bootstrap/b4/runner_entry.zp"' \
    'export fn seed_dispatch(' \
    'export fn seed_main(' \
    '"usage: zepa run <file>' \
    'runner_run_file_with_argv(args[1]'; do
    if ! grep -Fq "$required" "$SEED_ENTRY"; then
        echo "FAIL: seed entry missing required structure: $required" >&2
        exit 1
    fi
done
if grep -n -E '\b(cargo|rustc|rustup)\b' "$SEED_ENTRY"; then
    fail "seed entry contains a forbidden Rust/native fallback"
fi

# s3 evidence wiring structure: general-purpose seed subject, produce
# default switch, and the C exit surface in both C backends.
SEED_MAIN="bootstrap/b4/seed_main.zp"
[[ -f "$SEED_MAIN" ]] || fail "missing $SEED_MAIN"
for required in \
    'import "bootstrap/b4/seed_entry.zp"' \
    'exit(seed_main())'; do
    if ! grep -Fq "$required" "$SEED_MAIN"; then
        echo "FAIL: seed main wrapper missing required structure: $required" >&2
        exit 1
    fi
done
grep -Fq 'source_path = "bootstrap/b4/seed_main.zp"' host/zepa-bootstrap/produce_zepa_seed.py \
    || fail "produce_zepa_seed.py default subject is not the seed entry wrapper"
grep -Fq 'def inline_imports(' host/zepa-bootstrap/produce_zepa_seed.py \
    || fail "produce_zepa_seed.py missing import inlining for the seed subject"
grep -Fq '"exit": (1, "builtin_exit(bi_args[0])")' host/zepa-bootstrap/c_backend.py \
    || fail "host C backend missing exit builtin"
grep -Fq 'name == "exit"' bootstrap/b4/c_backend.zp \
    || fail "Zepa-owned C backend missing exit builtin"
# Frontend f1 structure: try/except/raise lowering + seed bare-file dispatch.
grep -Fq '"op": "try_begin"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing try_begin lowering"
grep -Fq 'ends_with(command, ".zp")' bootstrap/b4/seed_entry.zp \
    || fail "seed entry missing bare-file dispatch"
# Frontend f2 structure: break/continue parse + loop-context lowering.
grep -Fq 'export fn seed_lower_stmts_ctx(' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing loop-context statement lowering"
grep -Fq 'export fn seed_lower_patch_loop_jumps(' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing break/continue sentinel patching"
grep -Fq '"kind": "break"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing break statement"
grep -Fq '"kind": "continue"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing continue statement"

# Frontend f3 structure: "." token, postfix field/method parse,
# receiver-name field/method lowering.
grep -Fq 'or ch == "."' bootstrap/b4/seed_frontend.zp \
    || fail "seed frontend missing dot token"
grep -Fq '"kind": "field"' bootstrap/b4/seed_parser.zp \
    || fail "seed parser missing field node"
grep -Fq '"kind": "method_call"' bootstrap/b4/seed_parser.zp \
    || fail "seed parser missing method_call node"
grep -Fq '"op": "field_load"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing field_load lowering"
grep -Fq '"op": "field_load_path"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing field_load_path lowering"
grep -Fq '"op": "field_load_value"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing field_load_value lowering"
grep -Fq '"op": "field_store"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing field_store lowering"
grep -Fq '"op": "field_store_path"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing field_store_path lowering"
grep -Fq '"op": "method_call"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing method_call lowering"

# Frontend f4 structure: class statement parse, class_def +
# owner function_def emission, init rename, new() rewrite,
# super_call lowering.
grep -Fq 'starts_with(text, "class ")' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing class statement"
grep -Fq '"op": "class_def"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing class_def emission"
grep -Fq '"owner": fn["name"]' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing method owner emission"
grep -Fq 'member_name = "__init__"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing init rename"
grep -Fq 'node["name"] == "new"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing new() constructor rewrite"
grep -Fq '"op": "super_call"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing super_call lowering"
grep -Fq 'if class_method_index >= len(class_methods):' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing f4-fix while-loop class emission"
grep -Fq 'if class_i >= len(lines) or lines[class_i]["indent"] <= indent:' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing f4-fix class EOF guard"

# Frontend f5 structure: import/export parse + lowering, nested-fn
# closure emission with capture collection.
grep -Fq 'starts_with(text, "import \"")' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing import statement"
grep -Fq 'starts_with(text, "export fn ")' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing export fn statement"
grep -Fq 'starts_with(text, "export let ")' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing export let statement"
grep -Fq '"op": "import_module"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing import_module lowering"
grep -Fq '"op": "export_value"' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing export_value lowering"
grep -Fq '"binding": stmt["name"]' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing closure binding emission"
grep -Fq 'export fn seed_lowering_closure_captures(' bootstrap/b4/seed_lowering.zp \
    || fail "seed lowering missing closure capture collection"

echo "PASS: Zepa VM opcode dispatch structure present"

ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
if [ ! -x "$ZEPA_BIN" ] && [ -x "$ZEPA_BIN.exe" ]; then
    ZEPA_BIN="$ZEPA_BIN.exe"
fi
if [ ! -x "$ZEPA_BIN" ]; then
    echo "SKIP: No Zepa binary available for VM opcode coverage test"
    exit 0
fi

TEST_FILE=$(mktemp ".zepa-vm-opcodes.XXXXXX.zp")
OUTPUT=$(mktemp)
trap 'rm -f "$TEST_FILE" "$OUTPUT" "${OUTPUT}.expected" .zepa-vm-coverage-roundtrip.txt .zepa-vm-coverage-missing.txt .zepa-runner-entry-main.zp .zepa-runner-entry-missing.zp .zepa-runner-lib.zp .zepa-runner-main2.zp .zepa-runner-cycle-a.zp .zepa-runner-cycle-b.zp .zepa-runner-lib2.zp .zepa-runner-main3.zp .zepa-runner-no-such.zp .zepa-runner-argv-main.zp .zepa-seed-missing.zp .zepa-vm-coverage-builtin.txt' EXIT

cat > "$TEST_FILE" <<'EOF'
import "bootstrap/b3/vm.zp"
import "bootstrap/b4/seed_lowering.zp"
import "bootstrap/b4/runner_entry.zp"
import "bootstrap/b4/seed_entry.zp"
fn check(name, program):
    let state = vm_run(program)
    if state["error"] == none:
        say name + ":" + json(state["output"]) + ":ok"
    else:
        say name + ":" + json(state["output"]) + ":error:" + state["error"]
check("list_concat", [{"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "make_list", "count": 2}, {"op": "const", "value": 3}, {"op": "make_list", "count": 1}, {"op": "list_concat"}, {"op": "print"}, {"op": "halt"}])
check("list_set", [{"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "const", "value": 3}, {"op": "make_list", "count": 3}, {"op": "const", "value": 1}, {"op": "const", "value": 9}, {"op": "list_set"}, {"op": "print"}, {"op": "halt"}])
check("list_set_map", [{"op": "const", "value": "k"}, {"op": "const", "value": 7}, {"op": "make_map", "count": 1}, {"op": "const", "value": "k"}, {"op": "const", "value": 8}, {"op": "list_set"}, {"op": "const", "value": "k"}, {"op": "map_get"}, {"op": "print"}, {"op": "halt"}])
check("map_get", [{"op": "const", "value": "a"}, {"op": "const", "value": 1}, {"op": "make_map", "count": 1}, {"op": "store", "name": "m"}, {"op": "load", "name": "m"}, {"op": "const", "value": "a"}, {"op": "map_get"}, {"op": "print"}, {"op": "load", "name": "m"}, {"op": "const", "value": "zz"}, {"op": "map_get"}, {"op": "const", "value": none}, {"op": "equal"}, {"op": "print"}, {"op": "halt"}])
check("map_set", [{"op": "const", "value": "a"}, {"op": "const", "value": 1}, {"op": "make_map", "count": 1}, {"op": "const", "value": "b"}, {"op": "const", "value": 2}, {"op": "map_set"}, {"op": "dup"}, {"op": "map_keys"}, {"op": "print"}, {"op": "map_values"}, {"op": "print"}, {"op": "halt"}])
check("map_set_pair_seed_make_map", [{"op": "make_map"}, {"op": "const", "value": "x"}, {"op": "const", "value": 5}, {"op": "map_set_pair"}, {"op": "const", "value": "y"}, {"op": "const", "value": 6}, {"op": "map_set_pair"}, {"op": "dup"}, {"op": "map_keys"}, {"op": "print"}, {"op": "map_values"}, {"op": "print"}, {"op": "halt"}])
check("map_has_key", [{"op": "const", "value": "a"}, {"op": "const", "value": 1}, {"op": "make_map", "count": 1}, {"op": "dup"}, {"op": "const", "value": "a"}, {"op": "map_has_key"}, {"op": "print"}, {"op": "const", "value": "b"}, {"op": "map_has_key"}, {"op": "print"}, {"op": "halt"}])
check("map_keys_order", [{"op": "const", "value": "b"}, {"op": "const", "value": 2}, {"op": "const", "value": "a"}, {"op": "const", "value": 1}, {"op": "make_map", "count": 2}, {"op": "map_keys"}, {"op": "print"}, {"op": "halt"}])
check("map_values_order", [{"op": "const", "value": "b"}, {"op": "const", "value": 2}, {"op": "const", "value": "a"}, {"op": "const", "value": 1}, {"op": "make_map", "count": 2}, {"op": "map_values"}, {"op": "print"}, {"op": "halt"}])
check("list_len", [{"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "const", "value": 3}, {"op": "make_list", "count": 3}, {"op": "list_len"}, {"op": "print"}, {"op": "const", "value": "abcd"}, {"op": "list_len"}, {"op": "print"}, {"op": "const", "value": "a"}, {"op": "const", "value": 1}, {"op": "const", "value": "b"}, {"op": "const", "value": 2}, {"op": "make_map", "count": 2}, {"op": "list_len"}, {"op": "print"}, {"op": "halt"}])
check("list_get", [{"op": "const", "value": 10}, {"op": "const", "value": 20}, {"op": "const", "value": 30}, {"op": "make_list", "count": 3}, {"op": "const", "value": 1}, {"op": "list_get"}, {"op": "print"}, {"op": "const", "value": "a"}, {"op": "const", "value": 7}, {"op": "make_map", "count": 1}, {"op": "const", "value": "a"}, {"op": "list_get"}, {"op": "print"}, {"op": "halt"}])
check("list_append", [{"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "make_list", "count": 2}, {"op": "const", "value": 3}, {"op": "list_append"}, {"op": "print"}, {"op": "halt"}])
check("list_reverse", [{"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "const", "value": 3}, {"op": "make_list", "count": 3}, {"op": "list_reverse"}, {"op": "print"}, {"op": "make_list", "count": 0}, {"op": "list_reverse"}, {"op": "print"}, {"op": "halt"}])
check("list_contains", [{"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "const", "value": 3}, {"op": "make_list", "count": 3}, {"op": "dup"}, {"op": "const", "value": 2}, {"op": "list_contains"}, {"op": "print"}, {"op": "const", "value": 9}, {"op": "list_contains"}, {"op": "print"}, {"op": "halt"}])
check("in", [{"op": "const", "value": 2}, {"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "const", "value": 3}, {"op": "make_list", "count": 3}, {"op": "in"}, {"op": "print"}, {"op": "const", "value": "a"}, {"op": "const", "value": "a"}, {"op": "const", "value": 1}, {"op": "make_map", "count": 1}, {"op": "in"}, {"op": "print"}, {"op": "const", "value": 5}, {"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "make_list", "count": 2}, {"op": "in"}, {"op": "print"}, {"op": "halt"}])
check("str_concat", [{"op": "const", "value": "ab"}, {"op": "const", "value": "cd"}, {"op": "str_concat"}, {"op": "print"}, {"op": "halt"}])
check("list_set_out_of_range", [{"op": "const", "value": 1}, {"op": "make_list", "count": 1}, {"op": "const", "value": 5}, {"op": "const", "value": 9}, {"op": "list_set"}, {"op": "print"}, {"op": "halt"}])
check("map_get_non_map", [{"op": "const", "value": 1}, {"op": "const", "value": "a"}, {"op": "map_get"}, {"op": "print"}, {"op": "halt"}])
check("list_contains_text", [{"op": "const", "value": "hello"}, {"op": "dup"}, {"op": "const", "value": "ell"}, {"op": "list_contains"}, {"op": "print"}, {"op": "dup"}, {"op": "const", "value": "z"}, {"op": "list_contains"}, {"op": "print"}, {"op": "const", "value": ""}, {"op": "list_contains"}, {"op": "print"}, {"op": "halt"}])
check("in_text", [{"op": "const", "value": "ell"}, {"op": "const", "value": "hello"}, {"op": "in"}, {"op": "print"}, {"op": "const", "value": "z"}, {"op": "const", "value": "hello"}, {"op": "in"}, {"op": "print"}, {"op": "halt"}])
check("contains_non_container", [{"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "list_contains"}, {"op": "print"}, {"op": "halt"}])
check("b3_dialect_regression", [{"op": "const", "value": 2}, {"op": "const", "value": 3}, {"op": "add"}, {"op": "print"}, {"op": "const", "value": "a"}, {"op": "const", "value": 1}, {"op": "make_map", "count": 1}, {"op": "const", "value": "a"}, {"op": "index"}, {"op": "print"}, {"op": "halt"}])
check("option_some_unwrap", [{"op": "const", "value": 42}, {"op": "option_some"}, {"op": "dup"}, {"op": "option_is_some"}, {"op": "print"}, {"op": "option_unwrap"}, {"op": "print"}, {"op": "halt"}])
check("option_none", [{"op": "option_none"}, {"op": "dup"}, {"op": "option_is_none"}, {"op": "print"}, {"op": "option_is_some"}, {"op": "print"}, {"op": "halt"}])
check("option_unwrap_or", [{"op": "const", "value": 7}, {"op": "option_some"}, {"op": "const", "value": 9}, {"op": "option_unwrap_or"}, {"op": "print"}, {"op": "option_none"}, {"op": "const", "value": 9}, {"op": "option_unwrap_or"}, {"op": "print"}, {"op": "halt"}])
check("option_unwrap_none_fails", [{"op": "option_none"}, {"op": "option_unwrap"}, {"op": "print"}, {"op": "halt"}])
check("error_new_message", [{"op": "const", "value": "boom"}, {"op": "error_new"}, {"op": "dup"}, {"op": "error_is_error"}, {"op": "print"}, {"op": "error_message"}, {"op": "print"}, {"op": "const", "value": 5}, {"op": "error_is_error"}, {"op": "print"}, {"op": "const", "value": 5}, {"op": "error_message"}, {"op": "print"}, {"op": "halt"}])
check("error_unwrap_value", [{"op": "const", "value": 11}, {"op": "error_unwrap"}, {"op": "print"}, {"op": "halt"}])
check("error_unwrap_error_fails", [{"op": "const", "value": "bad"}, {"op": "error_new"}, {"op": "error_unwrap"}, {"op": "print"}, {"op": "halt"}])
check("struct_ops", [{"op": "struct_new"}, {"op": "const", "value": "x"}, {"op": "const", "value": 3}, {"op": "struct_set"}, {"op": "const", "value": "y"}, {"op": "const", "value": 4}, {"op": "struct_set"}, {"op": "dup"}, {"op": "struct_field_names"}, {"op": "print"}, {"op": "dup"}, {"op": "const", "value": "x"}, {"op": "struct_get"}, {"op": "print"}, {"op": "dup"}, {"op": "const", "value": "y"}, {"op": "struct_has_field"}, {"op": "print"}, {"op": "const", "value": "zz"}, {"op": "struct_has_field"}, {"op": "print"}, {"op": "halt"}])
check("struct_get_non_map_fails", [{"op": "const", "value": 1}, {"op": "const", "value": "x"}, {"op": "struct_get"}, {"op": "print"}, {"op": "halt"}])
check("builtin_push_reverse", [{"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "make_list", "count": 2}, {"op": "const", "value": 3}, {"op": "call", "name": "push", "argc": 2}, {"op": "print"}, {"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "const", "value": 3}, {"op": "make_list", "count": 3}, {"op": "call", "name": "reverse", "argc": 1}, {"op": "print"}, {"op": "halt"}])
check("builtin_len_str_equal", [{"op": "const", "value": "hello"}, {"op": "call", "name": "len_str", "argc": 1}, {"op": "print"}, {"op": "const", "value": "a"}, {"op": "const", "value": "a"}, {"op": "call", "name": "equal", "argc": 2}, {"op": "print"}, {"op": "const", "value": "a"}, {"op": "const", "value": "b"}, {"op": "call", "name": "equal", "argc": 2}, {"op": "print"}, {"op": "halt"}])
check("builtin_error_option", [{"op": "const", "value": "oops"}, {"op": "call", "name": "error", "argc": 1}, {"op": "dup"}, {"op": "call", "name": "is_error", "argc": 1}, {"op": "print"}, {"op": "call", "name": "error_message", "argc": 1}, {"op": "print"}, {"op": "const", "value": 8}, {"op": "option_some"}, {"op": "dup"}, {"op": "call", "name": "option_is_some", "argc": 1}, {"op": "print"}, {"op": "const", "value": 1}, {"op": "call", "name": "option_unwrap_or", "argc": 2}, {"op": "print"}, {"op": "option_none"}, {"op": "call", "name": "option_is_none", "argc": 1}, {"op": "print"}, {"op": "halt"}])
check("builtin_int", [{"op": "const", "value": "42"}, {"op": "call", "name": "int", "argc": 1}, {"op": "print"}, {"op": "const", "value": "-007"}, {"op": "call", "name": "int", "argc": 1}, {"op": "print"}, {"op": "const", "value": "12a"}, {"op": "call", "name": "int", "argc": 1}, {"op": "print"}, {"op": "const", "value": ""}, {"op": "call", "name": "int", "argc": 1}, {"op": "print"}, {"op": "const", "value": "-"}, {"op": "call", "name": "int", "argc": 1}, {"op": "print"}, {"op": "const", "value": "+5"}, {"op": "call", "name": "int", "argc": 1}, {"op": "print"}, {"op": "const", "value": "-0"}, {"op": "call", "name": "int", "argc": 1}, {"op": "print"}, {"op": "const", "value": 9}, {"op": "call", "name": "int", "argc": 1}, {"op": "print"}, {"op": "halt"}])
check("builtin_join", [{"op": "const", "value": "a"}, {"op": "const", "value": "b"}, {"op": "make_list", "count": 2}, {"op": "const", "value": "-"}, {"op": "call", "name": "join", "argc": 2}, {"op": "print"}, {"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "const", "value": 3}, {"op": "make_list", "count": 3}, {"op": "const", "value": ","}, {"op": "call", "name": "join", "argc": 2}, {"op": "print"}, {"op": "make_list", "count": 0}, {"op": "const", "value": ","}, {"op": "call", "name": "join", "argc": 2}, {"op": "print"}, {"op": "halt"}])
check("builtin_join_non_list", [{"op": "const", "value": "a"}, {"op": "const", "value": "-"}, {"op": "call", "name": "join", "argc": 2}, {"op": "print"}, {"op": "halt"}])
check("builtin_diagnostic", [{"op": "const", "value": "ZEPA-E001"}, {"op": "const", "value": "bad input"}, {"op": "call", "name": "diagnostic", "argc": 2}, {"op": "print"}, {"op": "const", "value": ""}, {"op": "const", "value": "no code"}, {"op": "call", "name": "diagnostic", "argc": 2}, {"op": "print"}, {"op": "halt"}])
check("async_new_await", [{"op": "const", "value": 42}, {"op": "async_new"}, {"op": "await"}, {"op": "print"}, {"op": "const", "value": "hi"}, {"op": "async_new"}, {"op": "dup"}, {"op": "await"}, {"op": "print"}, {"op": "await"}, {"op": "print"}, {"op": "halt"}])
check("builtin_async_await", [{"op": "const", "value": 7}, {"op": "call", "name": "async", "argc": 1}, {"op": "call", "name": "await", "argc": 1}, {"op": "print"}, {"op": "const", "value": 1}, {"op": "const", "value": 2}, {"op": "make_list", "count": 2}, {"op": "call", "name": "async", "argc": 1}, {"op": "await"}, {"op": "print"}, {"op": "halt"}])
check("await_non_task_fails", [{"op": "const", "value": 5}, {"op": "await"}, {"op": "print"}, {"op": "halt"}])
check("builtin_await_non_task_fails", [{"op": "const", "value": "x"}, {"op": "call", "name": "await", "argc": 1}, {"op": "print"}, {"op": "halt"}])
check("async_across_call", [{"op": "function_def", "name": "make_task", "params": [], "binding": none, "captures": [], "entry": 1, "end": 4}, {"op": "const", "value": 99}, {"op": "async_new"}, {"op": "return_value"}, {"op": "call", "name": "make_task", "argc": 0}, {"op": "await"}, {"op": "print"}, {"op": "halt"}])
check("import_module_empty", [{"op": "const", "value": "alpha"}, {"op": "import_module"}, {"op": "dup"}, {"op": "map_keys"}, {"op": "print"}, {"op": "map_values"}, {"op": "print"}, {"op": "halt"}])
check("import_module_reimport_snapshot", [{"op": "const", "value": "alpha"}, {"op": "import_module"}, {"op": "const", "value": "k"}, {"op": "const", "value": 7}, {"op": "map_set_pair"}, {"op": "store", "name": "m"}, {"op": "const", "value": "alpha"}, {"op": "import_module"}, {"op": "const", "value": "k"}, {"op": "import_symbol"}, {"op": "const", "value": none}, {"op": "equal"}, {"op": "print"}, {"op": "load", "name": "m"}, {"op": "const", "value": "k"}, {"op": "import_symbol"}, {"op": "print"}, {"op": "halt"}])
check("export_import_asymmetry", [{"op": "const", "value": "beta"}, {"op": "import_module"}, {"op": "pop"}, {"op": "const", "value": "answer"}, {"op": "const", "value": 42}, {"op": "export_value"}, {"op": "const", "value": "beta"}, {"op": "import_module"}, {"op": "dup"}, {"op": "const", "value": "answer"}, {"op": "import_symbol"}, {"op": "const", "value": none}, {"op": "equal"}, {"op": "print"}, {"op": "map_keys"}, {"op": "print"}, {"op": "halt"}])
check("export_without_module", [{"op": "const", "value": "x"}, {"op": "const", "value": 1}, {"op": "export_value"}, {"op": "const", "value": "__main__"}, {"op": "import_module"}, {"op": "map_keys"}, {"op": "print"}, {"op": "halt"}])
check("import_symbol_from_map", [{"op": "const", "value": "k"}, {"op": "const", "value": 7}, {"op": "make_map", "count": 1}, {"op": "dup"}, {"op": "const", "value": "k"}, {"op": "import_symbol"}, {"op": "print"}, {"op": "const", "value": "zz"}, {"op": "import_symbol"}, {"op": "const", "value": none}, {"op": "equal"}, {"op": "print"}, {"op": "halt"}])
check("import_symbol_non_map_fails", [{"op": "const", "value": 1}, {"op": "const", "value": "k"}, {"op": "import_symbol"}, {"op": "print"}, {"op": "halt"}])
check("builtin_file_roundtrip", [{"op": "const", "value": ".zepa-vm-coverage-roundtrip.txt"}, {"op": "call", "name": "exists", "argc": 1}, {"op": "print"}, {"op": "const", "value": ".zepa-vm-coverage-roundtrip.txt"}, {"op": "const", "value": "zepa-vm-a34"}, {"op": "call", "name": "write_file", "argc": 2}, {"op": "print"}, {"op": "const", "value": ".zepa-vm-coverage-roundtrip.txt"}, {"op": "call", "name": "exists", "argc": 1}, {"op": "print"}, {"op": "const", "value": ".zepa-vm-coverage-roundtrip.txt"}, {"op": "call", "name": "read_file", "argc": 1}, {"op": "print"}, {"op": "halt"}])
check("builtin_read_file_missing", [{"op": "const", "value": ".zepa-vm-coverage-missing.txt"}, {"op": "call", "name": "read_file", "argc": 1}, {"op": "dup"}, {"op": "call", "name": "is_error", "argc": 1}, {"op": "print"}, {"op": "call", "name": "error_message", "argc": 1}, {"op": "print"}, {"op": "halt"}])
check("unknown_opcode_fails_closed", [{"op": "const", "value": 1}, {"op": "no_such_opcode"}, {"op": "print"}, {"op": "halt"}])
check("field_load_ops", [{"op": "const", "value": {"class_name": "Point", "fields": [{"name": "x", "value": 3}, {"name": "y", "value": 4}], "object": true}}, {"op": "store", "name": "p"}, {"field": "x", "op": "field_load", "receiver": "p"}, {"op": "print"}, {"op": "field_load_path", "path": ["p", "y"]}, {"op": "print"}, {"name": "p", "op": "load"}, {"field": "y", "op": "field_load_value"}, {"op": "print"}, {"op": "halt"}])
check("field_store_read", [{"op": "const", "value": {"class_name": "Point", "fields": [{"name": "x", "value": 3}], "object": true}}, {"op": "store", "name": "p"}, {"op": "const", "value": 9}, {"field": "x", "op": "field_store", "receiver": "p"}, {"op": "const", "value": 7}, {"field": "z", "op": "field_store", "receiver": "p"}, {"field": "x", "op": "field_load", "receiver": "p"}, {"op": "print"}, {"field": "z", "op": "field_load", "receiver": "p"}, {"op": "print"}, {"op": "halt"}])
check("field_store_path_nested", [{"op": "const", "value": {"class_name": "Dynamic", "fields": [], "object": true}}, {"op": "store", "name": "p"}, {"op": "const", "value": 5}, {"op": "field_store_path", "path": ["p", "a", "b"]}, {"op": "field_load_path", "path": ["p", "a", "b"]}, {"op": "print"}, {"name": "p", "op": "load"}, {"field": "a", "op": "field_load_value"}, {"field": "b", "op": "field_load_value"}, {"op": "print"}, {"op": "halt"}])
check("method_call_dispatch", [{"end": 1, "name": "Point", "op": "class_def", "parents": []}, {"binding": none, "captures": [], "end": 6, "entry": 2, "name": "add_x", "op": "function_def", "owner": "Point", "params": ["self", "n"]}, {"field": "x", "op": "field_load", "receiver": "self"}, {"name": "n", "op": "load"}, {"op": "add"}, {"op": "return_value"}, {"op": "const", "value": {"class_name": "Point", "fields": [{"name": "x", "value": 3}], "object": true}}, {"op": "store", "name": "p"}, {"op": "const", "value": 4}, {"argc": 1, "method": "add_x", "op": "method_call", "receiver": "p"}, {"op": "print"}, {"op": "halt"}])
fn check_runner(name, result):
    if result["status"] == "ok":
        say name + ":" + json(result["output"]) + ":ok:" + str(result["exit_code"])
    else:
        say name + ":" + json(result["output"]) + ":error:" + result["error"] + ":" + str(result["exit_code"])
check_runner("runner_arith", runner_run_source("say 1 + 2"))
let runner_while_source = "let total = 0\nlet i = 1\nwhile i <= 10:\n    total = total + i\n    i = i + 1\nsay total"
check_runner("runner_while_sum", runner_run_source(runner_while_source))
check_runner("runner_function", runner_run_source("fn double(x):\n    return x * 2\nsay double(21)"))
let runner_if_source = "let n = 7\nif n > 5:\n    say \"big\"\nelse:\n    say \"small\""
check_runner("runner_if_else", runner_run_source(runner_if_source))
let runner_list_source = "let xs = [1, 2, 3]\nsay xs[1]\nsay len(xs)"
check_runner("runner_list", runner_run_source(runner_list_source))
check_runner("runner_for", runner_run_source("for x in [10, 20]:\n    say x"))
check_runner("runner_string_concat", runner_run_source("say \"ze\" + \"pa\""))
check_runner("runner_unknown_local", runner_run_source("say missing_name"))
check_runner("runner_file", runner_run_file(".zepa-runner-entry-main.zp"))
check_runner("runner_file_missing", runner_run_file(".zepa-runner-entry-missing.zp"))
check_runner("runner_import_two_file", runner_run_file(".zepa-runner-main2.zp"))
check_runner("runner_import_cycle", runner_run_file(".zepa-runner-cycle-a.zp"))
check_runner("runner_import_dedupe", runner_run_file(".zepa-runner-main3.zp"))
check_runner("runner_import_missing", runner_run_source("import \".zepa-runner-no-such.zp\"\nsay 1"))
check_runner("runner_argv_echo", runner_run_source_with_argv("say argv()\nsay argc()", ["zepa", "hello", "world"]))
let runner_argv_index_source = "let args = argv()\nsay args[1]"
check_runner("runner_argv_index", runner_run_source_with_argv(runner_argv_index_source, ["prog", "second"]))
check_runner("runner_argv_default_empty", runner_run_source("say argv()\nsay argc()"))
check_runner("runner_argv_file", runner_run_file_with_argv(".zepa-runner-argv-main.zp", ["a", "b"]))
say runner_entry_ownership()["status"]
fn check_seed(name, result):
    say name + ":" + json(result["lines"]) + ":" + str(result["exit_code"])
check_seed("seed_help", seed_dispatch(["--help"]))
check_seed("seed_no_args", seed_dispatch([]))
check_seed("seed_unknown", seed_dispatch(["bogus"]))
check_seed("seed_run_no_file", seed_dispatch(["run"]))
check_seed("seed_run_missing", seed_dispatch(["run", ".zepa-seed-missing.zp"]))
check_seed("seed_run_file", seed_dispatch(["run", ".zepa-runner-entry-main.zp"]))
check_seed("seed_run_argv", seed_dispatch(["run", ".zepa-runner-argv-main.zp", "a", "b"]))
let diff_fib_source = "fn fib(n):\n    if n < 2:\n        return n\n    return fib(n - 1) + fib(n - 2)\nsay fib(10)"
check_runner("diff_fib", runner_run_source(diff_fib_source))
let diff_map_source = "let m = {\"a\": 1}\nsay m[\"a\"] + 1"
check_runner("diff_map", runner_run_source(diff_map_source))
let diff_arith_source = "say 2 + 3 * 4\nsay (2 + 3) * 4\nsay 10 - 4 - 3"
check_runner("diff_arith", runner_run_source(diff_arith_source))
let diff_compare_source = "say 3 < 5\nsay 5 <= 5\nsay 3 == 4\nsay 3 != 4"
check_runner("diff_compare", runner_run_source(diff_compare_source))
let diff_logic_source = "say 1 < 2 and 3 < 4\nsay 1 > 2 or 3 < 4"
check_runner("diff_logic", runner_run_source(diff_logic_source))
let diff_string_source = "say len(\"zepa\")\nsay \"a\" + \"b\" + \"c\""
check_runner("diff_string", runner_run_source(diff_string_source))
let diff_list_assign_source = "let xs = [1, 2, 3]\nxs[1] = 9\nsay xs\nsay xs[0] + xs[2]"
check_runner("diff_list_assign", runner_run_source(diff_list_assign_source))
let diff_list_alias_source = "let xs = [1, 2, 3]\nlet ys = xs\nxs[1] = 9\nsay ys"
check_runner("diff_list_alias", runner_run_source(diff_list_alias_source))
let diff_map_assign_source = "let m = {\"a\": 1}\nm[\"a\"] = 5\nsay m[\"a\"]"
check_runner("diff_map_assign", runner_run_source(diff_map_assign_source))
let diff_nested_source = "let total = 0\nfor x in [1, 2]:\n    for y in [10, 20]:\n        total = total + x * y\nsay total"
check_runner("diff_nested_loop", runner_run_source(diff_nested_source))
let diff_fact_source = "fn fact(n):\n    if n <= 1:\n        return 1\n    return n * fact(n - 1)\nsay fact(5)"
check_runner("diff_factorial", runner_run_source(diff_fact_source))
let diff_branch_source = "let n = 2\nif n == 1:\n    say \"one\"\nelse:\n    if n == 2:\n        say \"two\"\n    else:\n        say \"other\""
check_runner("diff_branch", runner_run_source(diff_branch_source))
let diff_map_sum_source = "let m = {\"a\": 1, \"b\": 2}\nsay m[\"a\"] + m[\"b\"]"
check_runner("diff_map_sum", runner_run_source(diff_map_sum_source))
let diff_str_cmp_source = "say \"zepa\" == \"zepa\"\nsay \"a\" != \"b\""
check_runner("diff_string_compare", runner_run_source(diff_str_cmp_source))
let diff_countdown_source = "let n = 3\nwhile n > 0:\n    say n\n    n = n - 1"
check_runner("diff_countdown", runner_run_source(diff_countdown_source))
check_seed("diff_seed_argv", seed_dispatch(["run", ".zepa-runner-argv-main.zp", "a", "b", "c"]))
let diff_try_source = "try:\n    raise \"boom\"\nexcept e:\n    say e"
check_runner("diff_try_raise", runner_run_source(diff_try_source))
let diff_try_ok_source = "try:\n    say 1\nexcept e:\n    say 2\nsay 3"
check_runner("diff_try_ok", runner_run_source(diff_try_ok_source))
let diff_try_fn_source = "fn boom():\n    raise 7\ntry:\n    say boom()\nexcept e:\n    say e + 1"
check_runner("diff_try_fn", runner_run_source(diff_try_fn_source))
let diff_try_nested_source = "try:\n    try:\n        raise 1\n    except e:\n        raise e + 1\nexcept e:\n    say e"
check_runner("diff_try_nested", runner_run_source(diff_try_nested_source))
let diff_raise_source = "raise \"x\""
check_runner("diff_raise_uncaught", runner_run_source(diff_raise_source))
let f2_while_break_source = "let i = 0\nwhile i < 10:\n    i = i + 1\n    break\nsay i"
check_runner("f2_while_break", runner_run_source(f2_while_break_source))
let f2_while_continue_source = "let i = 0\nlet total = 0\nwhile i < 5:\n    i = i + 1\n    if i == 3:\n        continue\n    total = total + i\nsay total"
check_runner("f2_while_continue", runner_run_source(f2_while_continue_source))
let f2_for_break_source = "let total = 0\nfor x in [10, 20, 30]:\n    total = total + x\n    break\nsay total"
check_runner("f2_for_break", runner_run_source(f2_for_break_source))
let f2_for_continue_source = "let total = 0\nfor x in [1, 2, 3, 4]:\n    if x == 2:\n        continue\n    total = total + x\nsay total"
check_runner("f2_for_continue", runner_run_source(f2_for_continue_source))
let f2_nested_break_source = "let total = 0\nfor x in [1, 2, 3]:\n    for y in [10, 20, 30]:\n        if y == 20:\n            break\n        total = total + x + y\nsay total"
check_runner("f2_nested_break_inner", runner_run_source(f2_nested_break_source))
let f2_break_if_source = "let i = 0\nwhile i < 10:\n    i = i + 1\n    if i == 3:\n        break\n    say i\nsay 99"
check_runner("f2_break_if_while", runner_run_source(f2_break_if_source))
let f2_fn_loop_source = "fn count_until(n):\n    let i = 0\n    while true:\n        i = i + 1\n        if i >= n:\n            break\n    return i\nsay count_until(4)"
check_runner("f2_break_in_fn_loop", runner_run_source(f2_fn_loop_source))
let f2_continue_try_source = "let i = 0\nwhile i < 3:\n    i = i + 1\n    try:\n        continue\n    except e:\n        say 99\n    say 50\nraise 5"
check_runner("f2_continue_try_handler_popped", runner_run_source(f2_continue_try_source))
let f2_outside_loop_source = "break\ncontinue\nsay 7"
check_runner("f2_break_continue_outside_loop", runner_run_source(f2_outside_loop_source))
check_runner("f3_field_read_unknown_receiver", runner_run_source("say p.x"))
let f3_field_store_source = "p.x = 5\nsay 1"
check_runner("f3_field_store_unknown_receiver", runner_run_source(f3_field_store_source))
let f3_nested_read_source = "let p = {\"x\": 1}\nsay p.y.z"
check_runner("f3_nested_field_read_non_object", runner_run_source(f3_nested_read_source))
let f3_nested_store_source = "let p = {\"x\": 1}\np.y.z = 5\nsay 1"
check_runner("f3_nested_field_store_non_object", runner_run_source(f3_nested_store_source))
check_runner("f3_method_call_unknown_receiver", runner_run_source("say p.m(2)"))
let f3_method_map_source = "let p = {\"x\": 1}\nsay p.m(2)"
check_runner("f3_method_call_map_receiver", runner_run_source(f3_method_map_source))
check_runner("f3_field_read_call_receiver", runner_run_source("say make().x"))
check_runner("f3_method_call_expr_receiver", runner_run_source("say make().m(1)"))
check_runner("f3_method_then_field_unknown_receiver", runner_run_source("say p.m(1).x"))
let f3_field_read_map_source = "let p = {\"x\": 1}\nsay p.x"
check_runner("f3_field_read_map_receiver", runner_run_source(f3_field_read_map_source))
let f3_field_store_map_source = "let p = {\"x\": 1}\np.x = 5\nsay 1"
check_runner("f3_field_store_map_receiver", runner_run_source(f3_field_store_map_source))
check_runner("f3_number_dot_unchanged", runner_run_source("say 1.5"))
let f4_point_source = "class Point:\n    fn init(self, x, y):\n        self.x = x\n        self.y = y\n    fn sum(self):\n        return self.x + self.y\n"
let f4_construct_source = f4_point_source + "let p = Point(3, 4)\nsay p.x\nsay p.y"
let f4_diag_construct_only_source = f4_point_source + "let p = Point(3, 4)"
let f4_diag_read_x_source = f4_point_source + "let p = Point(3, 4)\nsay p.x"
say "f4_diag_stage:compile"
let f4_diag_program = seed_compile_program(f4_construct_source)
let f4_diag_ops = []
for f4_diag_instr in f4_diag_program:
    f4_diag_ops = append(f4_diag_ops, f4_diag_instr["op"])
say "f4_diag_program:" + str(len(f4_diag_program)) + ":" + json(f4_diag_ops)
say "f4_diag_stage:vm_compiled"
let f4_diag_state = vm_run(f4_diag_program)
if f4_diag_state["error"] == none:
    say "f4_diag_vm_compiled:" + json(f4_diag_state["output"]) + ":ok"
else:
    say "f4_diag_vm_compiled:" + json(f4_diag_state["output"]) + ":error:" + f4_diag_state["error"]
say "f4_diag_stage:vm_handbuilt"
check("f4_diag_vm_handbuilt", [{"base": none, "end": 14, "name": "Point", "op": "class_def", "parents": []}, {"end": 8, "entry": 2, "name": "__init__", "op": "function_def", "owner": "Point", "params": ["self", "x", "y"]}, {"name": "x", "op": "load"}, {"field": "x", "op": "field_store", "receiver": "self"}, {"name": "y", "op": "load"}, {"field": "y", "op": "field_store", "receiver": "self"}, {"name": "self", "op": "load"}, {"op": "return_value"}, {"end": 14, "entry": 9, "name": "sum", "op": "function_def", "owner": "Point", "params": ["self"]}, {"field": "x", "op": "field_load", "receiver": "self"}, {"field": "y", "op": "field_load", "receiver": "self"}, {"op": "add"}, {"op": "return_value"}, {"op": "return_none"}, {"op": "const", "value": 3}, {"op": "const", "value": 4}, {"argc": 2, "name": "Point", "op": "call"}, {"name": "p", "op": "store"}, {"field": "x", "op": "field_load", "receiver": "p"}, {"op": "print"}, {"field": "y", "op": "field_load", "receiver": "p"}, {"op": "print"}, {"op": "halt"}])
say "f4_diag_stage:runner_class_only"
check_runner("f4_diag_class_only", runner_run_source(f4_point_source))
say "f4_diag_stage:runner_construct_only"
check_runner("f4_diag_construct_only", runner_run_source(f4_diag_construct_only_source))
say "f4_diag_stage:runner_read_x"
check_runner("f4_diag_construct_read_x", runner_run_source(f4_diag_read_x_source))
say "f4_diag_stage:runner_full"
check_runner("f4_construct_field_read", runner_run_source(f4_construct_source))
let f4_field_write_source = f4_point_source + "let p = Point(3, 4)\np.x = 9\nsay p.x + p.y"
check_runner("f4_field_write", runner_run_source(f4_field_write_source))
let f4_method_self_source = f4_point_source + "let p = Point(3, 4)\nsay p.sum()"
check_runner("f4_method_self", runner_run_source(f4_method_self_source))
let f4_auto_self_source = "class Point:\n    fn init(self, x, y):\n        self.x = x\n        self.y = y\n    fn add_x(n):\n        return self.x + n\nlet p = Point(3, 4)\nsay p.add_x(10)"
check_runner("f4_method_auto_self", runner_run_source(f4_auto_self_source))
let f4_two_instances_source = f4_point_source + "let p = Point(1, 2)\nlet q = Point(10, 20)\np.x = 99\nsay p.x\nsay q.x\nsay q.sum()"
check_runner("f4_two_instances", runner_run_source(f4_two_instances_source))
let f4_new_source = f4_point_source + "let p = new(\"Point\", 5, 6)\nsay p.sum()"
check_runner("f4_new_constructor", runner_run_source(f4_new_source))
let f4_field_defaults_source = "class Box:\n    let value = 7\n    fn get(self):\n        return self.value\nlet b = new(\"Box\")\nsay b.value\nsay b.get()"
check_runner("f4_field_defaults", runner_run_source(f4_field_defaults_source))
let f4_no_init_source = "class Empty:\n    fn ping(self):\n        return 42\nlet e = Empty()\nsay e.ping()"
check_runner("f4_no_init_zero_arg", runner_run_source(f4_no_init_source))
let f4_arity_source = f4_point_source + "let p = Point(1)\nsay p.x"
check_runner("f4_init_arity_error", runner_run_source(f4_arity_source))
let f4_unknown_class_source = "say Nope(1)"
check_runner("f4_unknown_class", runner_run_source(f4_unknown_class_source))
let f4_inheritance_source = f4_point_source + "class Point3 extends Point:\n    fn init(self, x, y, z):\n        super.init(x, y)\n        self.z = z\n    fn total(self):\n        return self.sum() + self.z\nlet p = Point3(1, 2, 3)\nsay p.total()\nsay p.x"
check_runner("f4_inheritance_super_init", runner_run_source(f4_inheritance_source))
let f4_mutating_source = "class Counter:\n    fn init(self, n):\n        self.n = n\n    fn bump(self):\n        self.n = self.n + 1\n        return self\nlet c = Counter(1)\nc.bump()\nsay c.n\nc = c.bump()\nsay c.n"
check_runner("f4_mutating_method_value_semantics", runner_run_source(f4_mutating_source))
let f4_self_binding_source = f4_point_source + "let p = Point(3, 4)\nsay self.x"
check_runner("f4_constructor_self_binding", runner_run_source(f4_self_binding_source))
check_runner("f4_empty_class_eof", runner_run_source("class Empty:"))
let f4_method_eof_source = "class Empty:\n    fn ping(self):"
check_runner("f4_method_header_eof", runner_run_source(f4_method_eof_source))
let f5_import_source = "import \"no_such_module.zp\"\nsay 1"
check("f5_import_no_file_load", seed_compile_program(f5_import_source))
let f5_import_semicolon_source = "import \"alpha.zp\";\nsay 2"
check("f5_import_semicolon", seed_compile_program(f5_import_semicolon_source))
let f5_import_binds_source = "import \"lib.zp\"\nsay greet"
check("f5_import_binds_no_names", seed_compile_program(f5_import_binds_source))
let f5_export_let_source = "export let answer = 40 + 2\nsay answer"
check("f5_export_let", seed_compile_program(f5_export_let_source))
let f5_export_fn_source = "export fn triple(x):\n    return x * 3\nsay triple(14)"
check("f5_export_fn", seed_compile_program(f5_export_fn_source))
let f5_import_export_source = "import \"alpha.zp\"\nexport let answer = 42\nsay answer"
check("f5_import_then_export_let", seed_compile_program(f5_import_export_source))
let f5_nested_import_source = "fn seven():\n    import \"no_such_module.zp\"\n    return 7\nsay seven()"
check_runner("f5_nested_import_no_load", runner_run_source(f5_nested_import_source))
let f5_counter_source = "fn make_counter():\n    let count = 0\n    fn next():\n        count = count + 1\n        return count\n    return next\nlet counter = make_counter()\nsay counter()\nsay counter()"
check_runner("f5_closure_counter", runner_run_source(f5_counter_source))
let f5_two_counters_source = "fn make_counter():\n    let count = 0\n    fn next():\n        count = count + 1\n        return count\n    return next\nlet first = make_counter()\nlet second = make_counter()\nsay first()\nsay first()\nsay second()"
check_runner("f5_closure_two_counters", runner_run_source(f5_two_counters_source))
let f5_adder_source = "fn make_adder(n):\n    fn add(x):\n        return x + n\n    return add\nlet add_five = make_adder(5)\nsay add_five(37)"
check_runner("f5_closure_capture_param", runner_run_source(f5_adder_source))
let f5_direct_call_source = "fn outer():\n    let base = 40\n    fn plus_two():\n        return base + 2\n    return plus_two()\nsay outer()"
check_runner("f5_closure_direct_call", runner_run_source(f5_direct_call_source))
let f5_snapshot_source = "fn make_reader():\n    let value = 1\n    fn read():\n        return value\n    value = 2\n    return read\nlet read = make_reader()\nsay read()"
check_runner("f5_closure_capture_snapshot", runner_run_source(f5_snapshot_source))
let f5_no_return_source = "fn outer():\n    fn noop():\n        let x = 1\n    noop()\n    return 7\nsay outer()"
check_runner("f5_closure_no_return", runner_run_source(f5_no_return_source))
let f5_transitive_source = "fn outer():\n    let base = 40\n    fn middle():\n        fn inner():\n            return base + 2\n        return inner\n    let f = middle()\n    return f()\nsay outer()"
check_runner("f5_closure_transitive_capture", runner_run_source(f5_transitive_source))
let f5_break_source = "fn outer():\n    let total = 0\n    for x in [1, 2, 3]:\n        fn add_x():\n            break\n            return x\n        total = total + add_x()\n    return total\nsay outer()"
check_runner("f5_closure_break_not_outer_loop", runner_run_source(f5_break_source))
let f5_recursion_source = "fn make_fact():\n    fn inner(n):\n        if n <= 1:\n            return 1\n        return n * inner(n - 1)\n    return inner\nlet fact = make_fact()\nsay fact(3)"
check_runner("f5_closure_recursion_unsupported", runner_run_source(f5_recursion_source))
let builtin_string_source = "say starts_with(\"zepa.zp\", \"zepa\")\nsay ends_with(\"zepa.zp\", \".zp\")\nsay substring(\"hello\", 1, 4)\nsay char_at(\"hello\", 1)\nsay trim(\"  hi  \")\nsay split(\"a,b,c\", \",\")\nsay replace(\"a/b\", \"/\", \"-\")"
check_runner("builtin_string_ops", runner_run_source(builtin_string_source))
let builtin_len_contains_source = "say len(\"hello\")\nsay contains(\"hello\", \"ell\")\nsay contains([1, 2], 2)\nsay len([1, 2, 3])"
check_runner("builtin_len_contains", runner_run_source(builtin_len_contains_source))
let none_literal_source = "let x = none\nsay x == none\nsay x != 1\nsay true\nsay false"
check_runner("none_literal", runner_run_source(none_literal_source))
let builtin_list_source = "say sort([\"b\", \"a\", \"c\"])\nsay sort([3, 1, 2])\nsay range(0, 3)\nsay range(2)"
check_runner("builtin_sort_range", runner_run_source(builtin_list_source))
let builtin_json_source = "say from_json(\"[1, 2]\")[1]\nsay from_json(\"42\") + 1\nsay type([1])\nsay type(\"x\")\nsay type(3)"
check_runner("builtin_from_json_type", runner_run_source(builtin_json_source))
let builtin_text_file_source = "write_text(\".zepa-vm-coverage-builtin.txt\", \"hi\")\nsay read_text(\".zepa-vm-coverage-builtin.txt\")"
check_runner("builtin_read_write_text", runner_run_source(builtin_text_file_source))
let loop_break_continue_source = "let i = 0\nlet total = 0\nwhile true:\n    i = i + 1\n    if i == 2:\n        continue\n    if i >= 4:\n        break\n    total = total + i\nsay total\nfor x in [1, 2, 3, 4]:\n    if x == 2:\n        continue\n    if x == 4:\n        break\n    total = total + x\nsay total"
check_runner("loop_break_continue", runner_run_source(loop_break_continue_source))
let string_escape_source = "say \"x\\\"y\"\nsay len(\"a\\tb\")\nfn id(v):\n    return v\nsay id(not false)\nsay id(true and false)\nsay json(\"7\")\nsay json(7)"
check_runner("string_escape_json", runner_run_source(string_escape_source))
let fmt_json_source = "let m = {\"alpha\": 30, \"beta\": 20}\nsay str(m)\nsay json(m)\nsay str([1, \"x\"])\nsay json([1, \"x\"])"
check_runner("fmt_json_map", runner_run_source(fmt_json_source))
let json_roundtrip_source = "let v = from_json(\"{\\\"kind\\\":\\\"zepa.ast\\\",\\\"n\\\":42,\\\"ok\\\":true,\\\"x\\\":null,\\\"items\\\":[\\\"a\\\",1]}\")\nsay json(v)\nsay type(v[\"kind\"])\nsay type(v[\"n\"])\nsay json(from_json(json(v)))"
check_runner("json_roundtrip", runner_run_source(json_roundtrip_source))
let conditional_source = "fn pick(n):\n    return if n > 0 then \"pos\" else \"neg\"\nsay pick(1)\nsay pick(0 - 1)\nsay if true then 1 else 2\nsay if false then 1 else if true then 2 else 3"
check_runner("conditional_expr", runner_run_source(conditional_source))
check_seed("seed_bare_file", seed_dispatch([".zepa-runner-entry-main.zp"]))
say seed_entry_ownership()["status"]
EOF

rm -f .zepa-seed-missing.zp .zepa-vm-coverage-roundtrip.txt .zepa-vm-coverage-missing.txt .zepa-runner-entry-missing.zp .zepa-runner-no-such.zp
printf 'say 6 * 7\n' > .zepa-runner-entry-main.zp
printf 'export let base_value = 5\nexport fn triple(x):\n    return x * 3\n' > .zepa-runner-lib.zp
printf 'import ".zepa-runner-lib.zp"\nsay triple(base_value + 9)\n' > .zepa-runner-main2.zp
printf 'import ".zepa-runner-cycle-b.zp"\nsay "a"\n' > .zepa-runner-cycle-a.zp
printf 'import ".zepa-runner-cycle-a.zp"\nsay "b"\n' > .zepa-runner-cycle-b.zp
printf 'say "lib"\nexport fn seven():\n    return 7\n' > .zepa-runner-lib2.zp
printf 'import ".zepa-runner-lib2.zp"\nimport ".zepa-runner-lib2.zp"\nsay seven()\n' > .zepa-runner-main3.zp
printf 'say argc()\n' > .zepa-runner-argv-main.zp
"$ZEPA_BIN" "$TEST_FILE" > "$OUTPUT" || { cat "$OUTPUT" >&2; exit 1; }

cat > "${OUTPUT}.expected" <<'EOF'
list_concat:[[1,2,3]]:ok
list_set:[[1,9,3]]:ok
list_set_map:[8]:ok
map_get:[1,true]:ok
map_set:[["a","b"],[1,2]]:ok
map_set_pair_seed_make_map:[["x","y"],[5,6]]:ok
map_has_key:[true,false]:ok
map_keys_order:[["b","a"]]:ok
map_values_order:[[2,1]]:ok
list_len:[3,4,2]:ok
list_get:[20,7]:ok
list_append:[[1,2,3]]:ok
list_reverse:[[3,2,1],[]]:ok
list_contains:[true,false]:ok
in:[true,true,false]:ok
str_concat:["abcd"]:ok
list_set_out_of_range:[]:error:index out of range
map_get_non_map:[]:error:map_get_non_map
list_contains_text:[true,false,true]:ok
in_text:[true,false]:ok
contains_non_container:[]:error:contains_non_container
b3_dialect_regression:[5,1]:ok
option_some_unwrap:["true",42]:ok
option_none:["true","false"]:ok
option_unwrap_or:[7,9]:ok
option_unwrap_none_fails:[]:error:unwrap on none
error_new_message:["true","boom","false",""]:ok
error_unwrap_value:[11]:ok
error_unwrap_error_fails:[]:error:unwrap on error: bad
struct_ops:[["x","y"],3,true,false]:ok
struct_get_non_map_fails:[]:error:struct_get_non_map
builtin_push_reverse:[[1,2,3],[3,2,1]]:ok
builtin_len_str_equal:[5,"true","false"]:ok
builtin_error_option:["true","oops","true",8,"true"]:ok
builtin_int:["42","-7","0","0","0","0","0","9"]:ok
builtin_join:["a-b","1,2,3",""]:ok
builtin_join_non_list:[]:error:join_non_list
builtin_diagnostic:["ZEPA-E001 bad input","ZEPA-DIAG-000 no code"]:ok
async_new_await:[42,"hi","hi"]:ok
builtin_async_await:[7,[1,2]]:ok
await_non_task_fails:[]:error:await_non_task
builtin_await_non_task_fails:[]:error:await_non_task
async_across_call:[99]:ok
import_module_empty:[[],[]]:ok
import_module_reimport_snapshot:[true,7]:ok
export_import_asymmetry:[true,[]]:ok
export_without_module:[[]]:ok
import_symbol_from_map:[7,true]:ok
import_symbol_non_map_fails:[]:error:import_symbol_non_map
builtin_file_roundtrip:["false","true","true","zepa-vm-a34"]:ok
builtin_read_file_missing:["true","read_file_failed"]:ok
unknown_opcode_fails_closed:[]:error:unknown_opcode:no_such_opcode
field_load_ops:[3,4,4]:ok
field_store_read:[9,7]:ok
field_store_path_nested:[5,5]:ok
method_call_dispatch:[7]:ok
runner_arith:[3]:ok:0
runner_while_sum:[55]:ok:0
runner_function:[42]:ok:0
runner_if_else:["big"]:ok:0
runner_list:[2,3]:ok:0
runner_for:[10,20]:ok:0
runner_string_concat:["zepa"]:ok:0
runner_unknown_local:[]:error:unknown_local:missing_name:1
runner_file:[42]:ok:0
runner_file_missing:[]:error:file_not_found:.zepa-runner-entry-missing.zp:1
runner_import_two_file:[42]:ok:0
runner_import_cycle:["b","a"]:ok:0
runner_import_dedupe:["lib",7]:ok:0
runner_import_missing:[]:error:import_not_found:.zepa-runner-no-such.zp:1
runner_argv_echo:[["zepa","hello","world"],3]:ok:0
runner_argv_index:["second"]:ok:0
runner_argv_default_empty:[[],0]:ok:0
runner_argv_file:[2]:ok:0
zepa_owned_runner_entry_r3
seed_help:["usage: zepa run <file> [args...] | zepa --help"]:0
seed_no_args:["usage: zepa run <file> [args...] | zepa --help"]:1
seed_unknown:["error: unknown_command:bogus","usage: zepa run <file> [args...] | zepa --help"]:1
seed_run_no_file:["error: run_requires_file","usage: zepa run <file> [args...] | zepa --help"]:1
seed_run_missing:["error: file_not_found:.zepa-seed-missing.zp"]:1
seed_run_file:["42"]:0
seed_run_argv:["2"]:0
diff_fib:[55]:ok:0
diff_map:[2]:ok:0
diff_arith:[14,20,3]:ok:0
diff_compare:[true,true,false,true]:ok:0
diff_logic:[true,true]:ok:0
diff_string:[4,"abc"]:ok:0
diff_list_assign:[[1,9,3],4]:ok:0
diff_list_alias:[[1,9,3]]:ok:0
diff_map_assign:[5]:ok:0
diff_nested_loop:[90]:ok:0
diff_factorial:[120]:ok:0
diff_branch:["two"]:ok:0
diff_map_sum:[3]:ok:0
diff_string_compare:[true,true]:ok:0
diff_countdown:[3,2,1]:ok:0
diff_seed_argv:["3"]:0
diff_try_raise:["boom"]:ok:0
diff_try_ok:[1,3]:ok:0
diff_try_fn:[8]:ok:0
diff_try_nested:[2]:ok:0
diff_raise_uncaught:[]:error:raised:1
f2_while_break:[1]:ok:0
f2_while_continue:[12]:ok:0
f2_for_break:[10]:ok:0
f2_for_continue:[8]:ok:0
f2_nested_break_inner:[36]:ok:0
f2_break_if_while:[1,2,99]:ok:0
f2_break_in_fn_loop:[4]:ok:0
f2_continue_try_handler_popped:[]:error:raised:1
f2_break_continue_outside_loop:[7]:ok:0
f3_field_read_unknown_receiver:[]:error:unknown_local:p:1
f3_field_store_unknown_receiver:[]:error:unknown_local:p:1
f3_nested_field_read_non_object:[]:error:not_object:1
f3_nested_field_store_non_object:[]:error:not_object:1
f3_method_call_unknown_receiver:[]:error:unknown_local:p:1
f3_method_call_map_receiver:[]:error:unknown_call:m:1
f3_field_read_call_receiver:[]:error:unknown_call:make:1
f3_method_call_expr_receiver:[]:error:unknown_call:make:1
f3_method_then_field_unknown_receiver:[]:error:unknown_local:p:1
f3_field_read_map_receiver:[]:error:not_object:1
f3_field_store_map_receiver:[]:error:not_object:1
f3_number_dot_unchanged:[1]:ok:0
f4_diag_stage:compile
f4_diag_program:23:["class_def","function_def","load","field_store","load","field_store","load","return_value","function_def","field_load","field_load","add","return_value","return_none","const","const","call","store","field_load","print","field_load","print","halt"]
f4_diag_stage:vm_compiled
f4_diag_vm_compiled:[3,4]:ok
f4_diag_stage:vm_handbuilt
f4_diag_vm_handbuilt:[3,4]:ok
f4_diag_stage:runner_class_only
f4_diag_class_only:[]:ok:0
f4_diag_stage:runner_construct_only
f4_diag_construct_only:[]:ok:0
f4_diag_stage:runner_read_x
f4_diag_construct_read_x:[3]:ok:0
f4_diag_stage:runner_full
f4_construct_field_read:[3,4]:ok:0
f4_field_write:[13]:ok:0
f4_method_self:[7]:ok:0
f4_method_auto_self:[13]:ok:0
f4_two_instances:[99,10,30]:ok:0
f4_new_constructor:[11]:ok:0
f4_field_defaults:[7,7]:ok:0
f4_no_init_zero_arg:[42]:ok:0
f4_init_arity_error:[]:error:arity_error:__init__:1
f4_unknown_class:[]:error:unknown_call:Nope:1
f4_inheritance_super_init:[6,1]:ok:0
f4_mutating_method_value_semantics:[1,2]:ok:0
f4_constructor_self_binding:[3]:ok:0
f4_empty_class_eof:[]:ok:0
f4_method_header_eof:[]:ok:0
f5_import_no_file_load:[1]:ok
f5_import_semicolon:[2]:ok
f5_import_binds_no_names:[]:error:unknown_local:greet
f5_export_let:[42]:ok
f5_export_fn:[42]:ok
f5_import_then_export_let:[42]:ok
f5_nested_import_no_load:[7]:ok:0
f5_closure_counter:[1,2]:ok:0
f5_closure_two_counters:[1,2,1]:ok:0
f5_closure_capture_param:[42]:ok:0
f5_closure_direct_call:[42]:ok:0
f5_closure_capture_snapshot:[1]:ok:0
f5_closure_no_return:[7]:ok:0
f5_closure_transitive_capture:[42]:ok:0
f5_closure_break_not_outer_loop:[6]:ok:0
f5_closure_recursion_unsupported:[]:error:unknown_call:inner:1
builtin_string_ops:[true,true,"ell","e","hi",["a","b","c"],"a-b"]:ok:0
builtin_len_contains:[5,true,true,3]:ok:0
none_literal:[true,true,true,false]:ok:0
builtin_sort_range:[["a","b","c"],[1,2,3],[0,1,2],[0,1]]:ok:0
builtin_from_json_type:[2,43,"list","text","number"]:ok:0
builtin_read_write_text:["hi"]:ok:0
loop_break_continue:[4,8]:ok:0
string_escape_json:["x\"y",3,true,false,"\"7\"","7"]:ok:0
fmt_json_map:["{alpha: 30, beta: 20}","{\"alpha\":30,\"beta\":20}","[1, x]","[1,\"x\"]"]:ok:0
json_roundtrip:["{\"items\":[\"a\",1],\"kind\":\"zepa.ast\",\"n\":42,\"ok\":true,\"x\":null}","text","number","{\"items\":[\"a\",1],\"kind\":\"zepa.ast\",\"n\":42,\"ok\":true,\"x\":null}"]:ok:0
conditional_expr:["pos","neg",1,2]:ok:0
seed_bare_file:["42"]:0
zepa_owned_seed_entry_s1
EOF

if ! cmp "$OUTPUT" "${OUTPUT}.expected"; then
    echo "VM opcode coverage output diff (expected vs actual):" >&2
    diff -u "${OUTPUT}.expected" "$OUTPUT" >&2 || true
    fail "VM opcode coverage output changed"
fi
echo "PASS: Zepa VM executes the 66 seed-dialect opcodes on 54 fixtures + runner r3 on 18 fixtures + seed s1 on 7 fixtures + differential s2 on 16 fixtures + seed s3 evidence wiring structure + frontend f1 try/except/raise on 5 fixtures + seed bare-file + frontend f2 break/continue on 9 fixtures + frontend f3 field access/method call on 10 fixtures + frontend f4 class/constructor on 15 fixtures + f4 diagnostic stage probes + frontend f5 import/export/closure on 16 fixtures + evidence string/list/json/file builtins on 4 fixtures"
echo "Zepa VM opcode coverage verification passed"
