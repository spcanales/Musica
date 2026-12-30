#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -m)" == arm64 ]] || { echo "Requiere Apple Silicon"; exit 1; }
export CLANG_MODULE_CACHE_PATH="$PWD/target/module-cache"
cargo build --locked --release -j 6
app="dist/Musica.app"
resources="$app/Contents/Resources"
mkdir -p "$app/Contents/MacOS" "$resources" target/Musica.iconset
install -m 755 target/release/musica "$app/Contents/MacOS/Musica"
if [[ ! -f target/stream/data/bin/yt-dlp ]]; then
    MUSICA_HOME="$PWD/target/stream" target/release/musica --debug-update
fi
if [[ -f target/stream/data/bin/yt-dlp ]]; then
    mkdir -p "$app/Contents/Helpers"
    codesign --verify target/stream/data/bin/yt-dlp
    install -m 755 target/stream/data/bin/yt-dlp "$app/Contents/Helpers/yt-dlp"
fi
cp macos/stream_worker.py "$resources/"
mkdir -p "$resources/runtime"
cp macos/runtime/*.whl "$resources/runtime/"
cp macos/Info.plist "$app/Contents/"
cp LICENSE assets/themes/LICENSES.txt "$resources/"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" assets/Musica.png --out "target/Musica.iconset/icon_${size}x${size}.png" >/dev/null
    sips -z "$((size*2))" "$((size*2))" assets/Musica.png --out "target/Musica.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns target/Musica.iconset -o "$resources/Musica.icns"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --deep --strict --verbose=2 "$app"
ditto -c -k --keepParent "$app" dist/Musica-arm64.zip
