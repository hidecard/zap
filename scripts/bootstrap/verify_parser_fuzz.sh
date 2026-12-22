#!/usr/bin/env bash
# Parser fuzz / no-panic gate (compiler maturity P0, plan §7.1).
#
# Contract under test: for ANY source bytes, `zepa check --json <project>`
# must terminate promptly, never panic/crash/hang, and always answer with
# machine-readable JSON whose `ok` agrees with the exit code
# (0 = ok:true, 1 = ok:false with a non-empty message). Checking (not
# running) is deliberate: mutated programs must never execute.
#
# Tiers:
#   1. accept pins  - tricky-but-valid sources must check ok.
#   2. reject pins  - malformed sources must check ok:false (diagnostic,
#                     not silence, not a crash).
#   3. mutations    - deterministic seeded mutations (delete/insert/
#                     replace/duplicate/truncate) of valid base programs;
#                     outcome unpinned, contract above always asserted.
#                     Every 10th mutation runs twice: stdout must be
#                     byte-identical (deterministic diagnostics).
#   4. stress       - deep nesting, long chains, huge literals, NUL and
#                     invalid-UTF-8 bytes; outcome unpinned, no crash.
# Uncertain semantics are deliberately NOT pinned (BOM, tab indent,
# invalid escapes, chained comparison): they live in tier 3/4 style
# unpinned cases so a behaviour change is a deliberate pin update,
# never a silent gate weakening. On failure the case name, mutation
# seed/index and an escaped source excerpt are printed for reproduction.
#
# Env: ZEPA_FUZZ_MUTATIONS (default 120), ZEPA_FUZZ_TIMEOUT seconds per
# case (default 5), ZEPA_FUZZ_SEED (default fixed; CI must use default).
# Requires ZEPA_BIN (CI quality job sets it); SKIP only when no binary —
# CI wiring must guard with `test -x "$ZEPA_BIN"` against SKIP false-green.
set -uo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
[ -x "$ZEPA_BIN" ] || ZEPA_BIN="$ZEPA_BIN.exe"
if [ ! -x "$ZEPA_BIN" ]; then echo "SKIP: no Zepa binary"; exit 0; fi
python3 - "$ZEPA_BIN" <<'PY'
import json, os, random, re, subprocess, sys, tempfile

zepa = os.path.abspath(sys.argv[1])
mutations_n = int(os.environ.get("ZEPA_FUZZ_MUTATIONS", "120"))
timeout_s = float(os.environ.get("ZEPA_FUZZ_TIMEOUT", "5"))
seed = int(os.environ.get("ZEPA_FUZZ_SEED", "20261220"))
PANIC = re.compile(r"panicked at|thread '.*' panicked|called .*unwrap|"
                   r"called .*expect|stack backtrace|stack overflow|"
                   r"segmentation fault", re.I)

tmp = tempfile.mkdtemp(prefix="zepa-fuzz-")
proj = os.path.join(tmp, "proj"); os.makedirs(proj)
with open(os.path.join(proj, "zepa.toml"), "w") as f:
    f.write('[package]\nname = "fuzz"\nversion = "0.1.0"\nmain = "main.zp"\n')
main_zp = os.path.join(proj, "main.zp")

passed = failed = timeouts = 0
failures = []

def check_once(source_bytes):
    """Return (exit, stdout_text, stderr_text, timed_out)."""
    with open(main_zp, "wb") as f:
        f.write(source_bytes)
    try:
        p = subprocess.run([zepa, "check", "--json", proj],
                           capture_output=True, timeout=timeout_s)
        return (p.returncode,
                p.stdout.decode("utf-8", "replace").replace("\r\n", "\n"),
                p.stderr.decode("utf-8", "replace"), False)
    except subprocess.TimeoutExpired:
        return (None, "", "", True)

