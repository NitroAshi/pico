#!/usr/bin/env bash
set -euo pipefail

binary=$1
image=$2
resources=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
scratch=$(mktemp -d)
mounted=false
cleanup() {
    if "$mounted"; then
        hdiutil detach "$scratch/mount" -quiet || return
    fi
    rm -rf -- "$scratch"
}
trap cleanup EXIT

test "$(lipo "$binary" -archs)" = arm64

stage="$scratch/stage"
app="$stage/Island Flight.app"
iconset="$scratch/IslandFlight.iconset"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$iconset" "$scratch/mount"
install -m 755 "$binary" "$app/Contents/MacOS/flight-app"
install -m 644 "$resources/Info.plist" "$app/Contents/Info.plist"
# For a normal version tag, reflect the version being published in Finder.
if [[ ${GITHUB_REF_NAME:-} =~ ^v([0-9]+\.[0-9]+\.[0-9]+)([-+].*)?$ ]]; then
    version=${BASH_REMATCH[1]}
    for key in CFBundleShortVersionString CFBundleVersion; do
        plutil -replace "$key" -string "$version" "$app/Contents/Info.plist"
    done
fi
plutil -lint "$app/Contents/Info.plist"

for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$resources/IslandFlight.png" --out "$iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" "$resources/IslandFlight.png" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/IslandFlight.icns"
codesign --force --deep --sign - "$app"

ln -s /Applications "$stage/Applications"
hdiutil create -ov -volname "Island Flight" -srcfolder "$stage" -format UDZO "$image"
hdiutil verify "$image"
hdiutil attach "$image" -readonly -nobrowse -mountpoint "$scratch/mount" -quiet
mounted=true

mounted_app="$scratch/mount/Island Flight.app"
test "$(readlink "$scratch/mount/Applications")" = /Applications
test -x "$mounted_app/Contents/MacOS/flight-app"
test -s "$mounted_app/Contents/Resources/IslandFlight.icns"
test "$(plutil -extract CFBundleExecutable raw "$mounted_app/Contents/Info.plist")" = flight-app
codesign --verify --deep --strict --verbose=2 "$mounted_app"
