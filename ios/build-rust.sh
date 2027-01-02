#!/bin/bash
set -euo pipefail
cd "$SRCROOT"
case "$PLATFORM_NAME" in
  iphoneos) triple=aarch64-apple-ios ;;
  iphonesimulator) triple=aarch64-apple-ios-sim ;;
  *) exit 1 ;;
esac
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
mkdir -p "$DERIVED_FILE_DIR"
# The local installation kit contains ARM64 archives from the same Rust sources.
# Regenerate the library when a source or its archive changes.
if [[ -f "Prebuilt/$triple.sha256" ]] && shasum -a 256 -c "Prebuilt/$triple.sha256" >/dev/null; then
  cp "Prebuilt/$triple.a" "$DERIVED_FILE_DIR/libMusicaDSP.a"
  exit 0
fi
if ! command -v rustc >/dev/null || [[ ! -d "$(rustc --print sysroot)/lib/rustlib/$triple/lib" ]]; then
  echo "error: Falta Rust para $triple. Usa rustup target add $triple" >&2
  exit 1
fi
rustc --target "$triple" --edition=2021 --crate-type staticlib \
  -C opt-level=3 -C panic=abort -C debuginfo=0 Native/DSP.rs -o "$DERIVED_FILE_DIR/libMusicaDSP.a"
