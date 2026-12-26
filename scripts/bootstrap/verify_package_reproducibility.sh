#!/usr/bin/env bash
# Package/build reproducibility gate (compiler maturity plan P1-7).
#
# Existing coverage: verify_b3_foundations.sh locks an empty-dependency
# project twice; registry.rs carries 43 unit tests. This gate pins the
# user workflow end to end and the reproducibility properties:
#
#   workflow   init -> add -> lock -> check -> build --locked -> test
#              in two independent clean directories; manifest, lockfile
#              and (path-normalized) outputs must be byte-identical.
#   lockfile   dependency declaration order must not change lock bytes;
#              missing / stale / non-canonical locks are rejected.
#   local      nested local path dependencies validate; cycles and
#              missing paths are rejected deterministically.
#   registry   file-backed index: transitive resolution, yanked highest
#              version skipped, index entry order must not change lock
#              bytes, offline cache hit/miss, tampered cache rejected,
#              wrong index checksum rejected.
#   resolver   a requirement set with a valid solution must resolve
#              (backtracking), and ZEPA_OFFLINE=0/false (and legacy
#              ZAP_OFFLINE=0) must not mean offline; an invalid
#              ZEPA_OFFLINE value is a deterministic error.
#
# Requires ZEPA_BIN (CI quality job sets it; legacy ZAP_BIN accepted);
# SKIP-exits only when no binary exists. CI wiring must guard with
# test -x "$ZEPA_BIN" so a missing binary cannot false-green.
# No network: registry is file://.
set -uo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
ZEPA_BIN="${ZEPA_BIN:-${ZAP_BIN:-${ZEPA_BOOTSTRAP_BIN:-${ZAP_BOOTSTRAP_BIN:-$ROOT_DIR/bin/zepa}}}}"
[ -x "$ZEPA_BIN" ] || ZEPA_BIN="$ZEPA_BIN.exe"
if [ ! -x "$ZEPA_BIN" ]; then echo "SKIP: no Zepa binary"; exit 0; fi
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
pass=0; fail=0
ok()   { pass=$((pass+1)); echo "PASS $1"; }
bad()  { fail=$((fail+1)); echo "FAIL $1: $2"; }
# run <name> <expect:0|1> <substring-or-empty> -- cmd...
run() {
  local name="$1" expect="$2" needle="$3"; shift 3; [ "$1" = "--" ] && shift
  OUT="$("$@" 2>&1 | tr -d '\r')"; CODE="${PIPESTATUS[0]}"
  if [ "$expect" = 0 ] && [ "$CODE" -ne 0 ]; then bad "$name" "exit=$CODE out=[$OUT]"; return; fi
  if [ "$expect" = 1 ] && [ "$CODE" -eq 0 ]; then bad "$name" "expected failure, out=[$OUT]"; return; fi
  if [ -n "$needle" ] && ! printf '%s' "$OUT" | grep -qF "$needle"; then
    bad "$name" "missing [$needle] in [$OUT]"; return
  fi
  ok "$name"
}
same_bytes() { # name fileA fileB
  if cmp -s "$2" "$3"; then ok "$1"; else bad "$1" "$2 != $3"; fi
}
clean_env() { env -u ZEPA_REGISTRY_INDEX -u ZAP_REGISTRY_INDEX -u ZEPA_OFFLINE -u ZAP_OFFLINE -u ZEPA_CACHE_DIR -u ZAP_CACHE_DIR "$@"; }

# ---------- workflow tier: two clean directories ----------
for side in a b; do
  d="$TMP/wf-$side"
  run "wf-$side-init" 0 "Created Zepa project" -- clean_env "$ZEPA_BIN" init "$d"
  run "wf-$side-add" 0 'added dependency `json-tools`' -- clean_env "$ZEPA_BIN" add json-tools 1.2 "$d"
  run "wf-$side-add-duplicate" 1 "dependency already exists" -- clean_env "$ZEPA_BIN" add json-tools 1.2 "$d"
  if [ -e "$d/zepa.lock" ]; then bad "wf-$side-add-invalidates-lock" "zepa.lock survived add"; else ok "wf-$side-add-invalidates-lock"; fi
  run "wf-$side-lock" 0 "wrote zepa.lock with 1 dependencies" -- clean_env "$ZEPA_BIN" lock "$d"
  run "wf-$side-check" 0 "hello-zepa 0.1.0" -- clean_env "$ZEPA_BIN" check "$d"
  run "wf-$side-build-locked" 0 "built Zepa project: hello-zepa 0.1.0" -- clean_env "$ZEPA_BIN" build --locked "$d"
  run "wf-$side-test" 0 "" -- clean_env "$ZEPA_BIN" test "$d"
  run "wf-$side-install" 0 "installed 1 locked dependencies" -- clean_env "$ZEPA_BIN" install "$d"
