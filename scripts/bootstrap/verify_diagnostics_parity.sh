#!/usr/bin/env bash
# Diagnostics parity gate (compiler maturity P0/P2).
# Same fixture through four surfaces must agree on the stable contract:
# code + kind + severity + 1-based line (JSON/human) == 0-based line (LSP).
#   1. human   : zepa check <dir>            (exit 1, kind + :line: in text)
#   2. JSON    : zepa check --json <dir>     (exit 1, ok=false, flattened
#                diagnostic; diagnostics[]/schema_version mirrored when the
#                schema-v1 increment is present, so this gate is order-free
#                vs zepa-cli-json)
#   3. LSP     : textDocument/didOpen -> publishDiagnostics (severity 1,
#                code, data{kind,code,severity,notes,help})
#   4. bootstrap: zepa bootstrap diagnostics <file> (syntax fixture only;
#                versioned zepa.diagnostics dialect, non-empty diagnostics[])
# Plus: valid program is clean on 1-3, JSON output is deterministic across
# two runs, LSP items are deterministic across two opens, and the known
# style-warning divergence is pinned (LSP ZEPA-STYLE-* warning while
# `zepa check --json` stays ok) so fixing it forces a deliberate gate update.
# Message text is required non-empty on every surface but NOT byte-equal:
# CLI validate_project and LSP source_diagnostics are different producers;
# exact-message parity is the next tightening step (see AUDIT.md).
# Column parity is likewise not asserted: LSP range points at the token,
# JSON column is producer-reported. Line parity is asserted.
# Requires ZEPA_BIN (CI quality job sets it); SKIP only when no binary.
set -uo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
[ -x "$ZEPA_BIN" ] || ZEPA_BIN="$ZEPA_BIN.exe"
if [ ! -x "$ZEPA_BIN" ]; then echo "SKIP: no Zepa binary"; exit 0; fi
python3 - "$ZEPA_BIN" <<'PY'
import json, os, subprocess, sys, tempfile

zepa = sys.argv[1]
tmp = tempfile.mkdtemp(prefix="zepa-diag-")
passed = failed = 0

def report(ok, name, detail=""):
    global passed, failed
    if ok:
        passed += 1; print(f"PASS {name}")
    else:
        failed += 1; print(f"FAIL {name} {detail}")

def project(name, source):
    d = os.path.join(tmp, name); os.makedirs(d)
    with open(os.path.join(d, "zepa.toml"), "w") as f:
        f.write(f'[package]\nname = "{name}"\nversion = "0.1.0"\nmain = "main.zp"\n')
    with open(os.path.join(d, "main.zp"), "w") as f:
        f.write(source)
    return d

def run(args):
    p = subprocess.run([zepa] + args, capture_output=True, text=True)
    return p.returncode, p.stdout.replace("\r\n", "\n"), p.stderr.replace("\r\n", "\n")

# --- LSP client (publishDiagnostics only; base has no exit contract) ---
lsp = subprocess.Popen([zepa, "lsp"], stdin=subprocess.PIPE,
                       stdout=subprocess.PIPE, stderr=subprocess.PIPE)
def lsp_send(msg):
    body = json.dumps(msg, separators=(",", ":")).encode()
    lsp.stdin.write(b"Content-Length: %d\r\n\r\n" % len(body) + body)
    lsp.stdin.flush()
def lsp_recv():
    headers = {}
    while True:
        line = lsp.stdout.readline()
        if not line:
            raise RuntimeError("LSP closed stdout: " + lsp.stderr.read().decode(errors="replace"))
        if line in (b"\r\n", b"\n"):
            break
        k, v = line.decode("ascii").rstrip("\r\n").split(":", 1)
        headers[k.lower()] = v.strip()
    return json.loads(lsp.stdout.read(int(headers["content-length"])).decode())
lsp_send({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})
init = lsp_recv()
report("result" in init, "lsp:initialize", str(init)[:200])

def lsp_diagnostics(name, source):
    uri = f"file:///{name}.zp"
    lsp_send({"jsonrpc": "2.0", "method": "textDocument/didOpen",
              "params": {"textDocument": {"uri": uri, "version": 1, "text": source}}})
    msg = lsp_recv()
    assert msg.get("method") == "textDocument/publishDiagnostics", msg
    return msg["params"]["diagnostics"]

# --- fixtures: (name, source, expected_code, expected_kind, expected_line) ---
INVALID = [
    # LSP unit-test grounded: conditional branches type mismatch, line 1.
    ("type_conditional",
     'let value: number = if true then 1 else "bad"\n',
     "ZEPA-TYPE-001", "TypeError", 1),
    # Type-conformance grounded; error on line 2 pins line parity.
    ("type_annotation_line2",
     'let ok: number = 1\nlet value: number = "two"\n',
     "ZEPA-TYPE-001", "TypeError", 2),
    # CLI-JSON gate grounded: unknown type in signature.
    ("type_unknown_signature",
     "fn bad(value: unknown_type) -> number:\n    return 1\n",
     "ZEPA-TYPE-001", "TypeError", 1),
    # Parser-conformance grounded: missing block colon.
    ("syntax_missing_colon",
     'if true\n    say "x"\n',
     None, "SyntaxError", None),  # code ZEPA-SYNTAX-* family, line producer-set
    # Embedded parser span: line/column agree across surfaces.
    ("syntax_missing_bracket",
     "let values = [1, 2\n",
     "ZEPA-SYNTAX-001", "SyntaxError", 1),
    # Lexer failures classify as SyntaxError, not ProjectError.
    ("syntax_unterminated_string",
     'let value = "unterminated\n',
     "ZEPA-SYNTAX-001", "SyntaxError", 1),
    ("syntax_invalid_integer",
     "let value = 99999999999999999999999999\n",
     "ZEPA-SYNTAX-001", "SyntaxError", 1),
    # Return-type and call-arity producers.
    ("type_return_mismatch",
     'fn load() -> number:\n    return "bad"\n',
     "ZEPA-TYPE-001", "TypeError", 2),
    ("type_call_arity",
     "fn add(a, b):\n    return a + b\nsay add(1)\n",
     "ZEPA-TYPE-001", "TypeError", 3),
]

