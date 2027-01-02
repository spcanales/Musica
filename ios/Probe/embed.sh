#!/bin/bash
set -eo pipefail
[[ "$PLATFORM_NAME" == iphoneos && "$CONFIGURATION" == Debug ]]
root="$(cd "$SRCROOT/../../../.." && pwd)"
lab="$(cd "$SRCROOT/../.." && pwd)"
python="$lab/Python.xcframework"
bundle="$CODESIGNING_FOLDER_PATH"
framework="$bundle/Frameworks/Python.framework"
mkdir -p "$framework"
cp "$python/ios-arm64/Python.framework/"{Info.plist,Python} "$framework/"
codesign --force --sign "$EXPANDED_CODE_SIGN_IDENTITY" --timestamp=none "$framework"
source "$python/build/utils.sh"
install_python ../../Python.xcframework
packages="$bundle/python/lib/python3.14/site-packages"
mkdir -p "$packages"
for wheel in "$root"/macos/runtime/*.whl; do
  unzip -qo "$wheel" -d "$packages"
done
cp "$root/ios/Probe/musica_stream.py" "$packages/"