done
same_bytes wf-manifest-identical "$TMP/wf-a/zepa.toml" "$TMP/wf-b/zepa.toml"
same_bytes wf-lock-identical "$TMP/wf-a/zepa.lock" "$TMP/wf-b/zepa.lock"
same_bytes wf-main-identical "$TMP/wf-a/main.zp" "$TMP/wf-b/main.zp"

# ---------- lockfile tier ----------
mkproj() { # dir deps...
  local d="$1"; shift; mkdir -p "$d"
  { printf '[package]\nname = "repro-app"\nversion = "0.1.0"\nmain = "main.zp"\n\n[dependencies]\n'
    for dep in "$@"; do printf '%s\n' "$dep"; done
  } > "$d/zepa.toml"
  printf 'say "repro"\n' > "$d/main.zp"
}
mkproj "$TMP/order-1" 'web = "0.3"' 'json-tools = "1.2"' 'aaa = "2.0"'
mkproj "$TMP/order-2" 'aaa = "2.0"' 'json-tools = "1.2"' 'web = "0.3"'
run order1-lock 0 "" -- clean_env "$ZEPA_BIN" lock "$TMP/order-1"
run order2-lock 0 "" -- clean_env "$ZEPA_BIN" lock "$TMP/order-2"
same_bytes lock-declaration-order-independent "$TMP/order-1/zepa.lock" "$TMP/order-2/zepa.lock"
run lock-relock-idempotent 0 "" -- clean_env "$ZEPA_BIN" lock "$TMP/order-1"
same_bytes lock-relock-same-bytes "$TMP/order-1/zepa.lock" "$TMP/order-2/zepa.lock"

mkproj "$TMP/missing-lock" 'web = "0.3"'
run missing-lock-rejected 1 "missing lockfile" -- clean_env "$ZEPA_BIN" check "$TMP/missing-lock"
cp -r "$TMP/order-1" "$TMP/stale-lock"
printf '[package]\nname = "repro-app"\nversion = "0.2.0"\nmain = "main.zp"\n\n[dependencies]\nweb = "0.3"\njson-tools = "1.2"\naaa = "2.0"\n' > "$TMP/stale-lock/zepa.toml"
run stale-lock-rejected 1 "out of date or non-canonical" -- clean_env "$ZEPA_BIN" check "$TMP/stale-lock"
cp -r "$TMP/order-1" "$TMP/noncanon-lock"
printf '\n' >> "$TMP/noncanon-lock/zepa.lock"
run noncanonical-lock-rejected 1 "out of date or non-canonical" -- clean_env "$ZEPA_BIN" check "$TMP/noncanon-lock"
mkproj "$TMP/dup-dep" 'web = "0.3"' 'web = "0.4"'
run duplicate-dependency-rejected 1 "duplicate dependency" -- clean_env "$ZEPA_BIN" lock "$TMP/dup-dep"

