#!/usr/bin/env bash
set -euo pipefail

USER_BIN="${ZEPA_INSTALL_DIR:-${ZAP_INSTALL_DIR:-$HOME/.local/bin}}"
TARGET="$USER_BIN/zepa"
LEGACY_TARGET="$USER_BIN/zap"

if [ -e "$TARGET" ]; then
  rm -f "$TARGET"
  echo "Removed Zepa binary: $TARGET"
else
  echo "Zepa binary not installed at $TARGET"
fi

# Remove the pre-rename binary too, if an old install left one behind.
if [ -e "$LEGACY_TARGET" ]; then
  rm -f "$LEGACY_TARGET"
  echo "Removed legacy Zap binary: $LEGACY_TARGET"
fi

shell_quote() {
  local value="$1"
  value=${value//\'/\'\\\'\'}
  printf "'%s'" "$value"
}

remove_path() {
  local file="$1"
  [ -f "$file" ] || return 0
  local marker="# Zepa CLI: $USER_BIN"
  local path_line="export PATH=$(shell_quote "$USER_BIN"):\"\$PATH\""
  local temp="${file}.zepa-tmp.$$"
  awk -v marker="$marker" -v path_line="$path_line" '
    $0 == marker {
      if (getline next_line > 0) {
        if (next_line != path_line) {
          print $0
          print next_line
        }
      } else {
        print $0
      }
      next
    }
    { print }
  ' "$file" > "$temp"
  if mode=$(stat -c '%a' "$file" 2>/dev/null); then
    chmod "$mode" "$temp"
  else
    mode=$(stat -f '%Lp' "$file")
    chmod "$mode" "$temp"
  fi
  mv "$temp" "$file"
}

remove_legacy_path() {
  local file="$1"
  [ -f "$file" ] || return 0
  local marker="# Zap CLI: $USER_BIN"
  local path_line="export PATH=$(shell_quote "$USER_BIN"):\"\$PATH\""
  local temp="${file}.zepa-tmp.$$"
  awk -v marker="$marker" -v path_line="$path_line" '
    $0 == marker {
      if (getline next_line > 0) {
        if (next_line != path_line) {
          print $0
          print next_line
        }
      } else {
        print $0
      }
      next
    }
    { print }
  ' "$file" > "$temp"
  if mode=$(stat -c '%a' "$file" 2>/dev/null); then
    chmod "$mode" "$temp"
  else
    mode=$(stat -f '%Lp' "$file")
    chmod "$mode" "$temp"
  fi
  mv "$temp" "$file"
}

case "${SHELL##*/}" in
  zsh) remove_path "$HOME/.zshrc"; remove_legacy_path "$HOME/.zshrc" ;;
  *) remove_path "$HOME/.bashrc"; remove_legacy_path "$HOME/.bashrc" ;;
esac

echo "Zepa uninstall completed."