for name, source, code, kind, line in INVALID:
    d = project(name, source)
    # human
    rc, out, err = run(["check", d])
    human = out + err
    report(rc != 0 and kind in human, f"{name}:human",
           f"rc={rc} out={human[:200]!r}")
    # JSON (+ determinism)
    rc1, jout1, _ = run(["check", "--json", d])
    rc2, jout2, _ = run(["check", "--json", d])
    try:
        doc = json.loads(jout1)
    except Exception as e:
        report(False, f"{name}:json-parse", f"{e} out={jout1[:200]!r}"); continue
    report(rc1 == 1 and doc.get("ok") is False, f"{name}:json-exit-ok",
           f"rc={rc1} doc={str(doc)[:200]}")
    report(jout1 == jout2 and rc1 == rc2, f"{name}:json-deterministic")
    jcode, jkind = doc.get("code", ""), doc.get("kind", "")
    jline, jcol = doc.get("line", 0), doc.get("column", 0)
    report(jkind == kind and (code is None and jcode.startswith("ZEPA-SYNTAX-")
                              or jcode == code),
           f"{name}:json-code-kind", f"code={jcode} kind={jkind}")
    report(doc.get("severity") == "error" and bool(doc.get("message"))
           and isinstance(doc.get("notes"), list) and "help" in doc
           and kind in doc.get("error", ""),
           f"{name}:json-fields", str(doc)[:200])
    if line is not None:
        report(jline == line and f":{line}:" in human,
               f"{name}:line-parity", f"json_line={jline} human={human[:200]!r}")
    # schema-v1 mirror, only when that increment has landed
    if "diagnostics" in doc or "schema_version" in doc:
        diag = (doc.get("diagnostics") or [{}])[0]
        report(doc.get("schema_version") == 1
               and diag.get("code") == jcode and diag.get("kind") == jkind
               and diag.get("line") == jline and diag.get("column") == jcol
               and diag.get("message") == doc.get("message"),
               f"{name}:json-schema-mirror", str(doc)[:200])
    # LSP parity + determinism
    items = lsp_diagnostics(name, source)
    items2 = lsp_diagnostics(name + "_again", source)
    report(items == items2, f"{name}:lsp-deterministic")
    match = [i for i in items if i.get("code") == jcode]
    report(bool(match), f"{name}:lsp-code-parity",
           f"json_code={jcode} lsp={[i.get('code') for i in items]}")
    if match:
        item = match[0]; data = item.get("data", {})
        report(item.get("severity") == 1 and data.get("kind") == jkind
               and data.get("code") == jcode and data.get("severity") == "error"
               and bool(item.get("message"))
               and isinstance(data.get("notes"), list) and "help" in data,
               f"{name}:lsp-fields", str(item)[:200])
        if jline:
            report(item["range"]["start"]["line"] == jline - 1,
                   f"{name}:lsp-line-parity",
                   f"lsp_line={item['range']['start']['line']} json_line={jline}")

# bootstrap diagnostics dialect (syntax fixture)
d = project("bootstrap_syntax", 'if true\n    say "x"\n')
rc, out, err = run(["bootstrap", "diagnostics", os.path.join(d, "main.zp")])
try:
    doc = json.loads(out)
    report(doc.get("kind") == "zepa.diagnostics"
           and doc.get("schema_version") == 1
           and bool(doc.get("diagnostics")),
           "bootstrap:diagnostics-dialect", f"rc={rc} out={out[:200]!r} err={err[:200]!r}")
except Exception as e:
    report(False, "bootstrap:diagnostics-dialect",
           f"{e} rc={rc} out={out[:200]!r} err={err[:200]!r}")

# valid program: clean on human / JSON / LSP
src = "let value: number = 1 + 2\nsay value\n"
d = project("valid_clean", src)
rc, out, err = run(["check", d])
report(rc == 0, "valid:human", f"rc={rc} {out[:120]!r} {err[:120]!r}")
rc, out, _ = run(["check", "--json", d])
try:
    doc = json.loads(out)
    report(rc == 0 and doc.get("ok") is True
           and doc.get("diagnostics", []) == [],
           "valid:json", f"rc={rc} {out[:200]!r}")
except Exception as e:
    report(False, "valid:json", f"{e} {out[:200]!r}")
report(lsp_diagnostics("valid_clean", src) == [], "valid:lsp")

# known divergence, pinned: LSP style warning has no CLI counterpart yet.
src = "let value: number = 1   \nsay value\n"  # trailing whitespace
d = project("style_divergence", src)
rc, out, _ = run(["check", "--json", d])
items = lsp_diagnostics("style_divergence", src)
style = [i for i in items if str(i.get("code", "")).startswith("ZEPA-STYLE-")]
try:
    ok = json.loads(out).get("ok") is True
except Exception:
    ok = False
report(ok and bool(style) and style[0].get("severity") == 2,
       "known-divergence:style-warning-lsp-only",
       f"check_ok={ok} lsp={[i.get('code') for i in items]}")

lsp.stdin.close()
print(f"diagnostics parity: {passed} passed, {failed} failed")
sys.exit(1 if failed else 0)
PY
