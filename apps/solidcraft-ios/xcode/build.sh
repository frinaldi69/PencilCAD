#!/bin/sh
# Builds PencilCAD.app for one SDK: `build.sh iphoneos` or `build.sh iphonesimulator`.
# Needs Xcode, XcodeGen and the Rust target. Not signed: sign it when installing.
# A second argument, `rust` or `app`, does only that half: the Rust library, or the app around it.
# `rust` also runs on Linux, with clang.
set -eu
sdk=${1:?usage: build.sh iphoneos|iphonesimulator [rust|app]}
half=${2:-all}
case $sdk in
iphoneos) arch=arm64 target=aarch64-apple-ios destination='generic/platform=iOS' action=build ;;
iphonesimulator)
    # The simulator runs the Mac's own kind of code. With the app comes what uses it there
    # (try-simulator.sh).
    arch=${SIMULATOR_ARCH:-$(uname -m)} destination='generic/platform=iOS Simulator' action=build-for-testing
    if [ "$arch" = arm64 ]; then target=aarch64-apple-ios-sim; else target=x86_64-apple-ios; fi
    ;;
*) echo "unknown SDK: $sdk" >&2; exit 2 ;;
esac
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
profile=${RUST_PROFILE:-ipados}
# The C and C++ in the tree and the app are built for the same oldest iOS (project.yml).
export IPHONEOS_DEPLOYMENT_TARGET=17.0

if [ "$half" != app ]; then
    cd "$root"
    if [ "$(uname -s)" = Linux ]; then
        # All of the library is Rust but ring's C and assembly, which clang builds for iOS without
        # Apple's SDK: linux/include has the two system headers ring still asks for.
        export SDKROOT="$root/apps/solidcraft-ios/linux"
        triple=$(echo "$target" | tr - _)
        export "CC_$triple=clang" "CFLAGS_$triple=-nostdlibinc -DRING_CORE_NOSTDLIBINC=1 -I$SDKROOT/include"
    fi
    cargo rustc --locked -p solidcraft-ios --lib --crate-type staticlib --profile "$profile" --target "$target"
fi
if [ "$half" = rust ]; then exit; fi

# The icon catalog, from the one picture in assets/.
rm -rf "$here/build/Assets.xcassets"
mkdir -p "$here/build/Assets.xcassets"
echo '{"info":{"author":"xcode","version":1}}' >"$here/build/Assets.xcassets/Contents.json"
icon="$root/assets/icons/app/ios/icon-1024.png"
appicon=
if [ -f "$icon" ]; then
    set="$here/build/Assets.xcassets/AppIcon.appiconset"
    mkdir -p "$set"
    cp "$icon" "$set/icon-1024.png"
    echo '{"images":[{"filename":"icon-1024.png","idiom":"universal","platform":"ios","size":"1024x1024"}],"info":{"author":"xcode","version":1}}' >"$set/Contents.json"
    appicon=AppIcon
fi

cd "$here"
xcodegen generate --spec project.yml
# The workflow's builds are numbered, so that two of them can be told apart.
xcodebuild -project PencilCAD.xcodeproj -scheme PencilCAD -configuration Release \
    -sdk "$sdk" -destination "$destination" -derivedDataPath build/derived \
    ARCHS="$arch" RUST_TARGET="$target" RUST_PROFILE="$profile" ASSETCATALOG_COMPILER_APPICON_NAME="$appicon" \
    CURRENT_PROJECT_VERSION="${GITHUB_RUN_NUMBER:-1}" "$action"
echo "$here/build/derived/Build/Products/Release-$sdk/PencilCAD.app"
