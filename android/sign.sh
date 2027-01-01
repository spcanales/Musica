#!/usr/bin/env bash
# Sign the already built APK without exposing signing credentials to Gradle.
set -euo pipefail
cd "$(dirname "$0")/.."
tools="${ANDROID_HOME:?}/build-tools/36.0.0"
keys="${MUSICA_SIGN_DIR:-$HOME/.android/musica}"
unsigned=android/app/build/outputs/apk/release/app-release-unsigned.apk
name=Musica-android-arm64.apk
mkdir -p dist
"$tools/apksigner" sign --ks "$keys/release.p12" --ks-key-alias musica \
    --ks-pass "file:$keys/password" --v4-signing-enabled false --out "dist/$name" "$unsigned"
"$tools/zipalign" -c -P 16 4 "dist/$name"
cert=$("$tools/apksigner" verify --verbose --print-certs "dist/$name")
echo "$cert"
grep -Fxq "Signer #1 certificate SHA-256 digest: $(cat android/signing.sha256)" <<< "$cert"
info=$("$tools/aapt" dump badging "dist/$name")
grep -Fq "package: name='local.musica.player'" <<< "$info"
grep -Fq "versionName='${1:?expected version}'" <<< "$info"
grep -Fxq "native-code: 'arm64-v8a'" <<< "$info"
grep -Fxq "sdkVersion:'26'" <<< "$info"
if grep -q '^application-debuggable' <<< "$info"; then exit 1; fi
cd dist
shasum -a 256 "$name" > "$name.sha256"
shasum -a 256 -c "$name.sha256"
