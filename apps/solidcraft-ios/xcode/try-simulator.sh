#!/bin/sh
# Starts the simulator build on an 11-inch iPad and fails when it does not stay up, then uses it as
# fingers would (Fingers.swift). Pictures of the screen and the app's log go into the folder given.
set -eu
out=${1:?usage: try-simulator.sh <folder>}
mkdir -p "$out"
out=$(cd "$out" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
products="$here/build/derived/Build/Products"
bundle=io.github.frinaldi69.pencilcad
part=$(cd "$here/../../../crates/kernel-solidcore/tests/fixtures" && pwd)/nist_ctc_01_asme1_rd.stp

device=$(xcrun simctl list devices available | grep -E 'iPad Pro 11|iPad Pro \(11|iPad Air 11' | head -1 | grep -oE '[0-9A-F-]{36}')
xcrun simctl boot "$device" || true
xcrun simctl bootstatus "$device" -b
xcrun simctl install "$device" "$products/Release-iphonesimulator/PencilCAD.app"
pid=$(xcrun simctl launch --stdout="$out/stdout.txt" --stderr="$out/stderr.txt" "$device" "$bundle" | awk '{print $NF}')
for at in 20 40; do
    sleep 20
    xcrun simctl io "$device" screenshot "$out/start-$at.png"
done
tail -40 "$out/stderr.txt" || true
failed=0
# A simulator app is an ordinary process of the Mac.
kill -0 "$pid" || { echo "PencilCAD is not running any more" >&2; failed=1; }
# At rest it draws nothing, so its processor time should hardly grow.
echo "Processor time before and after ten seconds of rest:"
ps -o time= -p "$pid" || true
sleep 10
ps -o time= -p "$pid" || true

if [ "$failed" = 0 ]; then
    TEST_RUNNER_PICTURES="$out" TEST_RUNNER_PART="$part" xcodebuild test-without-building \
        -xctestrun "$(ls "$products"/*.xctestrun)" -destination "id=$device" -resultBundlePath "$here/build/fingers.xcresult" || failed=1
    # What iOS had on the screen where a button was missing (Fingers.swift).
    for text in "$out"/finger-*.txt; do
        if [ -f "$text" ]; then echo "$text"; cut -c1-300 "$text"; fi
    done
    echo 'What the app wrote where a person can find it:'
    find "$HOME/Library/Developer/CoreSimulator/Devices/$device/data" \( -name '*.sc' -o -name '*.stl' \) -exec ls -l {} + || true
    # Installed again, which moves its container: the start page still finds the recent designs. In
    # another language, too.
    xcrun simctl terminate "$device" "$bundle" || true
    xcrun simctl install "$device" "$products/Release-iphonesimulator/PencilCAD.app"
    xcrun simctl launch "$device" "$bundle" -AppleLanguages '(it)' -AppleLocale it_IT
    sleep 20
    xcrun simctl io "$device" screenshot "$out/installed-again.png"
fi
data=$(xcrun simctl get_app_container "$device" "$bundle" data)
echo "The app's container at the end: $data"
ls -la "$data/Library/Application Support/SolidCraft" "$data/Library/Application Support/SolidCraft/bookmarks" "$data/Documents" || true
documents="$data/Documents"
cp "$documents"/*.txt "$out"/ 2>/dev/null || true
cp ~/Library/Logs/DiagnosticReports/PencilCAD*.ips "$out"/ 2>/dev/null || true
if [ "$failed" = 1 ]; then cat "$out"/*.txt >&2; exit 1; fi
