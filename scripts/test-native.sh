#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../src-tauri/native"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
swiftc -swift-version 5 SMCKit/*.swift Sensors.swift Display.swift Login.swift Helper/Controller.swift Tests/main.swift -o "$work/tests"
"$work/tests" "$@"
plutil -lint Helper/com.phucle.aryber.fans.plist
swiftc -swift-version 5 -target x86_64-apple-macosx13.0 SMCKit/*.swift Sensors.swift Helper/*.swift -o "$work/AryberFans"
