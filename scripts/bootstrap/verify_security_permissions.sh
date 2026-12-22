#!/usr/bin/env bash
# Security permissions runtime gate (plan: safe-by-default permissions).
# Pins the ZEPA_UNTRUSTED=1 restricted mode end to end through the real
# binary, not just require_capability_for_mode unit tests:
#   deny : filesystem read/write, environment, process, outbound network,
#          local HTTP serving, local registry source
#   allow: pure computation in untrusted mode; the same filesystem /
#          environment / process programs in trusted mode (no env var)
#   confinement: ../ path escape rejected in trusted mode too
# Denial must be a nonzero exit whose diagnostic names the capability
# and "disabled in untrusted mode", and a denied write must not create
# the file (no partial side effect). No real network is contacted:
# denied network cases must fail before any socket; the SSRF case uses
# a loopback URL in untrusted mode and must fail on capability, never
# connect. Requires ZEPA_BIN; FAIL (not SKIP) when missing so CI cannot
# false-green. Wire with `test -x "$ZEPA_BIN"` guard in quality job.
set -uo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
[ -x "$ZEPA_BIN" ] || ZEPA_BIN="$ZEPA_BIN.exe"
if [ ! -x "$ZEPA_BIN" ]; then echo "FAIL: no Zepa binary at $ZEPA_BIN"; exit 1; fi
python3 - "$ZEPA_BIN" <<'PY'
import os, subprocess, sys, tempfile

zepa = os.path.abspath(sys.argv[1])
tmp = tempfile.mkdtemp(prefix="zepa-security-")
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

def run(d, untrusted):
    env = dict(os.environ)
    env.pop("ZEPA_UNTRUSTED", None)
    env["ZEPA_GATE_SECRET"] = "gate-value"
    if untrusted:
        env["ZEPA_UNTRUSTED"] = "1"
    p = subprocess.run([zepa, "run", os.path.join(d, "main.zp")],
                       capture_output=True, text=True, cwd=d, env=env,
                       timeout=60)
    out = (p.stdout + p.stderr).replace("\r\n", "\n")
    return p.returncode, out

def denied(name, source, capability):
    d = project(name, source)
    code, out = run(d, untrusted=True)
    report(code != 0 and capability in out
           and "disabled in untrusted mode" in out,
           f"deny:{name}", f"exit={code} out={out[:240]!r}")
    return d

def allowed(name, source, marker, untrusted=False):
    d = project(name, source)
    code, out = run(d, untrusted=untrusted)
    report(code == 0 and marker in out, f"allow:{name}",
           f"exit={code} out={out[:240]!r}")
    return d

# Pure computation stays available in restricted mode.
allowed("pure_untrusted",
        'let xs = [3, 1, 2]\nsay json(sort(xs))\n', "[1,2,3]",
        untrusted=True)

# Filesystem: read + write denied; denied write creates nothing.
d = denied("fs_read", 'say read_text("data.txt")\n', "filesystem access")
with open(os.path.join(d, "data.txt"), "w") as f:
    f.write("hello\n")
code, out = run(d, untrusted=False)
report(code == 0 and "hello" in out, "allow:fs_read_trusted",
       f"exit={code} out={out[:240]!r}")
d = denied("fs_write", 'write_text("out.txt", "x")\nsay "wrote"\n',
           "filesystem access")
report(not os.path.exists(os.path.join(d, "out.txt")),
       "deny:fs_write_no_side_effect")
code, out = run(d, untrusted=False)
report(code == 0 and os.path.exists(os.path.join(d, "out.txt")),
       "allow:fs_write_trusted", f"exit={code} out={out[:240]!r}")

# Environment: secret must not leak in untrusted mode; readable trusted.
d = denied("env_get", 'say env_get("ZEPA_GATE_SECRET", "none")\n',
           "environment access")
code, out = run(d, untrusted=False)
report(code == 0 and "gate-value" in out, "allow:env_get_trusted",
       f"exit={code} out={out[:240]!r}")

# Process: direct exec denied untrusted; echo works trusted.
echo = "cmd" if os.name == "nt" else "echo"
args = '["/C", "echo", "zepa-ok"]' if os.name == "nt" else '["zepa-ok"]'
src = (f'let r = process_run("{echo}", {args})\n'
       'say r["stdout"]\n')
d = denied("process_run", src, "process execution")
code, out = run(d, untrusted=False)
report(code == 0 and "zepa-ok" in out, "allow:process_trusted",
       f"exit={code} out={out[:240]!r}")

# Network: outbound + serving denied before any socket (loopback URL
# proves SSRF surface is closed by capability, not by connection).
denied("http_get", 'say http_get("http://127.0.0.1:9/")\n',
       "network access")
denied("http_serve_once", 'say json(http_serve_once(0, "ok"))\n',
       "network access")

# Confinement in trusted mode: ../ escape must not read outside cwd.
outside = os.path.join(tmp, "outside.txt")
with open(outside, "w") as f:
    f.write("outside-secret\n")
d = project("escape", 'say read_text("../outside.txt")\n')
code, out = run(d, untrusted=False)
report(code != 0 and "outside-secret" not in out,
       "deny:path_escape_trusted", f"exit={code} out={out[:240]!r}")

# Local registry source denied in untrusted mode (no network either).
d = project("registry_local", 'say "unused"\n')
env = dict(os.environ, ZEPA_UNTRUSTED="1",
           ZEPA_REGISTRY_INDEX="file://" + os.path.join(tmp, "index.json"))
p = subprocess.run([zepa, "install", d], capture_output=True, text=True,
                   env=env, timeout=60)
out = (p.stdout + p.stderr).replace("\r\n", "\n")
report(p.returncode != 0 and "disabled in untrusted mode" in out,
       "deny:local_registry", f"exit={p.returncode} out={out[:240]!r}")

print(f"security-permissions: {passed} passed, {failed} failed")
sys.exit(1 if failed else 0)
PY