def contract_problems(exit_code, out, err, timed_out):
    """The no-panic contract; returns list of violations (empty = ok)."""
    problems = []
    if timed_out:
        return [f"timeout >{timeout_s}s (hang)"]
    if exit_code is None or exit_code < 0:
        problems.append(f"killed by signal {-exit_code if exit_code else '?'}")
    elif exit_code not in (0, 1):
        problems.append(f"exit {exit_code} not in (0,1)")
    if PANIC.search(out + err):
        problems.append("panic signature in output")
    try:
        payload = json.loads(out)
    except Exception:
        problems.append(f"stdout not JSON: {out[:160]!r}")
        return problems
    if not isinstance(payload, dict) or not isinstance(payload.get("ok"), bool):
        problems.append(f"JSON missing boolean ok: {out[:160]!r}")
        return problems
    if exit_code == 0 and payload["ok"] is not True:
        problems.append("exit 0 but ok:false")
    if exit_code == 1 and payload["ok"] is not False:
        problems.append("exit 1 but ok:true")
    if payload["ok"] is False and not str(payload.get("message", "")).strip():
        problems.append("ok:false with empty message")
    return problems

def run_case(tier, name, source, expect=None, twice=False):
    """expect: True=accept pin, False=reject pin, None=unpinned."""
    global passed, failed, timeouts
    if isinstance(source, str):
        source = source.encode()
    exit_code, out, err, timed_out = check_once(source)
    problems = contract_problems(exit_code, out, err, timed_out)
    if not problems and expect is not None:
        ok = json.loads(out)["ok"]
        if ok is not expect:
            problems.append(f"expected ok={expect}, got ok={ok}")
    if not problems and twice:
        exit2, out2, err2, to2 = check_once(source)
        problems += contract_problems(exit2, out2, err2, to2)
        if out2 != out or exit2 != exit_code:
            problems.append("non-deterministic: repeat run differs")
    if problems:
        failed += 1
        excerpt = repr(source[:200])
        failures.append(name)
        print(f"FAIL {tier}:{name} {'; '.join(problems)} source={excerpt}")
        if timed_out:
            timeouts += 1
            if timeouts >= 5:  # fail fast: a hanging parser is proven
                print("parser fuzz: aborting after 5 timeouts")
                sys.exit(1)
    else:
        passed += 1
        print(f"PASS {tier}:{name}")

# --- Tier 1: accept pins (grounded in parser-conformance corpus) ---
ACCEPT = {
    "empty": "",
    "comment_only": "# just a comment\n",
    "hello": 'say "hello"\n',
    "no_final_newline": 'say "hello"',
    "crlf": 'let x = 1\r\nsay x\r\n',
    "unicode_string": 'say "မင်္ဂလာပါ Zepa"\n',
    "deep_paren_50": "say " + "(" * 50 + "1" + ")" * 50 + "\n",
    "multiline_list": "let xs = [\n    1,\n    2,\n]\nsay sum(xs)\n",
    "nested_fn": "fn outer(n):\n    fn inner(x):\n        return x + n\n"
                 "    return inner\nsay outer(1)(2)\n",
    "generic_fn": "fn identity<T>(value: T) -> T:\n    return value\n"
                  'say identity("zepa")\n',
}
for name, src in ACCEPT.items():
    run_case("accept", name, src, expect=True)

# --- Tier 2: reject pins (malformed; diagnostic required) ---
REJECT = {
    "unclosed_string": 'say "unterminated\n',
    "unclosed_paren": "say (1 + 2\n",
    "unclosed_bracket": "let xs = [1, 2\nsay xs\n",
    "unclosed_brace": 'let m = {"a": 1\nsay m\n',
    "missing_colon_if": 'if true\n    say "x"\n',
    "missing_colon_fn": "fn f()\n    return 1\n",
    "bad_indent": "fn f():\nsay 1\n",
    "return_outside": "return 5\n",
    "break_outside": "break\n",
    "continue_outside": "continue\n",
    "generic_empty": "fn e<>(v: number) -> number:\n    return v\n",
    "generic_unclosed": "let xs: list<number = [1]\n",
    "unknown_annotation": "let value: mystery = 1\n",
    "incompatible_annotation": "let value: text = 1\n",
    "dangling_operator": "let x = 1 +\n",
    "leading_operator": "say * 2\n",
    "let_no_name": "let = 3\n",
    "fn_no_name": "fn ():\n    return 1\n",
    "class_no_name": "class:\n    fn init(self):\n        self.x = 1\n",
    "if_no_condition": "if:\n    say 1\n",
    "for_no_iterable": "for x in:\n    say x\n",
    "stray_close_paren": "say 1)\n",
    "stray_close_bracket": "say 1]\n",
    "stray_else": "else:\n    say 1\n",
    "stray_except": "except e:\n    say 1\n",
    "assign_to_literal": "1 = 2\n",
    "missing_import": 'import "no_such_module_xyz.zp"\nsay 1\n',
    "unclosed_call": "say len([1, 2]\n",
    "double_colon": "if true::\n    say 1\n",
    "keyword_as_name": "let if = 3\n",
}
for name, src in REJECT.items():
    run_case("reject", name, src, expect=False)

