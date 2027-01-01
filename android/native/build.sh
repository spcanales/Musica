#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
out=$1
ndk=$2
case "$(uname -s)" in
    Darwin) host=darwin-x86_64 ;;
    Linux) host=linux-x86_64 ;;
    *) echo "Se necesita macOS o Linux." >&2; exit 1 ;;
esac
mkdir -p "$out/jni/arm64-v8a"
args=()
if [[ -n "${MUSICA_ANDROID_SYSROOT:-}" ]]; then args+=(--sysroot "$MUSICA_ANDROID_SYSROOT"); fi
rustc --edition=2021 --target aarch64-linux-android "${args[@]}" --crate-type staticlib \
    -C opt-level=3 -C panic=abort -C relocation-model=pic mix.rs -o "$out/libmix.a"
"$ndk/toolchains/llvm/prebuilt/$host/bin/aarch64-linux-android26-clang" \
    -O3 -fPIC -shared bridge.c "$out/libmix.a" -ldl -lm -llog \
    -Wl,-z,max-page-size=16384,--exclude-libs,ALL,--gc-sections,--no-undefined -s -o "$out/jni/arm64-v8a/libmusica.so"
