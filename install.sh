#!/usr/bin/env bash
set -euo pipefail

# Standalone Zepa native installer.
# Release archive ထဲတွင် bin/zepa binary ပါလျှင် တိုက်ရိုက် install လုပ်သည်။
# Binary package မှ install လုပ်သောအခါ အပို development toolchain မလိုပါ။ Source build သည် explicit opt-in ဖြစ်သည်။
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
USER_BIN="${ZEPA_INSTALL_DIR:-${ZAP_INSTALL_DIR:-$HOME/.local/bin}}"
BINARY="${SCRIPT_DIR}/bin/zepa"

if [ ! -x "$BINARY" ]; then
  if [ "${ZEPA_BUILD_FROM_SOURCE:-${ZAP_BUILD_FROM_SOURCE:-0}}" = "1" ] && command -v cargo >/dev/null 2>&1; then
    echo "Building Zepa native runtime from source..."
    cargo build --release --locked --manifest-path "$SCRIPT_DIR/native/Cargo.toml"
    BINARY="$SCRIPT_DIR/native/target/release/zepa"
  else
    echo "Prebuilt Zepa binary မတွေ့ပါ။ Official binary release archive ကို download လုပ်ပါ။" >&2
    echo "Source build လုပ်လိုပါက ZEPA_BUILD_FROM_SOURCE=1 (legacy ZAP_BUILD_FROM_SOURCE လည်း ရသည်) သတ်မှတ်ပြီး Rust toolchain လိုအပ်ပါသည်။" >&2
    exit 1
  fi
fi

mkdir -p "$USER_BIN"
install -m 0755 "$BINARY" "$USER_BIN/zepa"

shell_quote() {
  local value="$1"
  value=${value//\'/\'\\\'\'}
  printf "'%s'" "$value"
}

add_path() {
  local file="$1"
  local path_literal
  path_literal=$(shell_quote "$USER_BIN")
  touch "$file"
  if ! grep -Fqx "# Zepa CLI: $USER_BIN" "$file"; then
    printf '\n# Zepa CLI: %s\nexport PATH=%s:"$PATH"\n' "$USER_BIN" "$path_literal" >> "$file"
  fi
}

case "${SHELL##*/}" in
  zsh) add_path "$HOME/.zshrc" ;;
  *) add_path "$HOME/.bashrc" ;;
esac

export PATH="$USER_BIN:$PATH"
echo "Zepa native installed globally: $("$USER_BIN/zepa" --version)"
echo "Standalone Zepa ကို install လုပ်ပြီးပါပြီ။ Terminal အသစ်ဖွင့်ပြီး မည်သည့် folder မှာမဆို 'zepa file.zp' ဟု run လုပ်နိုင်ပါသည်။"
if ! command -v zepa >/dev/null 2>&1; then
  echo "Current shell အတွက်: export PATH=\"$USER_BIN:\$PATH\""
fi
