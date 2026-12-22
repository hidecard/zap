#!/usr/bin/env bash
# Verify the Zepa-owned seed-frontend parser slice.
#
# Static part: the module must exist, export the parser and its ownership
# record, keep the explicit bounded slice status, name the Python reference
# owner, import only the slice-1 tokenizer, and stay free of Rust toolchain
# references. Dynamic part: run the parser under a verified Zepa seed over
# the differential fixtures and compare its JSON output byte-for-byte with
# the values computed from the Python reference
# (`host/zepa-bootstrap/compile.py` `_ExprParser`). No emitted-C check
# applies: this slice parses expressions into AST nodes and does not emit
# C. That proof belongs to the later lowering slice, which feeds this
# parser's output into `bootstrap/b4/c_backend.zp`.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

fail() { echo "B4 seed parser structure failed: $*" >&2; exit 1; }

MODULE="bootstrap/b4/seed_parser.zp"
[[ -f "$MODULE" ]] || fail "missing $MODULE"

for required in \
    'export fn seed_parse_expr(' \
    'export fn seed_parse_expr_tokens(' \
    'export fn seed_parser_ownership(' \
    '"status": "zepa_owned_seed_parser_slice"' \
    '"reference_owner": "python_compile"' \
    'import "bootstrap/b4/seed_frontend.zp"'; do
    if ! grep -Fq "$required" "$MODULE"; then
        echo "FAIL: seed parser missing required ownership slice: $required" >&2
        exit 1
    fi
done

if [ "$(grep -c '^import "' "$MODULE")" -ne 1 ]; then
    fail "seed parser must import exactly one module (the slice-1 tokenizer)"
fi
if grep -n -E '\b(cargo|rustc|rustup)\b' "$MODULE"; then
    fail "seed parser contains a forbidden Rust/native fallback"
fi

echo "PASS: Zepa seed frontend parser structure present"

ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
if [ ! -x "$ZEPA_BIN" ] && [ -x "$ZEPA_BIN.exe" ]; then
    ZEPA_BIN="$ZEPA_BIN.exe"
fi
if [ ! -x "$ZEPA_BIN" ]; then
    echo "SKIP: No Zepa binary available for parser differential test"
    exit 0
fi

TEST_FILE=$(mktemp ".zepa-seed-parser.XXXXXX.zp")
OUTPUT=$(mktemp)
trap 'rm -f "$TEST_FILE" "$OUTPUT" "${OUTPUT}.expected"' EXIT

cat > "$TEST_FILE" <<'EOF'
import "bootstrap/b4/seed_frontend.zp"
import "bootstrap/b4/seed_parser.zp"
say seed_parser_ownership()["status"]
say json(seed_parse_expr("1 + 2"))
say json(seed_parse_expr_tokens(seed_tokenize_expr("a + b")))
say json(seed_parse_expr("add(2, 3)"))
say json(seed_parse_expr("\"hi\" == \"hi\""))
say json(seed_parse_expr("xs[0] != len(xs)"))
say json(seed_parse_expr("a <= b and c >= d or not e"))
say json(seed_parse_expr("x = [1, 2, 3]"))
say json(seed_parse_expr("{\"score\": 7}"))
say json(seed_parse_expr("a % b < c > d"))
say json(seed_parse_expr("-5"))
say json(seed_parse_expr("-x"))
say json(seed_parse_expr("true"))
say json(seed_parse_expr("false"))
say json(seed_parse_expr("f()"))
say json(seed_parse_expr("append(xs, 1)"))
say json(seed_parse_expr("1 in xs"))
say json(seed_parse_expr("(1 + 2) * 3"))
say json(seed_parse_expr("keys(m)"))
say json(seed_parse_expr("not true and false"))
say json(seed_parse_expr("[]"))
say json(seed_parse_expr("{}"))
say json(seed_parse_expr("xs[0][1]"))
EOF

"$ZEPA_BIN" "$TEST_FILE" > "$OUTPUT"

cat > "${OUTPUT}.expected" <<'EOF'
zepa_owned_seed_parser_slice
{"kind":"binop","left":{"kind":"num","value":1},"op":"+","right":{"kind":"num","value":2}}
{"kind":"binop","left":{"kind":"var","name":"a"},"op":"+","right":{"kind":"var","name":"b"}}
{"args":[{"kind":"num","value":2},{"kind":"num","value":3}],"kind":"call","name":"add"}
{"kind":"binop","left":{"kind":"str","value":"hi"},"op":"==","right":{"kind":"str","value":"hi"}}
{"kind":"binop","left":{"base":{"kind":"var","name":"xs"},"index":{"kind":"num","value":0},"kind":"index_expr"},"op":"!=","right":{"arg":{"kind":"var","name":"xs"},"kind":"len"}}
{"kind":"binop","left":{"kind":"binop","left":{"kind":"binop","left":{"kind":"var","name":"a"},"op":"<=","right":{"kind":"var","name":"b"}},"op":"and","right":{"kind":"binop","left":{"kind":"var","name":"c"},"op":">=","right":{"kind":"var","name":"d"}}},"op":"or","right":{"kind":"not","operand":{"kind":"var","name":"e"}}}
{"kind":"var","name":"x"}
{"entries":[[{"kind":"str","value":"score"},{"kind":"num","value":7}]],"kind":"map"}
{"kind":"binop","left":{"kind":"binop","left":{"kind":"binop","left":{"kind":"var","name":"a"},"op":"%","right":{"kind":"var","name":"b"}},"op":"<","right":{"kind":"var","name":"c"}},"op":">","right":{"kind":"var","name":"d"}}
{"kind":"num","value":-5}
{"kind":"unary","op":"-","operand":{"kind":"var","name":"x"}}
{"kind":"bool","value":true}
{"kind":"bool","value":false}
{"args":[],"kind":"call","name":"f"}
{"args":[{"kind":"var","name":"xs"},{"kind":"num","value":1}],"kind":"append"}
{"kind":"binop","left":{"kind":"num","value":1},"op":"in","right":{"kind":"var","name":"xs"}}
{"kind":"binop","left":{"kind":"binop","left":{"kind":"num","value":1},"op":"+","right":{"kind":"num","value":2}},"op":"*","right":{"kind":"num","value":3}}
{"args":[{"kind":"var","name":"m"}],"kind":"keys"}
{"kind":"binop","left":{"kind":"not","operand":{"kind":"bool","value":true}},"op":"and","right":{"kind":"bool","value":false}}
{"elements":[],"kind":"list"}
{"entries":[],"kind":"map"}
{"base":{"base":{"kind":"var","name":"xs"},"index":{"kind":"num","value":0},"kind":"index_expr"},"index":{"kind":"num","value":1},"kind":"index_expr"}
EOF

cmp "$OUTPUT" "${OUTPUT}.expected" || fail "seed frontend parser output changed"
echo "PASS: Zepa seed frontend parser matches the Python reference on 22 fixtures"
echo "Zepa-owned seed frontend structure verification passed"
