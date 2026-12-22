#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TARGET="${1:-x86_64-unknown-linux-gnu}"
if [[ -n "${ZEPA_VERSION:-${ZAP_VERSION:-}}" ]]; then
  VERSION="${ZEPA_VERSION:-$ZAP_VERSION}"
else
  VERSION="$(awk -F'"' '/^version = "/ { print $2; exit }' "$ROOT/native/Cargo.toml")"
fi
if [[ -z "$VERSION" ]]; then
  echo "Could not determine the package version from native/Cargo.toml" >&2
  exit 1
fi
case "$TARGET" in
  x86_64-unknown-linux-gnu) ARCHIVE="zepa-$VERSION-linux-x86_64.tar.gz"; BINARY="zepa" ;;
  aarch64-apple-darwin) ARCHIVE="zepa-$VERSION-macos-arm64.tar.gz"; BINARY="zepa" ;;
  x86_64-apple-darwin) ARCHIVE="zepa-$VERSION-macos-x86_64.tar.gz"; BINARY="zepa" ;;
  x86_64-pc-windows-msvc) ARCHIVE="zepa-$VERSION-windows-x86_64.zip"; BINARY="zepa.exe" ;;
  *) echo "Unsupported target: $TARGET" >&2; exit 2 ;;
esac
SOURCE="$ROOT/native/target/$TARGET/release/$BINARY"
if [ ! -f "$SOURCE" ]; then echo "Missing prebuilt binary: $SOURCE" >&2; echo "Build it before packaging or use the CI release workflow." >&2; exit 1; fi
DIST="$ROOT/dist/$TARGET"
PACKAGE="$DIST/zepa"
rm -rf "$DIST"
mkdir -p "$PACKAGE/bin"
cp "$SOURCE" "$PACKAGE/$BINARY"
if [ "$TARGET" != "x86_64-pc-windows-msvc" ]; then mv "$PACKAGE/$BINARY" "$PACKAGE/bin/zepa"; else mv "$PACKAGE/$BINARY" "$PACKAGE/bin/zepa.exe"; fi
if [ "$TARGET" = "x86_64-pc-windows-msvc" ]; then
  cp "$ROOT/install_windows.bat" "$ROOT/README.md" "$ROOT/README_MM.md" "$ROOT/LICENSE" "$ROOT/CHANGELOG.md" "$ROOT/CHANGELOG_EN.md" "$ROOT/CHANGELOG_MM.md" "$PACKAGE/"
  cp -R "$ROOT/assets" "$PACKAGE/"
  cp -R "$ROOT/docs" "$ROOT/examples" "$PACKAGE/"
else
  cp "$ROOT/install.sh" "$ROOT/uninstall.sh" "$ROOT/README.md" "$ROOT/README_MM.md" "$ROOT/LICENSE" "$ROOT/CHANGELOG.md" "$ROOT/CHANGELOG_EN.md" "$ROOT/CHANGELOG_MM.md" "$PACKAGE/"
  cp -R "$ROOT/assets" "$PACKAGE/"
  cp -R "$ROOT/docs" "$ROOT/examples" "$PACKAGE/"
fi
chmod 0755 "$PACKAGE/bin/$([ "$TARGET" = "x86_64-pc-windows-msvc" ] && echo zepa.exe || echo zepa)"
if [[ "$ARCHIVE" == *.zip ]]; then
  (cd "$DIST" && zip -qr "$ARCHIVE" zepa)
else
  (cd "$DIST" && tar -czf "$ARCHIVE" zepa)
fi
sha256sum "$DIST/$ARCHIVE" > "$DIST/$ARCHIVE.sha256"
python3 "$ROOT/scripts/validate_release_archive.py" "$DIST/$ARCHIVE"
echo "Created $DIST/$ARCHIVE"
cat "$DIST/$ARCHIVE.sha256"
