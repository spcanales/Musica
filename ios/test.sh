#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${SIMULATOR_UDID:?Selecciona el UDID de un simulador de iPhone con iOS 17 o posterior}"
app=cl.sp001.musica.ios
out="$PWD/target/ios-build.noindex"
mkdir -p "$out"
rustc --edition=2021 --test ios/Native/DSP.rs -o "$out/tests"
"$out/tests"
xcrun simctl bootstatus "$SIMULATOR_UDID" -b
xcodebuild -project ios/Musica.xcodeproj -scheme Musica -configuration Debug \
    -destination "platform=iOS Simulator,id=$SIMULATOR_UDID" -derivedDataPath "$out/build" build > "$out/sim.log" || {
    tail -40 "$out/sim.log"; exit 1;
}
xcrun simctl install "$SIMULATOR_UDID" "$out/build/Build/Products/Debug-iphonesimulator/Musica.app"
data=$(xcrun simctl get_app_container "$SIMULATOR_UDID" "$app" data)
log="$data/Documents/checks.txt"
cases=(native)
if [[ "${1:-}" == --download ]]; then cases=(download); fi
if [[ "${1:-}" == --online ]]; then cases+=(discovery autocomplete youtube soundcloud youtube-background soundcloud-background); fi
for test in "${cases[@]}"; do
    echo "Musica · $test"
    : > "$log"
    SIMCTL_CHILD_MUSICA_TEST="$test" xcrun simctl launch --terminate-running-process "$SIMULATOR_UDID" "$app"
    switched=0
    for ((i=0;i<60;i++)); do
        if [[ "$test" == *-background && "$switched" == 0 ]] && grep -q '^BACKGROUND_READY' "$log"; then
            xcrun simctl launch "$SIMULATOR_UDID" com.apple.Preferences
            switched=1
        fi
        if grep -qE '^(FAIL|SUCCESS)' "$log"; then break; fi
        sleep 1
    done
    cp "$log" "$out/$test-test.log"
    cat "$log"
    grep -q '^SUCCESS' "$log"
done
xcrun simctl launch --terminate-running-process "$SIMULATOR_UDID" "$app"
