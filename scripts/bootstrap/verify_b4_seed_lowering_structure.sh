#!/usr/bin/env bash
# Verify the Zap-owned seed-frontend lowering slice.
#
# Static part: the module must exist, export the statement parser, the
# lowering entry points and its ownership record, keep the explicit bounded
# slice status, name the Python reference owner, import exactly the slice-1
# tokenizer and the slice-2 expression parser, and stay free of Rust
# toolchain references. It must not import the C backend: lowering
# produces the bytecode the backend consumes, so depending on it would
# invert the layering. Dynamic part: run the parser + lowering under a
# verified Zap seed over the differential fixtures and compare its JSON
# output byte-for-byte with the values computed from the Python reference
# (`host/zap-bootstrap/compile.py` `_parse_stmt` / `_lower` /
# `compile_program`). Two fixtures additionally feed the lowered programs
# into `bootstrap/b4/c_backend.zp` `c_backend_validate_bytecode`, proving
# the emitted instructions are in the backend's accepted opcode set.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

fail() { echo "B4 seed lowering structure failed: $*" >&2; exit 1; }

MODULE="bootstrap/b4/seed_lowering.zp"
[[ -f "$MODULE" ]] || fail "missing $MODULE"

for required in \
    'export fn seed_parse_stmt(' \
    'export fn seed_parse_block(' \
    'export fn seed_lower_stmt(' \
    'export fn seed_compile_expr(' \
    'export fn seed_compile_program(' \
    'export fn seed_lowering_ownership(' \
    '"status": "zap_owned_seed_lowering_slice"' \
    '"reference_owner": "python_compile"' \
    'import "bootstrap/b4/seed_frontend.zp"' \
    'import "bootstrap/b4/seed_parser.zp"'; do
    if ! grep -Fq "$required" "$MODULE"; then
        echo "FAIL: seed lowering missing required ownership slice: $required" >&2
        exit 1
    fi
done

