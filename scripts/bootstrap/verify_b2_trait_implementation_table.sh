#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT_DIR"
run_zepa() {
  if [[ -x "$ROOT_DIR/bin/zepa" ]]; then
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
runner=$(mktemp "$ROOT_DIR/.zepa-b2-trait-table.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
trap 'rm -f "$runner" "$out"' EXIT
cat >"$runner" <<'EOF'
import "bootstrap/b2/typecheck.zp"
let result = from_json(check("trait Printable:\n    fn render(self) -> text:\n        return \"printable\"\nclass Report with Printable:\n    fn render(self) -> text:\n        return \"report\"\ntrait TableView:\n    fn render(self) -> text:\n        return \"table\"\nclass Selected with Printable, TableView:\n    use Printable.render as render\ntrait NeedsId:\n    fn id(self) -> text\nclass Missing with NeedsId:\n    fn marker(self):\n        return 0", "table.zp"))
say result["ok"]
say len(result["implementations"])
say result["implementations"][0]["methods"][0]["status"]
say result["implementations"][1]["methods"][0]["status"]
say result["implementations"][3]["methods"][0]["status"]
say result["diagnostics"][0]["code"]
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi >"$out"
python3 - "$out" <<'PY'
import pathlib, sys
lines = [line.strip() for line in pathlib.Path(sys.argv[1]).read_text().splitlines() if line.strip()]
if lines != ["false", "4", "class_override", "explicit_selection", "missing", "ZEPA-TRAIT-001"]:
    raise SystemExit(f"unexpected implementation table output: {lines!r}")
PY
printf 'B2 trait implementation-table gate passed: override, selection, missing obligation, and diagnostic\n'
