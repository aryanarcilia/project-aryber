#!/bin/bash
# Optional hardware qualification bundle. Does not install or start a service.
set -euo pipefail
cd "$(dirname "$0")/../src-tauri"
: "${ARYBER_SIGN_IDENTITY:?Specify the Apple code signing identity for this test build}"
src=target/release/bundle/macos/Aryber.app
test -d "$src" || { echo "Build the macOS app first."; exit 1; }
out=$(mktemp -d "$PWD/target/qualification.XXXXXX")
bundle="$out/Aryber.app"
ditto "$src" "$bundle"
id=com.phucle.aryber.fans
mkdir -p "$bundle/Contents/Library/LaunchDaemons"
cp "native/Helper/$id.plist" "$bundle/Contents/Library/LaunchDaemons/"
helper="$bundle/Contents/MacOS/AryberFans"
swiftc -O -swift-version 5 -target x86_64-apple-macosx13.0 native/SMCKit/*.swift native/Sensors.swift native/Helper/*.swift -o "$helper"
codesign --force --options runtime --sign "$ARYBER_SIGN_IDENTITY" --identifier "$id" "$helper"
codesign --force --options runtime --sign "$ARYBER_SIGN_IDENTITY" "$bundle"
codesign --verify --strict --deep "$bundle"
codesign --display --verbose=4 "$bundle" 2>&1 | grep -E '^TeamIdentifier=[A-Z0-9]{10}$'
echo "$bundle"
