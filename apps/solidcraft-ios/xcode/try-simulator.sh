#!/bin/sh
# Starts the simulator build on an 11-inch iPad, first as it comes and then with a STEP file to open,
# and fails when it does not stay up. Pictures of the screen and the app's log go into the folder
# given.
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
documents="$(xcrun simctl get_app_container "$device" "$bundle" data)/Documents"
mkdir -p "$documents"
cp "$here/../../../crates/kernel-solidcore/tests/fixtures/nist_ctc_01_asme1_rd.stp" "$documents/part.stp"

# start <name> [file]: a new start of the app, and pictures of it after 20 and 40 seconds.
start() {
    name=$1; shift
    pid=$(xcrun simctl launch --terminate-running-process --stdout="$PWD/$out/$name.stdout.txt" \
        --stderr="$PWD/$out/$name.stderr.txt" "$device" "$bundle" "$@" | awk '{print $NF}')
    for at in 20 40; do
        sleep 20
        xcrun simctl io "$device" screenshot "$out/$name-$at.png"
    done
    tail -40 "$out/$name.stderr.txt" || true
    # A simulator app is an ordinary process of the Mac.
    kill -0 "$pid" || { echo "PencilCAD is not running any more ($name)" >&2; stopped=1; }
}
stopped=0
start plain
start step "$documents/part.stp"
cp "$documents"/*.txt "$out"/ 2>/dev/null || true
cp ~/Library/Logs/DiagnosticReports/PencilCAD*.ips "$out"/ 2>/dev/null || true
if [ "$stopped" = 1 ]; then cat "$out"/*.txt >&2; exit 1; fi