if [ "$(grep -c '^import "' "$MODULE")" -ne 2 ]; then
    fail "seed lowering must import exactly two modules (the slice-1 tokenizer and the slice-2 expression parser)"
fi
if grep -Fq 'import "bootstrap/b4/c_backend.zp"' "$MODULE"; then
    fail "seed lowering must not import the C backend (lowering produces the bytecode the backend consumes)"
fi
if grep -n -E '\b(cargo|rustc|rustup)\b' "$MODULE"; then
    fail "seed lowering contains a forbidden Rust/native fallback"
fi

echo "PASS: Zap seed frontend lowering structure present"

ZAP_BIN="${ZAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zap}}"
if [ ! -x "$ZAP_BIN" ] && [ -x "$ZAP_BIN.exe" ]; then
    ZAP_BIN="$ZAP_BIN.exe"
fi
if [ ! -x "$ZAP_BIN" ]; then
    echo "SKIP: No Zap binary available for lowering differential test"
    exit 0
fi

TEST_FILE=$(mktemp ".zap-seed-lowering.XXXXXX.zp")
OUTPUT=$(mktemp)
trap 'rm -f "$TEST_FILE" "$OUTPUT" "${OUTPUT}.expected"' EXIT

cat > "$TEST_FILE" <<'EOF'
import "bootstrap/b4/seed_frontend.zp"
import "bootstrap/b4/seed_parser.zp"
import "bootstrap/b4/seed_lowering.zp"
import "bootstrap/b4/c_backend.zp"
say seed_lowering_ownership()["status"]
say json(seed_parse_block(seed_split_lines("let x = 5\nsay x"), 0, 0))
say json(seed_parse_block(seed_split_lines("if x > 1:\n    say 9\nsay 8"), 0, 0))
say json(seed_compile_program("let x = 5"))
say json(seed_compile_program("x = 7"))
say json(seed_compile_program("say 42"))
say json(seed_compile_program("let x = 3\nsay x + 1"))
say json(seed_compile_program("add(2, 3)"))
say json(seed_compile_program("fn add(a, b):\n    return a + b"))
say json(seed_compile_program("if x > 1:\n    say 9"))
say json(seed_compile_program("if x > 1:\n    say 9\nelse:\n    say 8"))
say json(seed_compile_program("while x < 3:\n    say x"))
say json(seed_compile_program("for v in xs:\n    say v"))
say json(seed_compile_program("xs[0] = 5"))
say json(seed_compile_program("say a and b"))
say json(seed_compile_program("let xs = [1, 2]"))
say json(seed_compile_program("say not x"))
say json(seed_compile_program("say len(xs)"))
say json(seed_lower_stmt({"kind": "class", "name": "Foo"}, 0))
say json(seed_compile_expr({"kind": "unknown"}, 0))
say json(seed_compile_program("fn add(a, b):\n    return a + b\nlet x = add(2, 3)\nsay x\nlet i = 0\nlet total = 0\nwhile i < 5:\n    total = total + i\n    i = i + 1\nsay total"))
say json(c_backend_validate_bytecode(seed_compile_program("fn add(a, b):\n    return a + b\nlet x = add(2, 3)\nsay x\nlet i = 0\nlet total = 0\nwhile i < 5:\n    total = total + i\n    i = i + 1\nsay total"))["status"])
say json(c_backend_validate_bytecode(seed_compile_program("for v in xs:\n    say v"))["status"])
EOF

"$ZAP_BIN" "$TEST_FILE" > "$OUTPUT"

cat > "${OUTPUT}.expected" <<'EOF'
zap_owned_seed_lowering_slice
{"idx":2,"stmts":[{"expr":{"kind":"num","value":5},"kind":"let","name":"x"},{"expr":{"kind":"var","name":"x"},"kind":"say"}]}
{"idx":3,"stmts":[{"cond":{"kind":"binop","left":{"kind":"var","name":"x"},"op":">","right":{"kind":"num","value":1}},"else":null,"kind":"if","then":[{"expr":{"kind":"num","value":9},"kind":"say"}]},{"expr":{"kind":"num","value":8},"kind":"say"}]}
[{"op":"const","value":5},{"name":"x","op":"store"},{"op":"halt"}]
[{"op":"const","value":7},{"name":"x","op":"store"},{"op":"halt"}]
[{"op":"const","value":42},{"op":"print"},{"op":"halt"}]
[{"op":"const","value":3},{"name":"x","op":"store"},{"name":"x","op":"load"},{"op":"const","value":1},{"op":"add"},{"op":"print"},{"op":"halt"}]
[{"op":"const","value":2},{"op":"const","value":3},{"argc":2,"name":"add","op":"call"},{"op":"pop"},{"op":"halt"}]
[{"end":5,"entry":1,"name":"add","op":"function_def","params":["a","b"]},{"name":"a","op":"load"},{"name":"b","op":"load"},{"op":"add"},{"op":"return_value"},{"op":"halt"}]
[{"name":"x","op":"load"},{"op":"const","value":1},{"op":"greater"},{"op":"jump_if_false","target":6},{"op":"const","value":9},{"op":"print"},{"op":"halt"}]
[{"name":"x","op":"load"},{"op":"const","value":1},{"op":"greater"},{"op":"jump_if_false","target":7},{"op":"const","value":9},{"op":"print"},{"op":"jump","target":9},{"op":"const","value":8},{"op":"print"},{"op":"halt"}]
[{"name":"x","op":"load"},{"op":"const","value":3},{"op":"less"},{"op":"jump_if_false","target":7},{"name":"x","op":"load"},{"op":"print"},{"op":"jump","target":0},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":22},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":7},{"op":"halt"}]
[{"name":"xs","op":"load"},{"op":"const","value":0},{"op":"const","value":5},{"op":"list_set"},{"op":"pop"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"print"},{"op":"halt"}]
[{"op":"const","value":1},{"op":"const","value":2},{"count":2,"op":"make_list"},{"name":"xs","op":"store"},{"op":"halt"}]
[{"name":"x","op":"load"},{"op":"not"},{"op":"print"},{"op":"halt"}]
[{"name":"xs","op":"load"},{"op":"list_len"},{"op":"print"},{"op":"halt"}]
[]
[]
[{"end":5,"entry":1,"name":"add","op":"function_def","params":["a","b"]},{"name":"a","op":"load"},{"name":"b","op":"load"},{"op":"add"},{"op":"return_value"},{"op":"const","value":2},{"op":"const","value":3},{"argc":2,"name":"add","op":"call"},{"name":"x","op":"store"},{"name":"x","op":"load"},{"op":"print"},{"op":"const","value":0},{"name":"i","op":"store"},{"op":"const","value":0},{"name":"total","op":"store"},{"name":"i","op":"load"},{"op":"const","value":5},{"op":"less"},{"op":"jump_if_false","target":28},{"name":"total","op":"load"},{"name":"i","op":"load"},{"op":"add"},{"name":"total","op":"store"},{"name":"i","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"i","op":"store"},{"op":"jump","target":15},{"name":"total","op":"load"},{"op":"print"},{"op":"halt"}]
"validated"
"validated"
EOF

cmp "$OUTPUT" "${OUTPUT}.expected" || fail "seed frontend lowering output changed"
echo "PASS: Zap seed frontend lowering matches the Python reference on 23 fixtures"
echo "Zap-owned seed frontend lowering structure verification passed"
