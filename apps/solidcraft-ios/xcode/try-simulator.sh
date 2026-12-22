#!/bin/sh
# Starts the simulator build on an 11-inch iPad and fails when it does not stay up. Pictures of the
# screen and the app's log go into the folder given.
set -eu
out=${1:?usage: try-simulator.sh <folder>}
mkdir -p "$out"
here=$(cd "$(dirname "$0")" && pwd)
app="$here/build/derived/Build/Products/Release-iphonesimulator/PencilCAD.app"
bundle=io.github.frinaldi69.pencilcad

device=$(xcrun simctl list devices available | grep -E 'iPad Pro 11|iPad Pro \(11|iPad Air 11' | head -1 | grep -oE '[0-9A-F-]{36}')
xcrun simctl boot "$device" || true
xcrun simctl bootstatus "$device" -b
xcrun simctl install "$device" "$app"
pid=$(xcrun simctl launch --stdout="$PWD/$out/stdout.txt" --stderr="$PWD/$out/stderr.txt" "$device" "$bundle" | awk '{print $NF}')
for at in 20 40 60; do
    sleep 20
    xcrun simctl io "$device" screenshot "$out/after-$at.png"
done
documents="$(xcrun simctl get_app_container "$device" "$bundle" data)/Documents"
cp "$documents"/*.txt "$out"/ 2>/dev/null || true
cp ~/Library/Logs/DiagnosticReports/PencilCAD*.ips "$out"/ 2>/dev/null || true
tail -40 "$out/stderr.txt" || true
# A simulator app is an ordinary process of the Mac.
kill -0 "$pid" || { echo "PencilCAD is not running any more" >&2; cat "$out"/*.txt >&2; exit 1; }