# --- Tier 3: deterministic mutations of valid bases (unpinned) ---
BASES = [
    "let total = 0\nfor i in range(3):\n    if i > 0:\n"
    "        total = total + i\nsay total\n",
    "fn make_adder(n):\n    fn add(x):\n        return x + n\n"
    "    return add\nlet add5 = make_adder(5)\nsay add5(10)\n",
    'class User:\n    fn init(self, name):\n        self.name = name\n'
    '    fn greet(self):\n        return "Hello, " + self.name\n'
    'let user = new("User", "Zepa")\nsay user.greet()\n',
    "let xs = [1, 2, 3]\nlet m = {\"score\": 42}\n"
    "try:\n    raise \"boom\"\nexcept e:\n    say m[\"score\"]\n",
]
TOKENS = ["(", ")", "[", "]", "{", "}", ":", ",", "=", "==", "+", "*",
          '"', "'", "#", "if", "fn", "return", "let", "    ", "\n",
          "123", "true", "none", "<", ">", ".", "->"]
rng = random.Random(seed)

def mutate(src):
    kind = rng.randrange(5)
    if kind == 0 and src:                      # delete span
        i = rng.randrange(len(src)); j = min(len(src), i + rng.randrange(1, 12))
        return src[:i] + src[j:]
    if kind == 1:                              # insert token
        i = rng.randrange(len(src) + 1)
        return src[:i] + rng.choice(TOKENS) + src[i:]
    if kind == 2 and src:                      # replace char
        i = rng.randrange(len(src))
        return src[:i] + rng.choice("()[]{}:=+*\"#<>., \n") + src[i + 1:]
    if kind == 3:                              # duplicate a line
        lines = src.split("\n")
        lines.insert(rng.randrange(len(lines) + 1), rng.choice(lines))
        return "\n".join(lines)
    return src[:rng.randrange(len(src) + 1)]   # truncate

for idx in range(mutations_n):
    base = BASES[idx % len(BASES)]
    run_case("mutate", f"seed{seed}-{idx}", mutate(base),
             expect=None, twice=(idx % 10 == 0))

# --- Tier 4: stress shapes (unpinned, no crash/hang) ---
STRESS = {
    "deep_paren_1000": "say " + "(" * 1000 + "1" + ")" * 1000 + "\n",
    "deep_list_500": "let xs = " + "[" * 500 + "1" + "]" * 500 + "\nsay 1\n",
    "unary_chain_500": "say " + "-" * 500 + "1\n",
    "binary_chain_2000": "say " + " + ".join(["1"] * 2000) + "\n",
    "many_lines_5000": "".join(f"let v{i} = {i}\n" for i in range(5000)),
    "huge_identifier": "let " + "x" * 10000 + " = 1\nsay 1\n",
    "huge_number": "say " + "9" * 5000 + "\n",
    "huge_string": 'say "' + "a" * 100000 + '"\n',
    "nul_byte": b'say "a\x00b"\n',
    "invalid_utf8": b'say "\xff\xfe"\n',
    "bom_prefix": b"\xef\xbb\xbfsay 1\n",
    "tab_indent": "if true:\n\tsay 1\n",
    "invalid_escape": 'say "\\q"\n',
    "chained_comparison": "say 1 < 2 < 3\n",
    "only_operators": "+-*/%=<>!&|^~?:;,.@$\n",
    "only_closers": ")))]]}}}\n",
}
for name, src in STRESS.items():
    run_case("stress", name, src, expect=None)

print(f"parser fuzz: {passed} passed, {failed} failed "
      f"(seed={seed}, mutations={mutations_n}, timeout={timeout_s}s/case)")
if failures:
    print("failures: " + ", ".join(failures))
sys.exit(0 if failed == 0 else 1)
PY