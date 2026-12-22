#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT_DIR"

# Track every temp file created during the run so the EXIT trap can clean
# them all up. Without this, leftover .zepa-b1-runner.XXXXXX.zp files would
# pollute the repository root if the script aborts mid-loop.
zepa_lexer_temp_files=()
cleanup_lexer_temps() {
  local f
  for f in "${zepa_lexer_temp_files[@]:-}"; do
    [[ -n "$f" ]] && rm -f "$f"
  done
}
trap cleanup_lexer_temps EXIT

# Detect platform and set appropriate binary name.
# Use MSYSTEM/mingw/msys/cygwin detection for Windows-bash environments,
# otherwise fall back to uname. Allow override via ZEPA_BIN_OVERRIDE.
uname_s=$(uname -s 2>/dev/null | tr '[:upper:]' '[:lower:]')
if [[ -n "${MSYSTEM:-}" || "$uname_s" == *"mingw"* || "$uname_s" == *"msys"* || "$uname_s" == *"cygwin"* ]]; then
  ZEPA_BIN="$ROOT_DIR/native/target/release/zepa.exe"
else
  case "$uname_s" in
    linux*)     ZEPA_BIN="$ROOT_DIR/native/target/release/zepa" ;;
    darwin*)    ZEPA_BIN="$ROOT_DIR/native/target/release/zepa" ;;
    *)          ZEPA_BIN="$ROOT_DIR/native/target/release/zepa" ;;
  esac
fi

if [[ -n "${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-}}" ]]; then
  ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-}}"
fi

if [ ! -x "$ZEPA_BIN" ]; then
  printf 'missing zepa binary: %s\n' "$ZEPA_BIN" >&2
  exit 2
fi

if (($# == 0)); then
  set -- \
    bootstrap/fixtures/lexer/basic.zp \
    bootstrap/fixtures/lexer/unicode.zp \
    bootstrap/fixtures/lexer/operators.zp \
    bootstrap/fixtures/lexer/delimiters.zp \
    bootstrap/fixtures/diagnostics/invalid_character.zp \
    bootstrap/fixtures/diagnostics/integer_overflow.zp \
    bootstrap/fixtures/diagnostics/unterminated_string.zp
fi

for fixture in "$@"; do
  case "$fixture" in
    bootstrap/fixtures/lexer/basic.zp)
      expected=bootstrap/fixtures/lexer/basic.tokens.json
      mode=tokens
      ;;
    bootstrap/fixtures/lexer/unicode.zp)
      expected=bootstrap/fixtures/lexer/unicode.tokens.json
      mode=tokens
      ;;
    bootstrap/fixtures/lexer/operators.zp)
      expected=bootstrap/fixtures/lexer/operators.tokens.json
      mode=tokens
      ;;
    bootstrap/fixtures/lexer/delimiters.zp)
      expected=bootstrap/fixtures/lexer/delimiters.tokens.json
      mode=tokens
      ;;
    bootstrap/fixtures/diagnostics/invalid_character.zp)
      expected=bootstrap/fixtures/diagnostics/invalid_character.json
      mode=diagnostics
      ;;
    bootstrap/fixtures/diagnostics/integer_overflow.zp)
      expected=bootstrap/fixtures/diagnostics/integer_overflow.json
      mode=diagnostics
      ;;
    bootstrap/fixtures/diagnostics/unterminated_string.zp)
      expected=bootstrap/fixtures/diagnostics/unterminated_string.json
      mode=diagnostics
      ;;
    *)
      printf 'unsupported B1 fixture: %s\n' "$fixture" >&2
      exit 2
      ;;
  esac

  [[ -f "$fixture" && -f "$expected" ]] || {
    printf 'missing B1 fixture or expected artifact: %s\n' "$fixture" >&2
    exit 2
  }

  runner=$(mktemp "$ROOT_DIR/.zepa-b1-runner.XXXXXX.zp")
  runner_rel=$(basename "$runner")
  output=$(mktemp "${TMPDIR:-/tmp}/zepa-b1-output.XXXXXX")
  zepa_lexer_temp_files+=("$runner" "$output")
  # Use a quoted heredoc with a placeholder. The standalone run does the
  # `sed` substitution below; the aggregate runner picks up the literal
  # `__FIXTURE__` form, which still triggers a read_text error but cleanly
  # rather than referencing an undefined $fixture variable.
  cat > "$runner" <<'EOF'
import "bootstrap/b1/lexer.zp"
let source = read_text("__FIXTURE__")
say lex(source, "__FIXTURE__")
EOF
  sed "s|__FIXTURE__|$fixture|g" "$runner" > "$runner.tmp" && mv "$runner.tmp" "$runner"
  if ! "$ZEPA_BIN" "$runner_rel" > "$output"; then
    exit 1
  fi
  if ! cmp "$output" "$expected"; then
    normalized_output=$(mktemp)
    normalized_expected=$(mktemp)
    python3 - "$output" "$expected" "$normalized_output" "$normalized_expected" <<'PY'
import json
import pathlib
import sys

def normalize_source_name(source_name):
    if not isinstance(source_name, str):
        return source_name
    source_name = source_name.replace("\\", "/")
    if source_name.startswith("/"):
        parts = source_name.split("/")
        if "bootstrap" in parts:
            idx = parts.index("bootstrap")
            source_name = "/".join(parts[idx:])
    return source_name

def normalize_paths(obj):
    if isinstance(obj, dict):
        for key, value in obj.items():
            if key == "source_name":
                obj[key] = normalize_source_name(value)
            else:
                normalize_paths(value)
    elif isinstance(obj, list):
        for item in obj:
            normalize_paths(item)

output_path = pathlib.Path(sys.argv[1])
expected_path = pathlib.Path(sys.argv[2])
normalized_output_path = pathlib.Path(sys.argv[3])
normalized_expected_path = pathlib.Path(sys.argv[4])

output_data = json.loads(output_path.read_text(encoding="utf-8"))
expected_data = json.loads(expected_path.read_text(encoding="utf-8"))
normalize_paths(output_data)
normalize_paths(expected_data)
normalized_output_path.write_text(json.dumps(output_data, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
normalized_expected_path.write_text(json.dumps(expected_data, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
PY
    if cmp -s "$normalized_output" "$normalized_expected"; then
      printf 'B1 lexer differential passed: %s (%s)\n' "$fixture" "$mode"
    else
      printf 'B1 lexer differential mismatch: %s\n' "$fixture" >&2
      exit 1
    fi
    rm -f "$normalized_output" "$normalized_expected"
  else
    printf 'B1 lexer passed: %s (%s)\n' "$fixture" "$mode"
  fi
done
