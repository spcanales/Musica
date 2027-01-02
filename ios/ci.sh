#!/bin/bash
# Build both Rust targets, then compile the exact project distributed to users.
set -euo pipefail
cd "$(dirname "$0")/.."
version=${1:?Falta la versión}
build=${2:?Falta el número de compilación}
test "$(uname -m)" = arm64
out=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/musica-ios.XXXXXXXX")
trap 'rm -rf "$out"' EXIT
xcodebuild -version
rustc --edition=2021 --test ios/Native/DSP.rs -o "$out/tests"
"$out/tests"

for target in aarch64-apple-ios aarch64-apple-ios-sim; do
  rustc --edition=2021 --target "$target" --crate-type staticlib -C opt-level=3 \
    -C panic=abort -C debuginfo=0 ios/Native/DSP.rs -o "$out/$target.a"
done

python3 ios/package.py "$version" "$build" "$out"
(cd dist && shasum -a 256 -c Musica-iOS-Xcode.zip.sha256)
ditto -x -k dist/Musica-iOS-Xcode.zip "$out/verify"
cd "$out/verify/Musica para iPhone/ios"
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
  shasum -a 256 -c "Prebuilt/$target.sha256"
done

for sdk in iphoneos iphonesimulator; do
  dest=iOS
  if [[ "$sdk" == iphonesimulator ]]; then dest='iOS Simulator'; fi
  xcodebuild -quiet -project Musica.xcodeproj -scheme Musica -configuration Release \
    -destination "generic/platform=$dest" -derivedDataPath "$out/build" \
    CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO build
  app="$out/build/Build/Products/Release-$sdk/Musica.app"
  test "$(lipo -archs "$app/Musica")" = arm64
  test "$(plutil -extract DTPlatformName raw "$app/Info.plist")" = "$sdk"
  test "$(plutil -extract CFBundleShortVersionString raw "$app/Info.plist")" = "${version%%-*}"
  test "$(plutil -extract CFBundleVersion raw "$app/Info.plist")" = "$build"
  test ! -e "$app/embedded.mobileprovision"
  cmp ../LICENSE "$app/LICENSE"
  echo "Musica $version para $sdk ARM64 verificada"
done
