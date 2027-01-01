#!/bin/bash
# Builds an unsigned Playdoc.ipa, and a Simulator copy for a launch check. Needs macOS with Xcode.
set -euo pipefail
cd "$(dirname "$0")/.."
out=ios/build
rm -rf "$out"

bundle() {   # sdk, target triple, output folder
  local app="$3/Playdoc.app"
  mkdir -p "$app"
  xcrun -sdk "$1" swiftc -target "$2" -parse-as-library -swift-version 5 -O ios/App.swift -o "$app/Playdoc"
  cp ios/Info.plist "$app/"
  cp -R web "$app/web"      # the deck: the page with its styles and scripts
  sips -z 120 120 assets/icon.png --out "$app/icon60@2x.png" >/dev/null
  sips -z 180 180 assets/icon.png --out "$app/icon60@3x.png" >/dev/null
}

bundle iphoneos arm64-apple-ios17.0 "$out/Payload"
(cd "$out" && zip -qr Playdoc.ipa Payload)
bundle iphonesimulator "$(uname -m)-apple-ios17.0-simulator" "$out/sim"
