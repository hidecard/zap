#!/usr/bin/env bash
# Verify the Zepa-owned seed-frontend tokenizer slice.
#
# Static part: the module must exist, export the tokenizer and its ownership
# record, keep the explicit bounded slice status, name the Python reference
# owner, convert numbers with the same `from_json` idiom the Zepa parser
# uses, and stay dependency-free (no imports, no Rust toolchain references).
# Dynamic part: run the tokenizer under a verified Zepa seed over the
# differential fixtures and compare its JSON output byte-for-byte with the
# values computed from the Python reference
# (`host/zepa-bootstrap/compile.py` `_tokenize_expr`). No emitted-C check
# applies: this slice tokenizes source text and does not emit C. That proof
# belongs to the later expression-parser/lowering slice, which feeds this
# tokenizer's output into `bootstrap/b4/c_backend.zp`.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

fail() { echo "B4 seed frontend structure failed: $*" >&2; exit 1; }

MODULE="bootstrap/b4/seed_frontend.zp"
[[ -f "$MODULE" ]] || fail "missing $MODULE"

for required in \
    'export fn seed_tokenize_expr(' \
    'export fn seed_frontend_ownership(' \
    '"status": "zepa_owned_seed_tokenizer_slice"' \
    '"reference_owner": "python_compile"' \
    'from_json(substring(text, start, i))'; do
    if ! grep -Fq "$required" "$MODULE"; then
        echo "FAIL: seed frontend missing required ownership slice: $required" >&2
        exit 1
    fi
done

if grep -Fq 'import "' "$MODULE"; then
    fail "seed frontend must stay dependency-free; imports are not allowed in this slice"
fi
if grep -n -E '\b(cargo|rustc|rustup)\b' "$MODULE"; then
    fail "seed frontend contains a forbidden Rust/native fallback"
fi

echo "PASS: Zepa seed frontend tokenizer structure present"

ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
if [ ! -x "$ZEPA_BIN" ] && [ -x "$ZEPA_BIN.exe" ]; then
    ZEPA_BIN="$ZEPA_BIN.exe"
fi
if [ ! -x "$ZEPA_BIN" ]; then
    echo "SKIP: No Zepa binary available for tokenizer differential test"
    exit 0
fi

TEST_FILE=$(mktemp ".zepa-seed-frontend.XXXXXX.zp")
OUTPUT=$(mktemp)
trap 'rm -f "$TEST_FILE" "$OUTPUT" "${OUTPUT}.expected"' EXIT

cat > "$TEST_FILE" <<'EOF'
import "bootstrap/b4/seed_frontend.zp"
say seed_frontend_ownership()["status"]
say json(seed_tokenize_expr("1 + 2"))
say json(seed_tokenize_expr("add(2, 3)"))
say json(seed_tokenize_expr("\"hi\" == \"hi\""))
say json(seed_tokenize_expr("xs[0] != len(xs)"))
say json(seed_tokenize_expr("a <= b and c >= d or not e"))
say json(seed_tokenize_expr("x = [1, 2, 3]"))
say json(seed_tokenize_expr("{\"score\": 7}"))
say json(seed_tokenize_expr("a % b < c > d"))
say json(seed_tokenize_expr("x@y"))
say json(seed_tokenize_expr(""))
say json(seed_tokenize_expr("\"unterminated"))
say json(seed_tokenize_expr("  total + 1  "))
say json(seed_tokenize_expr("x1 _a2"))
say json(seed_tokenize_expr("say \"a\""))
EOF

"$ZEPA_BIN" "$TEST_FILE" > "$OUTPUT"

cat > "${OUTPUT}.expected" <<'EOF'
zepa_owned_seed_tokenizer_slice
[{"kind":"NUMBER","value":1},{"kind":"OP","value":"+"},{"kind":"NUMBER","value":2}]
[{"kind":"ID","value":"add"},{"kind":"OP","value":"("},{"kind":"NUMBER","value":2},{"kind":"OP","value":","},{"kind":"NUMBER","value":3},{"kind":"OP","value":")"}]
[{"kind":"STRING","value":"hi"},{"kind":"OP","value":"=="},{"kind":"STRING","value":"hi"}]
[{"kind":"ID","value":"xs"},{"kind":"LBRACKET","value":"["},{"kind":"NUMBER","value":0},{"kind":"RBRACKET","value":"]"},{"kind":"OP","value":"!="},{"kind":"ID","value":"len"},{"kind":"OP","value":"("},{"kind":"ID","value":"xs"},{"kind":"OP","value":")"}]
[{"kind":"ID","value":"a"},{"kind":"OP","value":"<="},{"kind":"ID","value":"b"},{"kind":"ID","value":"and"},{"kind":"ID","value":"c"},{"kind":"OP","value":">="},{"kind":"ID","value":"d"},{"kind":"ID","value":"or"},{"kind":"ID","value":"not"},{"kind":"ID","value":"e"}]
[{"kind":"ID","value":"x"},{"kind":"OP","value":"="},{"kind":"LBRACKET","value":"["},{"kind":"NUMBER","value":1},{"kind":"OP","value":","},{"kind":"NUMBER","value":2},{"kind":"OP","value":","},{"kind":"NUMBER","value":3},{"kind":"RBRACKET","value":"]"}]
[{"kind":"LBRACE","value":"{"},{"kind":"STRING","value":"score"},{"kind":"OP","value":":"},{"kind":"NUMBER","value":7},{"kind":"RBRACE","value":"}"}]
[{"kind":"ID","value":"a"},{"kind":"OP","value":"%"},{"kind":"ID","value":"b"},{"kind":"OP","value":"<"},{"kind":"ID","value":"c"},{"kind":"OP","value":">"},{"kind":"ID","value":"d"}]
[{"kind":"ID","value":"x"},{"kind":"ID","value":"y"}]
[]
[{"kind":"STRING","value":"unterminated"}]
[{"kind":"ID","value":"total"},{"kind":"OP","value":"+"},{"kind":"NUMBER","value":1}]
[{"kind":"ID","value":"x1"},{"kind":"ID","value":"_a2"}]
[{"kind":"ID","value":"say"},{"kind":"STRING","value":"a"}]
EOF

cmp "$OUTPUT" "${OUTPUT}.expected" || fail "seed frontend tokenizer output changed"
echo "PASS: Zepa seed frontend tokenizer matches the Python reference on 14 fixtures"
echo "Zepa-owned seed frontend structure verification passed"
