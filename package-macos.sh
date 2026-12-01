#!/bin/sh
set -eu

cd "$(dirname "$0")"
PROJECT="$PWD"
if [ "$(uname -s)" != Darwin ]; then
    echo "BitmapFontCraft’ın macOS paketi bir Mac üzerinde oluşturulur." >&2
    exit 1
fi

HOST="$(cd "${STUDIOCRAFT_PATH:-$PROJECT/../studiocraft-launcher}/app" && pwd)"
if [ -x "$HOST/target/toolchain/cargo/bin/cargo" ]; then
    export RUSTUP_HOME="$HOST/target/toolchain/rustup"
    export CARGO_HOME="$HOST/target/toolchain/cargo"
    PATH="$CARGO_HOME/bin:$PATH"
fi
export PATH="$PATH:$HOME/.local/node/bin:$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin"
export MACOSX_DEPLOYMENT_TARGET=14.0

DIST="$PROJECT/dist"
mkdir -p "$DIST"
STAGING="$(mktemp -d "$DIST/.package.XXXXXXXX")"
trap 'rm -rf "$STAGING"' EXIT

VERSION="$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' Info.plist)"
BUNDLE="$STAGING/BitmapFontCraft.app"
mkdir -p "$BUNDLE/Contents/MacOS" "$BUNDLE/Contents/Resources/CraftApps"
node "$PROJECT/build.mjs" "$BUNDLE/Contents/Resources/CraftApps/bitmapfontcraft-web-$VERSION"
cargo build --manifest-path "$HOST/Cargo.toml" --target-dir "$HOST/target" --locked --release
cp "$HOST/target/release/studiocraft" "$BUNDLE/Contents/MacOS/bitmapfontcraft"
cp Info.plist "$BUNDLE/Contents/Info.plist"
codesign --force --sign - "$BUNDLE"
codesign --verify --strict "$BUNDLE"

if [ -d "$DIST/BitmapFontCraft.app" ]; then
    mv "$DIST/BitmapFontCraft.app" "$STAGING/previous.app"
fi
mv "$BUNDLE" "$DIST/BitmapFontCraft.app"
echo "$DIST/BitmapFontCraft.app"
