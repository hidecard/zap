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
# Slice 4 adds 26 fixtures (or + nested and/or short-circuiting, map
# literals and map builtins, chained/expression indexes, set_index with
# expression index/value, return_none and bare-return fall-through,
# comment/blank-line/CRLF handling, multi-function programs, and two
# more c_backend_validate_bytecode fixtures), bringing the total to 49.
# Slice 5 adds 25 fixtures (BOM stripping, `not` / unary minus as
# and/or operands, `in` inside or/and operands and as an if condition,
# short-circuit if/while conditions, a short-circuit say inside a for
# body, nested if/while blocks, and one more
# c_backend_validate_bytecode fixture), bringing the total to 74. The
# BOM in the fixture strings below is a raw U+FEFF character, not an
# escape: the Zap lexer has no \u escape (an unknown escape pushes the
# letter literally), so "\ufeff" would mean the five characters ufeff.
# The raw character survives the heredoc byte-for-byte, and char_at /
# substring / len are Unicode-scalar based in the native runtime, so
# the strip is exact. Parenthesised and/or is deliberately not
# covered: both the reference and the slice-2 parser parse only a
# comparison inside parens. Slice 6 adds 19 fixtures (3-level nested
# blocks with else arms under short-circuit conditions, an if/else
# nested inside an else arm, a return in each arm of an if/else inside
# a function, a short-circuit let inside an if body, and `for` over a
# short-circuit iterable -- or/and/or-or chains, `in` and `not` as the
# iterable, a short-circuit body and an if/else body under a
# short-circuit iterable, and for-over-or inside a short-circuit while
# / for-over-and inside an if-or -- plus two more
# c_backend_validate_bytecode fixtures), bringing the total to 93. No
# new module code was needed: the slice-3 paths already implement
# every slice-6 behaviour, including the for-head (the iterable is
# compiled at base, then the usual __for_iter_/__for_idx_/__for_len_
# stores), so the slice pins them with fixtures plus a header note.
# Slice 7 adds 20 fixtures (a `for` over a short-circuit iterable
# inside a function body -- the fn base shift on top of the for-head
# shift, temp __zap_short_1 in the head; a short-circuit `while`
# condition with a `for` body; nested `for` loops, including a
# 3-level nest and an inner `for` over an or-iterable; and `let`/`say`
# with and/or inside 3-level nested blocks -- plus two more
# c_backend_validate_bytecode fixtures), bringing the total to 113. No
# new module code was needed: the slice-3 paths already implement
# every slice-7 behaviour, so the slice pins them with fixtures plus
# a header note.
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
    'export fn seed_strip_bom(' \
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
say json(seed_compile_program("say a or b"))
say json(seed_compile_program("say a or b or c"))
say json(seed_compile_program("say a and b or c"))
say json(seed_compile_program("say a or b and c"))
say json(seed_compile_program("say a and b or c and d"))
say json(seed_compile_program("say a and b and c"))
say json(seed_compile_program("say a or b == c"))
say json(seed_compile_program("let m = {\"a\": 1, \"b\": 2}"))
say json(seed_compile_program("let m = {}"))
say json(seed_compile_program("say map_get(m, \"a\")"))
say json(seed_compile_program("map_set(m, \"a\", 9)"))
say json(seed_compile_program("say keys(m)"))
say json(seed_compile_program("say has_key(m, \"a\")"))
say json(seed_compile_program("say xs[0][1]"))
say json(seed_compile_program("say xs[i + 1]"))
say json(seed_compile_program("xs[i + 1] = y * 2"))
say json(seed_compile_program("xs[0] = a and b"))
say json(seed_lower_stmt({"kind": "return", "expr": none}, 0))
say json(seed_compile_program("fn f():\n    return"))
say json(seed_compile_program("return"))
say json(seed_compile_program("# hi\r\n\r\nlet x = 5\r\n\r\n# note\r\nsay x\r\n"))
say json(seed_compile_program("# only\n\n   \n# again\n"))
say json(seed_parse_block(seed_split_lines("# c\r\n\r\nlet x = 5\r\nsay x"), 0, 0))
say json(seed_compile_program("fn add(a, b):\n    return a + b\nfn double(x):\n    return add(x, x)\nlet y = double(4)\nsay y"))
say json(c_backend_validate_bytecode(seed_compile_program("fn add(a, b):\n    return a + b\nfn double(x):\n    return add(x, x)\nlet y = double(4)\nsay y"))["status"])
say json(c_backend_validate_bytecode(seed_compile_program("say a or b"))["status"])
say seed_strip_bom("﻿abc")
say seed_strip_bom("abc")
say json(seed_compile_program("﻿let x = 5\nsay x"))
say json(seed_compile_program("﻿# hi\r\n\r\nlet x = 5\r\nsay x"))
say json(seed_compile_program("﻿"))
say json(seed_compile_program("say not a and b"))
say json(seed_compile_program("say not a or b"))
say json(seed_compile_program("say a and not b"))
say json(seed_compile_program("say a or not b"))
say json(seed_compile_program("say not a and not b"))
say json(seed_compile_program("say -a and b"))
say json(seed_compile_program("say a and -b"))
say json(seed_compile_program("say -a or -b"))
say json(seed_compile_program("say a in xs"))
say json(seed_compile_program("say a in xs or b in ys"))
say json(seed_compile_program("say x in xs and y in ys"))
say json(seed_compile_program("if x in xs:\n    say 1"))
say json(c_backend_validate_bytecode(seed_compile_program("say a in xs or b in ys"))["status"])
say json(seed_compile_program("if a and b:\n    say 9"))
say json(seed_compile_program("if a or b:\n    say 9\nelse:\n    say 8"))
say json(seed_compile_program("while a and b:\n    say x"))
say json(seed_compile_program("for v in xs:\n    say v and w"))
say json(seed_compile_program("while x < 3:\n    if y > 1:\n        say 9\n    say 8"))
say json(seed_compile_program("if x > 1:\n    while y < 2:\n        say 7\n    say 8"))
say json(seed_compile_program("if a and b:\n    if c or d:\n        say 1\n    say 2"))
say json(seed_compile_program("if a and b:\n    if c or d:\n        say 1\n    else:\n        say 2\n    say 3"))
say json(seed_compile_program("if a and b:\n    if c and d:\n        say 1\n    else:\n        say 2\nelse:\n    say 3"))
say json(seed_compile_program("if a or b:\n    if c and d:\n        if e or f:\n            say 1\n        say 2\n    say 3"))
say json(seed_compile_program("if a and b:\n    say 1\nelse:\n    if c or d:\n        say 2\n    else:\n        say 3"))
say json(seed_compile_program("while x < 3:\n    if a and b:\n        say 1\n    else:\n        say 2\n    say 3"))
say json(seed_compile_program("while a or b:\n    if c and d:\n        say 1\n    else:\n        say 2"))
say json(seed_compile_program("fn f(a, b):\n    if a and b:\n        return 1\n    else:\n        return 2"))
say json(seed_compile_program("if a and b:\n    let x = c or d\n    say x"))
say json(seed_compile_program("for v in xs or ys:\n    say v"))
say json(seed_compile_program("for v in xs and ys:\n    say v"))
say json(seed_compile_program("for v in xs or ys or zs:\n    say v"))
say json(seed_compile_program("for v in xs or ys:\n    say v and w"))
say json(seed_compile_program("for v in xs or ys:\n    if v > 1:\n        say v\n    else:\n        say 0"))
say json(seed_compile_program("for v in a in xs:\n    say v"))
say json(seed_compile_program("for v in not xs:\n    say v"))
say json(seed_compile_program("while a and b:\n    for v in xs or ys:\n        say v"))
say json(seed_compile_program("if a or b:\n    for v in xs and ys:\n        say v and w"))
say json(c_backend_validate_bytecode(seed_compile_program("for v in xs or ys:\n    say v"))["status"])
say json(c_backend_validate_bytecode(seed_compile_program("if a and b:\n    if c and d:\n        say 1\n    else:\n        say 2\nelse:\n    say 3"))["status"])
say json(seed_compile_program("fn f(xs, ys):\n    for v in xs or ys:\n        say v"))
say json(seed_compile_program("fn f(xs, ys):\n    for v in xs and ys:\n        say v"))
say json(seed_compile_program("fn f(xs, ys):\n    for v in xs or ys:\n        say v and w"))
say json(seed_compile_program("fn f(xs, ys):\n    for v in xs or ys:\n        if v > 1:\n            say v\n        else:\n            say 0"))
say json(seed_compile_program("fn f(a, b):\n    while a and b:\n        for v in xs:\n            say v"))
say json(seed_compile_program("while a or b:\n    for v in xs or ys:\n        say v"))
say json(seed_compile_program("while a and b:\n    for v in xs:\n        say v and w"))
say json(seed_compile_program("while x < 3:\n    for v in xs or ys:\n        say v"))
say json(seed_compile_program("for u in xs:\n    for v in ys:\n        say v"))
say json(seed_compile_program("for u in xs:\n    for v in ys or zs:\n        say v"))
say json(seed_compile_program("for u in xs or ys:\n    for v in zs:\n        say v"))
say json(seed_compile_program("for u in xs:\n    for v in ys:\n        say u and v"))
say json(seed_compile_program("for u in xs:\n    for v in ys:\n        for w in zs:\n            say w"))
say json(seed_compile_program("if a and b:\n    if c or d:\n        if e and f:\n            let x = g or h\n            say x"))
say json(seed_compile_program("if a or b:\n    while c and d:\n        say e or f"))
say json(seed_compile_program("while a and b:\n    if c or d:\n        say e and f"))
say json(seed_compile_program("if a and b:\n    if c or d:\n        if e or f:\n            say g and h"))
say json(seed_compile_program("for v in xs:\n    if a and b:\n        say v or w"))
say json(c_backend_validate_bytecode(seed_compile_program("for u in xs:\n    for v in ys or zs:\n        say v"))["status"])
say json(c_backend_validate_bytecode(seed_compile_program("fn f(xs, ys):\n    for v in xs or ys:\n        say v"))["status"])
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
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":16},{"name":"__zap_short_0","op":"load"},{"name":"c","op":"load"},{"op":"or"},{"op":"jump","target":17},{"op":"const","value":true},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":16},{"name":"__zap_short_0","op":"load"},{"name":"c","op":"load"},{"op":"or"},{"op":"jump","target":17},{"op":"const","value":true},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":16},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"name":"__zap_short_5","op":"store"},{"name":"__zap_short_5","op":"load"},{"op":"jump_if_false","target":13},{"name":"__zap_short_5","op":"load"},{"name":"c","op":"load"},{"op":"and"},{"op":"jump","target":14},{"op":"const","value":false},{"op":"or"},{"op":"jump","target":17},{"op":"const","value":true},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":24},{"name":"__zap_short_0","op":"load"},{"name":"c","op":"load"},{"name":"__zap_short_13","op":"store"},{"name":"__zap_short_13","op":"load"},{"op":"jump_if_false","target":21},{"name":"__zap_short_13","op":"load"},{"name":"d","op":"load"},{"op":"and"},{"op":"jump","target":22},{"op":"const","value":false},{"op":"or"},{"op":"jump","target":25},{"op":"const","value":true},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":16},{"name":"__zap_short_0","op":"load"},{"name":"c","op":"load"},{"op":"and"},{"op":"jump","target":17},{"op":"const","value":false},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":10},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"name":"c","op":"load"},{"op":"equal"},{"op":"or"},{"op":"jump","target":11},{"op":"const","value":true},{"op":"print"},{"op":"halt"}]
[{"op":"make_map"},{"op":"const","value":"a"},{"op":"const","value":1},{"op":"map_set_pair"},{"op":"const","value":"b"},{"op":"const","value":2},{"op":"map_set_pair"},{"name":"m","op":"store"},{"op":"halt"}]
[{"op":"make_map"},{"name":"m","op":"store"},{"op":"halt"}]
[{"name":"m","op":"load"},{"op":"const","value":"a"},{"op":"map_get"},{"op":"print"},{"op":"halt"}]
[{"name":"m","op":"load"},{"op":"const","value":"a"},{"op":"const","value":9},{"op":"map_set"},{"op":"pop"},{"op":"halt"}]
[{"name":"m","op":"load"},{"op":"map_keys"},{"op":"print"},{"op":"halt"}]
[{"name":"m","op":"load"},{"op":"const","value":"a"},{"op":"map_has_key"},{"op":"print"},{"op":"halt"}]
[{"name":"xs","op":"load"},{"op":"const","value":0},{"op":"list_get"},{"op":"const","value":1},{"op":"list_get"},{"op":"print"},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"i","op":"load"},{"op":"const","value":1},{"op":"add"},{"op":"list_get"},{"op":"print"},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"i","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"y","op":"load"},{"op":"const","value":2},{"op":"multiply"},{"op":"list_set"},{"op":"pop"},{"op":"halt"}]
[{"name":"xs","op":"load"},{"op":"const","value":0},{"name":"a","op":"load"},{"name":"__zap_short_2","op":"store"},{"name":"__zap_short_2","op":"load"},{"op":"jump_if_false","target":10},{"name":"__zap_short_2","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":11},{"op":"const","value":false},{"op":"list_set"},{"op":"pop"},{"op":"halt"}]
[{"op":"return_none"}]
[{"end":3,"entry":1,"name":"f","op":"function_def","params":[]},{"name":"return","op":"load"},{"op":"pop"},{"op":"halt"}]
[{"name":"return","op":"load"},{"op":"pop"},{"op":"halt"}]
[{"op":"const","value":5},{"name":"x","op":"store"},{"name":"x","op":"load"},{"op":"print"},{"op":"halt"}]
[{"op":"halt"}]
{"idx":2,"stmts":[{"expr":{"kind":"num","value":5},"kind":"let","name":"x"},{"expr":{"kind":"var","name":"x"},"kind":"say"}]}
[{"end":5,"entry":1,"name":"add","op":"function_def","params":["a","b"]},{"name":"a","op":"load"},{"name":"b","op":"load"},{"op":"add"},{"op":"return_value"},{"end":10,"entry":6,"name":"double","op":"function_def","params":["x"]},{"name":"x","op":"load"},{"name":"x","op":"load"},{"argc":2,"name":"add","op":"call"},{"op":"return_value"},{"op":"const","value":4},{"argc":1,"name":"double","op":"call"},{"name":"y","op":"store"},{"name":"y","op":"load"},{"op":"print"},{"op":"halt"}]
"validated"
"validated"
abc
abc
[{"op":"const","value":5},{"name":"x","op":"store"},{"name":"x","op":"load"},{"op":"print"},{"op":"halt"}]
[{"op":"const","value":5},{"name":"x","op":"store"},{"name":"x","op":"load"},{"op":"print"},{"op":"halt"}]
[{"op":"halt"}]
[{"name":"a","op":"load"},{"op":"not"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":9},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":10},{"op":"const","value":false},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"op":"not"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":9},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"or"},{"op":"jump","target":10},{"op":"const","value":true},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":9},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"not"},{"op":"and"},{"op":"jump","target":10},{"op":"const","value":false},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":9},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"not"},{"op":"or"},{"op":"jump","target":10},{"op":"const","value":true},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"op":"not"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":10},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"not"},{"op":"and"},{"op":"jump","target":11},{"op":"const","value":false},{"op":"print"},{"op":"halt"}]
[{"op":"const","value":0},{"name":"a","op":"load"},{"op":"subtract"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":10},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":11},{"op":"const","value":false},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":10},{"name":"__zap_short_0","op":"load"},{"op":"const","value":0},{"name":"b","op":"load"},{"op":"subtract"},{"op":"and"},{"op":"jump","target":11},{"op":"const","value":false},{"op":"print"},{"op":"halt"}]
[{"op":"const","value":0},{"name":"a","op":"load"},{"op":"subtract"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":12},{"name":"__zap_short_0","op":"load"},{"op":"const","value":0},{"name":"b","op":"load"},{"op":"subtract"},{"op":"or"},{"op":"jump","target":13},{"op":"const","value":true},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"xs","op":"load"},{"op":"in"},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"xs","op":"load"},{"op":"in"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":12},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"name":"ys","op":"load"},{"op":"in"},{"op":"or"},{"op":"jump","target":13},{"op":"const","value":true},{"op":"print"},{"op":"halt"}]
[{"name":"x","op":"load"},{"name":"xs","op":"load"},{"op":"in"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":12},{"name":"__zap_short_0","op":"load"},{"name":"y","op":"load"},{"name":"ys","op":"load"},{"op":"in"},{"op":"and"},{"op":"jump","target":13},{"op":"const","value":false},{"op":"print"},{"op":"halt"}]
[{"name":"x","op":"load"},{"name":"xs","op":"load"},{"op":"in"},{"op":"jump_if_false","target":6},{"op":"const","value":1},{"op":"print"},{"op":"halt"}]
"validated"
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":12},{"op":"const","value":9},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"op":"jump_if_false","target":13},{"op":"const","value":9},{"op":"print"},{"op":"jump","target":15},{"op":"const","value":8},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":13},{"name":"x","op":"load"},{"op":"print"},{"op":"jump","target":0},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":30},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"name":"__zap_short_15","op":"store"},{"name":"__zap_short_15","op":"load"},{"op":"jump_if_false","target":23},{"name":"__zap_short_15","op":"load"},{"name":"w","op":"load"},{"op":"and"},{"op":"jump","target":24},{"op":"const","value":false},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":7},{"op":"halt"}]
[{"name":"x","op":"load"},{"op":"const","value":3},{"op":"less"},{"op":"jump_if_false","target":13},{"name":"y","op":"load"},{"op":"const","value":1},{"op":"greater"},{"op":"jump_if_false","target":10},{"op":"const","value":9},{"op":"print"},{"op":"const","value":8},{"op":"print"},{"op":"jump","target":0},{"op":"halt"}]
[{"name":"x","op":"load"},{"op":"const","value":1},{"op":"greater"},{"op":"jump_if_false","target":13},{"name":"y","op":"load"},{"op":"const","value":2},{"op":"less"},{"op":"jump_if_false","target":11},{"op":"const","value":7},{"op":"print"},{"op":"jump","target":4},{"op":"const","value":8},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":24},{"name":"c","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_true","target":18},{"name":"__zap_short_10","op":"load"},{"name":"d","op":"load"},{"op":"or"},{"op":"jump","target":19},{"op":"const","value":true},{"op":"jump_if_false","target":22},{"op":"const","value":1},{"op":"print"},{"op":"const","value":2},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":27},{"name":"c","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_true","target":18},{"name":"__zap_short_10","op":"load"},{"name":"d","op":"load"},{"op":"or"},{"op":"jump","target":19},{"op":"const","value":true},{"op":"jump_if_false","target":23},{"op":"const","value":1},{"op":"print"},{"op":"jump","target":25},{"op":"const","value":2},{"op":"print"},{"op":"const","value":3},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":26},{"name":"c","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_false","target":18},{"name":"__zap_short_10","op":"load"},{"name":"d","op":"load"},{"op":"and"},{"op":"jump","target":19},{"op":"const","value":false},{"op":"jump_if_false","target":23},{"op":"const","value":1},{"op":"print"},{"op":"jump","target":25},{"op":"const","value":2},{"op":"print"},{"op":"jump","target":28},{"op":"const","value":3},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"op":"jump_if_false","target":36},{"name":"c","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_false","target":18},{"name":"__zap_short_10","op":"load"},{"name":"d","op":"load"},{"op":"and"},{"op":"jump","target":19},{"op":"const","value":false},{"op":"jump_if_false","target":34},{"name":"e","op":"load"},{"name":"__zap_short_20","op":"store"},{"name":"__zap_short_20","op":"load"},{"op":"jump_if_true","target":28},{"name":"__zap_short_20","op":"load"},{"name":"f","op":"load"},{"op":"or"},{"op":"jump","target":29},{"op":"const","value":true},{"op":"jump_if_false","target":32},{"op":"const","value":1},{"op":"print"},{"op":"const","value":2},{"op":"print"},{"op":"const","value":3},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":13},{"op":"const","value":1},{"op":"print"},{"op":"jump","target":28},{"name":"c","op":"load"},{"name":"__zap_short_13","op":"store"},{"name":"__zap_short_13","op":"load"},{"op":"jump_if_true","target":21},{"name":"__zap_short_13","op":"load"},{"name":"d","op":"load"},{"op":"or"},{"op":"jump","target":22},{"op":"const","value":true},{"op":"jump_if_false","target":26},{"op":"const","value":2},{"op":"print"},{"op":"jump","target":28},{"op":"const","value":3},{"op":"print"},{"op":"halt"}]
[{"name":"x","op":"load"},{"op":"const","value":3},{"op":"less"},{"op":"jump_if_false","target":22},{"name":"a","op":"load"},{"name":"__zap_short_4","op":"store"},{"name":"__zap_short_4","op":"load"},{"op":"jump_if_false","target":12},{"name":"__zap_short_4","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":13},{"op":"const","value":false},{"op":"jump_if_false","target":17},{"op":"const","value":1},{"op":"print"},{"op":"jump","target":19},{"op":"const","value":2},{"op":"print"},{"op":"const","value":3},{"op":"print"},{"op":"jump","target":0},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"op":"jump_if_false","target":26},{"name":"c","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_false","target":18},{"name":"__zap_short_10","op":"load"},{"name":"d","op":"load"},{"op":"and"},{"op":"jump","target":19},{"op":"const","value":false},{"op":"jump_if_false","target":23},{"op":"const","value":1},{"op":"print"},{"op":"jump","target":25},{"op":"const","value":2},{"op":"print"},{"op":"jump","target":0},{"op":"halt"}]
[{"end":16,"entry":1,"name":"f","op":"function_def","params":["a","b"]},{"name":"a","op":"load"},{"name":"__zap_short_1","op":"store"},{"name":"__zap_short_1","op":"load"},{"op":"jump_if_false","target":9},{"name":"__zap_short_1","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":10},{"op":"const","value":false},{"op":"jump_if_false","target":14},{"op":"const","value":1},{"op":"return_value"},{"op":"jump","target":16},{"op":"const","value":2},{"op":"return_value"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":22},{"name":"c","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_true","target":18},{"name":"__zap_short_10","op":"load"},{"name":"d","op":"load"},{"op":"or"},{"op":"jump","target":19},{"op":"const","value":true},{"name":"x","op":"store"},{"name":"x","op":"load"},{"op":"print"},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"ys","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":30},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":15},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"ys","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":30},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":15},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"ys","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":16},{"name":"__zap_short_0","op":"load"},{"name":"zs","op":"load"},{"op":"or"},{"op":"jump","target":17},{"op":"const","value":true},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":38},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":23},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"ys","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":38},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"name":"__zap_short_23","op":"store"},{"name":"__zap_short_23","op":"load"},{"op":"jump_if_false","target":31},{"name":"__zap_short_23","op":"load"},{"name":"w","op":"load"},{"op":"and"},{"op":"jump","target":32},{"op":"const","value":false},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":15},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"ys","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":37},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"const","value":1},{"op":"greater"},{"op":"jump_if_false","target":30},{"name":"v","op":"load"},{"op":"print"},{"op":"jump","target":32},{"op":"const","value":0},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":15},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"xs","op":"load"},{"op":"in"},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":24},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":9},{"op":"halt"}]
[{"name":"xs","op":"load"},{"op":"not"},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":23},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":8},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":41},{"name":"xs","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_true","target":18},{"name":"__zap_short_10","op":"load"},{"name":"ys","op":"load"},{"op":"or"},{"op":"jump","target":19},{"op":"const","value":true},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":40},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":25},{"op":"jump","target":0},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"op":"jump_if_false","target":48},{"name":"xs","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_false","target":18},{"name":"__zap_short_10","op":"load"},{"name":"ys","op":"load"},{"op":"and"},{"op":"jump","target":19},{"op":"const","value":false},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":48},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"name":"__zap_short_33","op":"store"},{"name":"__zap_short_33","op":"load"},{"op":"jump_if_false","target":41},{"name":"__zap_short_33","op":"load"},{"name":"w","op":"load"},{"op":"and"},{"op":"jump","target":42},{"op":"const","value":false},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":25},{"op":"halt"}]
"validated"
"validated"
[{"end":31,"entry":1,"name":"f","op":"function_def","params":["xs","ys"]},{"name":"xs","op":"load"},{"name":"__zap_short_1","op":"store"},{"name":"__zap_short_1","op":"load"},{"op":"jump_if_true","target":9},{"name":"__zap_short_1","op":"load"},{"name":"ys","op":"load"},{"op":"or"},{"op":"jump","target":10},{"op":"const","value":true},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":31},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":16},{"op":"halt"}]
[{"end":31,"entry":1,"name":"f","op":"function_def","params":["xs","ys"]},{"name":"xs","op":"load"},{"name":"__zap_short_1","op":"store"},{"name":"__zap_short_1","op":"load"},{"op":"jump_if_false","target":9},{"name":"__zap_short_1","op":"load"},{"name":"ys","op":"load"},{"op":"and"},{"op":"jump","target":10},{"op":"const","value":false},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":31},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":16},{"op":"halt"}]
[{"end":39,"entry":1,"name":"f","op":"function_def","params":["xs","ys"]},{"name":"xs","op":"load"},{"name":"__zap_short_1","op":"store"},{"name":"__zap_short_1","op":"load"},{"op":"jump_if_true","target":9},{"name":"__zap_short_1","op":"load"},{"name":"ys","op":"load"},{"op":"or"},{"op":"jump","target":10},{"op":"const","value":true},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":39},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"name":"__zap_short_24","op":"store"},{"name":"__zap_short_24","op":"load"},{"op":"jump_if_false","target":32},{"name":"__zap_short_24","op":"load"},{"name":"w","op":"load"},{"op":"and"},{"op":"jump","target":33},{"op":"const","value":false},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":16},{"op":"halt"}]
[{"end":38,"entry":1,"name":"f","op":"function_def","params":["xs","ys"]},{"name":"xs","op":"load"},{"name":"__zap_short_1","op":"store"},{"name":"__zap_short_1","op":"load"},{"op":"jump_if_true","target":9},{"name":"__zap_short_1","op":"load"},{"name":"ys","op":"load"},{"op":"or"},{"op":"jump","target":10},{"op":"const","value":true},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":38},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"const","value":1},{"op":"greater"},{"op":"jump_if_false","target":31},{"name":"v","op":"load"},{"op":"print"},{"op":"jump","target":33},{"op":"const","value":0},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":16},{"op":"halt"}]
[{"end":34,"entry":1,"name":"f","op":"function_def","params":["a","b"]},{"name":"a","op":"load"},{"name":"__zap_short_1","op":"store"},{"name":"__zap_short_1","op":"load"},{"op":"jump_if_false","target":9},{"name":"__zap_short_1","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":10},{"op":"const","value":false},{"op":"jump_if_false","target":34},{"name":"xs","op":"load"},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":33},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":18},{"op":"jump","target":1},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"op":"jump_if_false","target":41},{"name":"xs","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_true","target":18},{"name":"__zap_short_10","op":"load"},{"name":"ys","op":"load"},{"op":"or"},{"op":"jump","target":19},{"op":"const","value":true},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":40},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":25},{"op":"jump","target":0},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":41},{"name":"xs","op":"load"},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":40},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"name":"__zap_short_25","op":"store"},{"name":"__zap_short_25","op":"load"},{"op":"jump_if_false","target":33},{"name":"__zap_short_25","op":"load"},{"name":"w","op":"load"},{"op":"and"},{"op":"jump","target":34},{"op":"const","value":false},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":17},{"op":"jump","target":0},{"op":"halt"}]
[{"name":"x","op":"load"},{"op":"const","value":3},{"op":"less"},{"op":"jump_if_false","target":35},{"name":"xs","op":"load"},{"name":"__zap_short_4","op":"store"},{"name":"__zap_short_4","op":"load"},{"op":"jump_if_true","target":12},{"name":"__zap_short_4","op":"load"},{"name":"ys","op":"load"},{"op":"or"},{"op":"jump","target":13},{"op":"const","value":true},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":34},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":19},{"op":"jump","target":0},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__for_iter_u","op":"store"},{"op":"const","value":0},{"name":"__for_idx_u","op":"store"},{"name":"__for_iter_u","op":"load"},{"op":"list_len"},{"name":"__for_len_u","op":"store"},{"name":"__for_idx_u","op":"load"},{"name":"__for_len_u","op":"load"},{"op":"less"},{"op":"jump_if_false","target":42},{"name":"__for_iter_u","op":"load"},{"name":"__for_idx_u","op":"load"},{"op":"list_get"},{"name":"u","op":"store"},{"name":"ys","op":"load"},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":37},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":22},{"name":"__for_idx_u","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_u","op":"store"},{"op":"jump","target":7},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__for_iter_u","op":"store"},{"op":"const","value":0},{"name":"__for_idx_u","op":"store"},{"name":"__for_iter_u","op":"load"},{"op":"list_len"},{"name":"__for_len_u","op":"store"},{"name":"__for_idx_u","op":"load"},{"name":"__for_len_u","op":"load"},{"op":"less"},{"op":"jump_if_false","target":50},{"name":"__for_iter_u","op":"load"},{"name":"__for_idx_u","op":"load"},{"op":"list_get"},{"name":"u","op":"store"},{"name":"ys","op":"load"},{"name":"__zap_short_15","op":"store"},{"name":"__zap_short_15","op":"load"},{"op":"jump_if_true","target":23},{"name":"__zap_short_15","op":"load"},{"name":"zs","op":"load"},{"op":"or"},{"op":"jump","target":24},{"op":"const","value":true},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":45},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":30},{"name":"__for_idx_u","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_u","op":"store"},{"op":"jump","target":7},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"ys","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"name":"__for_iter_u","op":"store"},{"op":"const","value":0},{"name":"__for_idx_u","op":"store"},{"name":"__for_iter_u","op":"load"},{"op":"list_len"},{"name":"__for_len_u","op":"store"},{"name":"__for_idx_u","op":"load"},{"name":"__for_len_u","op":"load"},{"op":"less"},{"op":"jump_if_false","target":50},{"name":"__for_iter_u","op":"load"},{"name":"__for_idx_u","op":"load"},{"op":"list_get"},{"name":"u","op":"store"},{"name":"zs","op":"load"},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":45},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"v","op":"load"},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":30},{"name":"__for_idx_u","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_u","op":"store"},{"op":"jump","target":15},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__for_iter_u","op":"store"},{"op":"const","value":0},{"name":"__for_idx_u","op":"store"},{"name":"__for_iter_u","op":"load"},{"op":"list_len"},{"name":"__for_len_u","op":"store"},{"name":"__for_idx_u","op":"load"},{"name":"__for_len_u","op":"load"},{"op":"less"},{"op":"jump_if_false","target":50},{"name":"__for_iter_u","op":"load"},{"name":"__for_idx_u","op":"load"},{"op":"list_get"},{"name":"u","op":"store"},{"name":"ys","op":"load"},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":45},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"u","op":"load"},{"name":"__zap_short_30","op":"store"},{"name":"__zap_short_30","op":"load"},{"op":"jump_if_false","target":38},{"name":"__zap_short_30","op":"load"},{"name":"v","op":"load"},{"op":"and"},{"op":"jump","target":39},{"op":"const","value":false},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":22},{"name":"__for_idx_u","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_u","op":"store"},{"op":"jump","target":7},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__for_iter_u","op":"store"},{"op":"const","value":0},{"name":"__for_idx_u","op":"store"},{"name":"__for_iter_u","op":"load"},{"op":"list_len"},{"name":"__for_len_u","op":"store"},{"name":"__for_idx_u","op":"load"},{"name":"__for_len_u","op":"load"},{"op":"less"},{"op":"jump_if_false","target":62},{"name":"__for_iter_u","op":"load"},{"name":"__for_idx_u","op":"load"},{"op":"list_get"},{"name":"u","op":"store"},{"name":"ys","op":"load"},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":57},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"zs","op":"load"},{"name":"__for_iter_w","op":"store"},{"op":"const","value":0},{"name":"__for_idx_w","op":"store"},{"name":"__for_iter_w","op":"load"},{"op":"list_len"},{"name":"__for_len_w","op":"store"},{"name":"__for_idx_w","op":"load"},{"name":"__for_len_w","op":"load"},{"op":"less"},{"op":"jump_if_false","target":52},{"name":"__for_iter_w","op":"load"},{"name":"__for_idx_w","op":"load"},{"op":"list_get"},{"name":"w","op":"store"},{"name":"w","op":"load"},{"op":"print"},{"name":"__for_idx_w","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_w","op":"store"},{"op":"jump","target":37},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":22},{"name":"__for_idx_u","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_u","op":"store"},{"op":"jump","target":7},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":42},{"name":"c","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_true","target":18},{"name":"__zap_short_10","op":"load"},{"name":"d","op":"load"},{"op":"or"},{"op":"jump","target":19},{"op":"const","value":true},{"op":"jump_if_false","target":42},{"name":"e","op":"load"},{"name":"__zap_short_20","op":"store"},{"name":"__zap_short_20","op":"load"},{"op":"jump_if_false","target":28},{"name":"__zap_short_20","op":"load"},{"name":"f","op":"load"},{"op":"and"},{"op":"jump","target":29},{"op":"const","value":false},{"op":"jump_if_false","target":42},{"name":"g","op":"load"},{"name":"__zap_short_30","op":"store"},{"name":"__zap_short_30","op":"load"},{"op":"jump_if_true","target":38},{"name":"__zap_short_30","op":"load"},{"name":"h","op":"load"},{"op":"or"},{"op":"jump","target":39},{"op":"const","value":true},{"name":"x","op":"store"},{"name":"x","op":"load"},{"op":"print"},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_true","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"or"},{"op":"jump","target":9},{"op":"const","value":true},{"op":"jump_if_false","target":31},{"name":"c","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_false","target":18},{"name":"__zap_short_10","op":"load"},{"name":"d","op":"load"},{"op":"and"},{"op":"jump","target":19},{"op":"const","value":false},{"op":"jump_if_false","target":31},{"name":"e","op":"load"},{"name":"__zap_short_20","op":"store"},{"name":"__zap_short_20","op":"load"},{"op":"jump_if_true","target":28},{"name":"__zap_short_20","op":"load"},{"name":"f","op":"load"},{"op":"or"},{"op":"jump","target":29},{"op":"const","value":true},{"op":"print"},{"op":"jump","target":10},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":31},{"name":"c","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_true","target":18},{"name":"__zap_short_10","op":"load"},{"name":"d","op":"load"},{"op":"or"},{"op":"jump","target":19},{"op":"const","value":true},{"op":"jump_if_false","target":30},{"name":"e","op":"load"},{"name":"__zap_short_20","op":"store"},{"name":"__zap_short_20","op":"load"},{"op":"jump_if_false","target":28},{"name":"__zap_short_20","op":"load"},{"name":"f","op":"load"},{"op":"and"},{"op":"jump","target":29},{"op":"const","value":false},{"op":"print"},{"op":"jump","target":0},{"op":"halt"}]
[{"name":"a","op":"load"},{"name":"__zap_short_0","op":"store"},{"name":"__zap_short_0","op":"load"},{"op":"jump_if_false","target":8},{"name":"__zap_short_0","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":9},{"op":"const","value":false},{"op":"jump_if_false","target":40},{"name":"c","op":"load"},{"name":"__zap_short_10","op":"store"},{"name":"__zap_short_10","op":"load"},{"op":"jump_if_true","target":18},{"name":"__zap_short_10","op":"load"},{"name":"d","op":"load"},{"op":"or"},{"op":"jump","target":19},{"op":"const","value":true},{"op":"jump_if_false","target":40},{"name":"e","op":"load"},{"name":"__zap_short_20","op":"store"},{"name":"__zap_short_20","op":"load"},{"op":"jump_if_true","target":28},{"name":"__zap_short_20","op":"load"},{"name":"f","op":"load"},{"op":"or"},{"op":"jump","target":29},{"op":"const","value":true},{"op":"jump_if_false","target":40},{"name":"g","op":"load"},{"name":"__zap_short_30","op":"store"},{"name":"__zap_short_30","op":"load"},{"op":"jump_if_false","target":38},{"name":"__zap_short_30","op":"load"},{"name":"h","op":"load"},{"op":"and"},{"op":"jump","target":39},{"op":"const","value":false},{"op":"print"},{"op":"halt"}]
[{"name":"xs","op":"load"},{"name":"__for_iter_v","op":"store"},{"op":"const","value":0},{"name":"__for_idx_v","op":"store"},{"name":"__for_iter_v","op":"load"},{"op":"list_len"},{"name":"__for_len_v","op":"store"},{"name":"__for_idx_v","op":"load"},{"name":"__for_len_v","op":"load"},{"op":"less"},{"op":"jump_if_false","target":40},{"name":"__for_iter_v","op":"load"},{"name":"__for_idx_v","op":"load"},{"op":"list_get"},{"name":"v","op":"store"},{"name":"a","op":"load"},{"name":"__zap_short_15","op":"store"},{"name":"__zap_short_15","op":"load"},{"op":"jump_if_false","target":23},{"name":"__zap_short_15","op":"load"},{"name":"b","op":"load"},{"op":"and"},{"op":"jump","target":24},{"op":"const","value":false},{"op":"jump_if_false","target":35},{"name":"v","op":"load"},{"name":"__zap_short_25","op":"store"},{"name":"__zap_short_25","op":"load"},{"op":"jump_if_true","target":33},{"name":"__zap_short_25","op":"load"},{"name":"w","op":"load"},{"op":"or"},{"op":"jump","target":34},{"op":"const","value":true},{"op":"print"},{"name":"__for_idx_v","op":"load"},{"op":"const","value":1},{"op":"add"},{"name":"__for_idx_v","op":"store"},{"op":"jump","target":7},{"op":"halt"}]
"validated"
"validated"
EOF

cmp "$OUTPUT" "${OUTPUT}.expected" || fail "seed frontend lowering output changed"
echo "PASS: Zap seed frontend lowering matches the Python reference on 113 fixtures"
echo "Zap-owned seed frontend lowering structure verification passed"
