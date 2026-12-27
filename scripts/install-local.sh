#!/bin/bash
# Build and install a personal Aryber build and its fan helper on this Mac. No Apple certificate needed.
# Usage: ./scripts/install-local.sh [--uninstall | --check]
set -euo pipefail
cd "$(dirname "$0")/../src-tauri"
id=com.phucle.aryber.fans
app=/Applications/Aryber.app
tool=/Library/PrivilegedHelperTools/$id
daemon=/Library/LaunchDaemons/$id.plist
mode=${1:-install}
case "$mode" in install|--uninstall|--check) ;; *) echo "Usage: $0 [--uninstall | --check]"; exit 2 ;; esac

stop_helper() {
  # SIGTERM makes the helper return its fans to automatic mode before it exits.
  if launchctl print "system/$id" >/dev/null 2>&1; then
    sudo launchctl bootout "system/$id" || true
    for _ in {1..50}; do
      launchctl print "system/$id" >/dev/null 2>&1 || return 0
      sleep 0.2
    done
    echo "The fan helper did not stop."; exit 1
  fi
}

if [[ $mode != --check ]] && pgrep -x aryber >/dev/null; then echo "Quit Aryber first."; exit 1; fi

if [[ $mode == --uninstall ]]; then
  stop_helper
  sudo rm -f "$daemon" "$tool"
  echo "Fan helper removed. $app was kept."
  exit 0
fi

src=target/release/bundle/macos/Aryber.app
[[ $(sysctl -n hw.model) == MacBookPro16,2 ]] || { echo "Fan control only supports MacBookPro16,2."; exit 1; }
[[ $(sw_vers -productVersion | cut -d. -f1) -ge 13 ]] || { echo "Fan control needs macOS 13 or newer."; exit 1; }
if [[ $mode == install ]]; then (cd .. && yarn mac:build:app); fi
[[ -d $src ]] || { echo "Run yarn mac:build:app first."; exit 1; }
codesign --verify --deep --strict "$src"
hash=$(codesign -dvvv "$src" 2>&1 | sed -n 's/^CDHash=//p')
[[ $hash =~ ^[0-9a-f]{40}$ ]] || { echo "Could not read the app's code hash."; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
swiftc -O -swift-version 5 -target x86_64-apple-macosx13.0 \
  native/SMCKit/*.swift native/Sensors.swift native/Helper/*.swift -o "$work/helper"
codesign --force --options runtime --sign - --identifier "$id" "$work/helper"
cp "native/Helper/$id.plist" "$work/daemon.plist"
plutil -remove BundleProgram "$work/daemon.plist"
plutil -insert ProgramArguments -json "[\"$tool\",\"--client\",\"$hash\"]" "$work/daemon.plist"
plutil -lint "$work/daemon.plist"
if [[ $mode == --check ]]; then plutil -p "$work/daemon.plist"; echo "Check passed. Nothing was installed."; exit 0; fi

if [[ -e $app && $(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist") != com.phucle.aryber ]]; then
  echo "$app is a different app."; exit 1
fi
echo "Installing Aryber and its fan helper. macOS asks for your password."
stop_helper
ditto "$src" "$work/Aryber.app"
rm -rf "$app"
mv "$work/Aryber.app" "$app"
sudo mkdir -p /Library/PrivilegedHelperTools
sudo install -o root -g wheel -m 755 "$work/helper" "$tool"
sudo install -o root -g wheel -m 644 "$work/daemon.plist" "$daemon"
sudo launchctl bootstrap system "$daemon"
echo "Installed. Open $app, then go to Fan Control."
