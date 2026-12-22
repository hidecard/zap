#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT_DIR"
run_zepa() {
  if [[ -x "$ROOT_DIR/bin/zepa.exe" ]]; then
    "$ROOT_DIR/bin/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa.exe" ]]; then
    "$ROOT_DIR/native/target/release/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa.exe" ]]; then
    "$ROOT_DIR/native/target/debug/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/bin/zepa" ]]; then
    "$ROOT_DIR/bin/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa" ]]; then
    "$ROOT_DIR/native/target/release/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa" ]]; then
    "$ROOT_DIR/native/target/debug/zepa" "$@"
  else
    cargo run --quiet --release --locked --manifest-path native/Cargo.toml -- "$@"
  fi
}
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env" || true
runner=$(mktemp "$ROOT_DIR/.zepa-b4-package-build.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'ZP'
import "bootstrap/b4/compiler_driver.zp"
let leaf = {"checksum": "leaf-checksum", "dependencies": [], "name": "leaf", "source": "registry", "version": "1.2.0"}
let mid = {"checksum": "mid-checksum", "dependencies": [{"checksum": "leaf-checksum", "name": "leaf", "version": "^1.0.0"}], "name": "mid", "source": "registry", "version": "1.0.0"}
let ok = driver_build_package("app", "0.1.0", "main.zp", [{"checksum": "mid-checksum", "name": "mid", "version": "^1.0.0"}], [mid, leaf], "let value: number = 7\nsay value", "main.zp")
let bad = driver_build_package("app", "0.1.0", "main.zp", [{"checksum": "missing-checksum", "name": "missing", "version": "^1.0.0"}], [mid, leaf], "say 7", "main.zp")
say ok["status"]
say len(ok["dependency_graph"])
say len(ok["lockfile"]["dependencies"])
say ok["execution"]["output"][0]
say len(ok["diagnostics"])
say ok["artifact_digest"] != ""
say bad["status"]
say bad["diagnostics"][0]["code"]
say bad["native_independent"]
ZP
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi >"$out"
# Bash 3.2 (the system Bash on macOS runners) does not provide mapfile.
lines=()
while IFS= read -r line; do
  lines+=("$line")
done < <(sed '/^[[:space:]]*$/d' "$out")
if [[ "${lines[*]}" != "driver_package_build_executed 2 2 7 0 true package_dependency_error ZEPA-PKG-MISSING-001 false" ]]; then
  echo "unexpected owned package build output: ${lines[*]}" >&2
  exit 1
fi
printf 'B4 owned-package-build gate passed: transitive lock graph, Zepa pipeline execution, artifact digest, VM output, and dependency failure boundary\n'
