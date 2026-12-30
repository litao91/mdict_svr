#!/bin/sh
# Build a locally signed app and a ZIP that preserves its macOS metadata.
set -eu

if [ "$(uname -s)" != Darwin ]; then
    echo "Run this script on macOS with Rust and Xcode installed." >&2
    exit 1
fi

cd "$(dirname "$0")/../.."
target_dir="${CARGO_TARGET_DIR:-target}"
release="$target_dir/release"
plutil -lint mdict_client/packaging/Info.plist
cargo build --locked --release -p mdict_client --target-dir "$target_dir"

# Create a fresh bundle so stale files from previous builds cannot be signed.
stage=$(mktemp -d "$release/.mdict.XXXXXX")
trap 'rm -rf "$stage"' EXIT
bundle="$stage/MDict.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
install -m 644 mdict_client/assets/mdict.icns "$bundle/Contents/Resources/mdict.icns"
install -m 644 mdict_client/packaging/Info.plist "$bundle/Contents/Info.plist"
install -m 755 "$release/mdict_client" "$bundle/Contents/MacOS/mdict_client"
codesign --force --sign - "$bundle"
codesign --verify --strict --verbose=2 "$bundle"
ditto -c -k --keepParent "$bundle" "$stage/MDict-macOS.zip"

if [ -d "$release/MDict.app" ]; then
    mv "$release/MDict.app" "$stage/previous.app"
fi
mv "$bundle" "$release/MDict.app"
mv "$stage/MDict-macOS.zip" "$release/MDict-macOS.zip"
printf 'Created %s\n' "$release/MDict.app" "$release/MDict-macOS.zip"
