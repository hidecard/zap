#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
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
runner=$(mktemp "$ROOT_DIR/.zepa-native-generic.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'ZEPA'
fn identity<T>(value: T) -> T:
    return value
fn wrap<T>(value: T) -> option<T>:
    return some(value)
fn peel<T>(items: list<T>, index: number) -> option<T>:
    if index == 0:
        return some(items[0])
    return peel(items, index - 1)
let numbers = identity([1, 2, 3])
let wrapped = wrap("zepa")
let recursive = peel(numbers, 2)
say numbers
say wrapped
say recursive
say unwrap(wrapped)
say unwrap(recursive)
ZEPA
cat > "$expected" <<'OUT'
[1, 2, 3]
Some(zepa)
Some(1)
zepa
1
OUT
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
cmp "$out" "$expected"
printf 'Native generic runtime gate passed: evaluator containers and recursive generic calls\n'