# ---------- local path tier ----------
mkdir -p "$TMP/local/leaf" "$TMP/local/mid" "$TMP/local/app"
printf '[package]\nname = "leaf"\nversion = "1.0.0"\nmain = "main.zp"\n' > "$TMP/local/leaf/zepa.toml"
printf 'say "leaf"\n' > "$TMP/local/leaf/main.zp"
printf '[package]\nname = "mid"\nversion = "1.0.0"\nmain = "main.zp"\n\n[dependencies]\nleaf = { path = "../leaf" }\n' > "$TMP/local/mid/zepa.toml"
printf 'say "mid"\n' > "$TMP/local/mid/main.zp"
printf '[package]\nname = "app"\nversion = "0.1.0"\nmain = "main.zp"\n\n[dependencies]\nmid = { path = "../mid" }\n' > "$TMP/local/app/zepa.toml"
printf 'say "app"\n' > "$TMP/local/app/main.zp"
run local-nested-lock 0 "" -- clean_env "$ZEPA_BIN" lock "$TMP/local/app"
run local-nested-check 0 "app 0.1.0" -- clean_env "$ZEPA_BIN" check "$TMP/local/app"
mkdir -p "$TMP/cycle/x" "$TMP/cycle/y"
printf '[package]\nname = "x"\nversion = "1.0.0"\nmain = "main.zp"\n\n[dependencies]\ny = { path = "../y" }\n' > "$TMP/cycle/x/zepa.toml"
printf 'say "x"\n' > "$TMP/cycle/x/main.zp"
printf '[package]\nname = "y"\nversion = "1.0.0"\nmain = "main.zp"\n\n[dependencies]\nx = { path = "../x" }\n' > "$TMP/cycle/y/zepa.toml"
printf 'say "y"\n' > "$TMP/cycle/y/main.zp"
run local-cycle-rejected 1 "dependency cycle detected" -- clean_env "$ZEPA_BIN" lock "$TMP/cycle/x"
mkproj "$TMP/local-missing" 'ghost = { path = "../no-such-dir" }'
run local-missing-rejected 1 "local path does not exist" -- clean_env "$ZEPA_BIN" lock "$TMP/local-missing"

# ---------- registry tier (file-backed, no network) ----------
REG="$TMP/registry"; mkdir -p "$REG"
python3 - "$REG" <<'PY'
import hashlib, io, json, pathlib, sys, tarfile
reg = pathlib.Path(sys.argv[1])
def pkg(name, version, deps=None, yanked=False):
    # A valid .pkg is an uncompressed ustar archive, entries under
    # <name>-<version>/; install extracts and verifies it.
    payload = f"{name}-{version}\n".encode()
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w", format=tarfile.USTAR_FORMAT) as tar:
        info = tarfile.TarInfo(f"{name}-{version}/src/main.zp")
        info.size = len(payload)
        info.mode = 0o644
        info.mtime = 0
        info.uid = info.gid = 0
        info.uname = info.gname = ""
        tar.addfile(info, io.BytesIO(payload))
    body = buf.getvalue()
    (reg / f"{name}-{version}.pkg").write_bytes(body)
    e = {"name": name, "version": version,
         "source": f"file://{name}-{version}.pkg",
         "checksum": hashlib.sha256(body).hexdigest()}
    if deps: e["dependencies"] = deps
    if yanked: e["yanked"] = True
    return e
entries = [
    pkg("leaf", "1.0.0"), pkg("leaf", "1.1.0"), pkg("leaf", "1.2.0", yanked=True),
    pkg("appdep", "1.0.0", {"leaf": "^1.0.0"}),
    pkg("pinned", "1.0.0", {"leaf": ">=1.0.0, <1.1.0"}),
]
(reg / "index.json").write_text(json.dumps({"packages": entries}))
(reg / "index-reversed.json").write_text(json.dumps({"packages": entries[::-1]}))
bad = [dict(e) for e in entries]
bad[0] = dict(bad[0], checksum="0" * 64)
(reg / "index-bad-checksum.json").write_text(json.dumps({"packages": bad}))
PY
reg_env() { env -u ZEPA_OFFLINE -u ZAP_OFFLINE -u ZAP_REGISTRY_INDEX -u ZAP_CACHE_DIR ZEPA_REGISTRY_INDEX="$REG/index.json" ZEPA_CACHE_DIR="$1" "${@:2}"; }

mkproj "$TMP/reg-app" 'appdep = "1.0.0"'
run registry-lock 0 "" -- reg_env "$TMP/cache-1" "$ZEPA_BIN" lock "$TMP/reg-app"
if grep -qF 'leaf.version = "1.1.0"' "$TMP/reg-app/zepa.lock"; then ok registry-yanked-highest-skipped
else bad registry-yanked-highest-skipped "$(cat "$TMP/reg-app/zepa.lock")"; fi
run registry-install-report 0 "installed 2 locked dependencies: appdep@1.0.0, leaf@1.1.0" -- \
  reg_env "$TMP/cache-1" "$ZEPA_BIN" install "$TMP/reg-app"
