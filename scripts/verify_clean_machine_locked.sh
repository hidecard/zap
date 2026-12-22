#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
NATIVE_DIR="$ROOT/native"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

cargo build --manifest-path "$NATIVE_DIR/Cargo.toml" --release --locked >/dev/null
cargo test --manifest-path "$NATIVE_DIR/Cargo.toml" cache_write_and_verification_use_checksum_path --locked >/dev/null
cargo test --manifest-path "$NATIVE_DIR/Cargo.toml" --bin zepa lockfile_security_tests --locked >/dev/null
ZEPA="$NATIVE_DIR/target/release/zepa"
PROJECT="$WORK/project"
CLEAN="$WORK/clean"
mkdir -p "$PROJECT" "$CLEAN"

cat > "$PROJECT/zepa.toml" <<'MANIFEST'
[package]
name = "clean-machine-fixture"
version = "1.0.0"
main = "main.zp"

[dependencies]
MANIFEST
cat > "$PROJECT/main.zp" <<'PROGRAM'
say "clean machine locked fixture"
PROGRAM

(
  cd "$PROJECT"
  "$ZEPA" lock >/tmp/zepa-clean-lock.out
  "$ZEPA" install --locked >/tmp/zepa-clean-install.out
  "$ZEPA" build --locked >/tmp/zepa-clean-build.out
)
grep -Fq 'installed 0 locked dependencies' /tmp/zepa-clean-install.out
grep -Fq 'built Zepa project' /tmp/zepa-clean-build.out

cp -a "$PROJECT/." "$CLEAN/"
(
  cd "$CLEAN"
  env -u ZEPA_REGISTRY_INDEX -u ZAP_REGISTRY_INDEX -u ZEPA_CACHE_DIR -u ZAP_CACHE_DIR -u ZEPA_OFFLINE -u ZAP_OFFLINE \
    "$ZEPA" install --locked >/tmp/zepa-clean-copy-install.out
  env -u ZEPA_REGISTRY_INDEX -u ZAP_REGISTRY_INDEX -u ZEPA_CACHE_DIR -u ZAP_CACHE_DIR -u ZEPA_OFFLINE -u ZAP_OFFLINE \
    "$ZEPA" build --locked >/tmp/zepa-clean-copy-build.out
)
grep -Fq 'installed 0 locked dependencies' /tmp/zepa-clean-copy-install.out
grep -Fq 'built Zepa project' /tmp/zepa-clean-copy-build.out

cp "$CLEAN/zepa.lock" "$WORK/zepa.lock.valid"
printf '%s\n' '# tampered' >> "$CLEAN/zepa.lock"
if (cd "$CLEAN" && "$ZEPA" install --locked >/tmp/zepa-clean-tampered.out 2>&1); then
  echo 'expected tampered lockfile rejection did not occur' >&2
  exit 1
fi
grep -Fq 'zepa.lock:' /tmp/zepa-clean-tampered.out

cp "$WORK/zepa.lock.valid" "$CLEAN/zepa.lock"
(cd "$CLEAN" && "$ZEPA" install --locked >/tmp/zepa-clean-restored.out)
grep -Fq 'installed 0 locked dependencies' /tmp/zepa-clean-restored.out

echo 'clean-machine locked verification passed'