mkproj "$TMP/reg-app-2" 'appdep = "1.0.0"'
run registry-lock-reversed-index 0 "" -- env -u ZEPA_OFFLINE -u ZAP_OFFLINE -u ZAP_REGISTRY_INDEX -u ZAP_CACHE_DIR \
  ZEPA_REGISTRY_INDEX="$REG/index-reversed.json" ZEPA_CACHE_DIR="$TMP/cache-2" "$ZEPA_BIN" lock "$TMP/reg-app-2"
same_bytes registry-index-order-independent "$TMP/reg-app/zepa.lock" "$TMP/reg-app-2/zepa.lock"
run registry-offline-cache-hit 0 "installed 2 locked dependencies" -- env \
  ZEPA_OFFLINE=1 ZEPA_REGISTRY_INDEX="$REG/index.json" ZEPA_CACHE_DIR="$TMP/cache-1" "$ZEPA_BIN" install "$TMP/reg-app"
run registry-offline-cache-miss 1 "not cached in offline mode" -- env \
  ZEPA_OFFLINE=1 ZEPA_REGISTRY_INDEX="$REG/index.json" ZEPA_CACHE_DIR="$TMP/cache-empty" "$ZEPA_BIN" install "$TMP/reg-app"
# tamper one cached artifact, then install must reject it
cached_pkg="$(find "$TMP/cache-1" -name '*.pkg' | sort | head -1)"
printf 'tampered\n' > "$cached_pkg"
run registry-tampered-cache-rejected 1 "checksum mismatch" -- \
  reg_env "$TMP/cache-1" "$ZEPA_BIN" install "$TMP/reg-app"
mkproj "$TMP/reg-bad" 'leaf = "1.0.0"'
run registry-wrong-index-checksum-rejected 1 "checksum mismatch" -- env -u ZEPA_OFFLINE -u ZAP_OFFLINE -u ZAP_REGISTRY_INDEX -u ZAP_CACHE_DIR \
  ZEPA_REGISTRY_INDEX="$REG/index-bad-checksum.json" ZEPA_CACHE_DIR="$TMP/cache-3" "$ZEPA_BIN" lock "$TMP/reg-bad"

# ---------- resolver tier (backtracking + offline parsing) ----------
# leaf ^1.0.0 alone selects 1.1.0; pinned needs leaf <1.1.0. A valid
# solution exists (leaf 1.0.0) but only with backtracking.
mkproj "$TMP/reg-backtrack" 'leaf = "^1.0.0"' 'pinned = "1.0.0"'
run resolver-backtracking 0 "" -- reg_env "$TMP/cache-4" "$ZEPA_BIN" lock "$TMP/reg-backtrack"
if [ -f "$TMP/reg-backtrack/zepa.lock" ] && grep -qF 'leaf.version = "1.0.0"' "$TMP/reg-backtrack/zepa.lock"; then
  ok resolver-backtracking-selects-1.0.0
else bad resolver-backtracking-selects-1.0.0 "lock missing or leaf not 1.0.0"; fi
run offline-zero-is-not-offline 0 "installed 2 locked dependencies" -- env \
  -u ZAP_OFFLINE ZEPA_OFFLINE=0 ZEPA_REGISTRY_INDEX="$REG/index.json" ZEPA_CACHE_DIR="$TMP/cache-5" "$ZEPA_BIN" install "$TMP/reg-app"
run offline-false-is-not-offline 0 "installed 2 locked dependencies" -- env \
  -u ZAP_OFFLINE ZEPA_OFFLINE=false ZEPA_REGISTRY_INDEX="$REG/index.json" ZEPA_CACHE_DIR="$TMP/cache-6" "$ZEPA_BIN" install "$TMP/reg-app"
run legacy-offline-zero-is-not-offline 0 "installed 2 locked dependencies" -- env \
  -u ZEPA_OFFLINE ZAP_OFFLINE=0 ZEPA_REGISTRY_INDEX="$REG/index.json" ZEPA_CACHE_DIR="$TMP/cache-7" "$ZEPA_BIN" install "$TMP/reg-app"
run offline-invalid-value-rejected 1 "ZEPA_OFFLINE: invalid boolean value" -- env \
  -u ZAP_OFFLINE ZEPA_OFFLINE=maybe ZEPA_REGISTRY_INDEX="$REG/index.json" ZEPA_CACHE_DIR="$TMP/cache-8" "$ZEPA_BIN" install "$TMP/reg-app"

echo "package reproducibility: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
