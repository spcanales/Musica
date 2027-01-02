#!/bin/bash
# Generate a separate, device-only test project. The standard project does not link Python.
set -euo pipefail
cd "$(dirname "$0")/../.."
root="$PWD"
out="$root/target/ios-native.noindex"
mkdir -p "$out/project/ios" "$out/project/src/audio" "$out/project/android/native"
cd "$out"
if [[ -s Python.sha256 ]] && shasum -a 256 -c Python.sha256 >/dev/null; then
  echo "Python para iOS verificado"
else
if [[ ! -s python.tgz ]]; then
  curl -fsSL --max-time 120 https://github.com/beeware/Python-Apple-support/releases/download/3.14-b16/Python-3.14-iOS-support.b16.tar.gz -o python.tgz
fi
echo "6325ff19b7ec06d0d90b882903d24000ff6935f1e8936674a100c6115cca26f2  python.tgz" | shasum -a 256 -c -
tar -xzf python.tgz --exclude '*/test/*' --exclude '*/tests/*' \
  Python.xcframework/ios-arm64/ Python.xcframework/lib/ Python.xcframework/build/
find Python.xcframework -type f -exec shasum -a 256 {} + > Python.sha256
fi
cp "$root/LICENSE" project/
cp "$root/src/audio/"{eq_dsp,beat}.rs project/src/audio/
cp "$root/android/native/"{mix,eq}.rs project/android/native/
cd project/ios
cp -R "$root/ios/"{Musica.xcodeproj,Native,Musica,Assets.xcassets,build-rust.sh,Info.plist} .
if [[ -e "$root/ios/Prebuilt/aarch64-apple-ios.sha256" && -e "$root/ios/Prebuilt/aarch64-apple-ios.a" ]]; then
  mkdir -p Prebuilt
  cp "$root/ios/Prebuilt/aarch64-apple-ios."{a,sha256} Prebuilt/
fi
sed -i '' 's/SWIFT_ACTIVE_COMPILATION_CONDITIONS = DEBUG;/SWIFT_ACTIVE_COMPILATION_CONDITIONS = "DEBUG MUSICA_NATIVE_YT";/' Musica.xcodeproj/project.pbxproj
cat "$root/ios/Probe/Apollo.swift" >> Musica/Player.swift
echo 'char *musica_resolve(const char *home, const char *video);' >> Native/Audio.h
cat "$root/ios/Probe/Bridge.c" >> Native/Audio.c
python3 - <<'PY'
from pathlib import Path
p = Path("Musica.xcodeproj/project.pbxproj")
s = p.read_text()
section = "/* Begin PBXShellScriptBuildPhase section */"
phase = "AEADB6EC33EB4338BCB784A3"
marker = "/* Resources */,"
assert s.count(marker) == 1 and s.count(section) == 1
s = s.replace(marker, marker + "\n\t\t\t\t" + phase + ",")
s = s.replace("SWIFT_ACTIVE_COMPILATION_CONDITIONS = \"DEBUG MUSICA_NATIVE_YT\";", """
                SWIFT_ACTIVE_COMPILATION_CONDITIONS = "DEBUG MUSICA_NATIVE_YT";
                FRAMEWORK_SEARCH_PATHS = "$(SRCROOT)/../../Python.xcframework/ios-arm64";
                HEADER_SEARCH_PATHS = "$(SRCROOT)/../../Python.xcframework/ios-arm64/Python.framework/Headers";
                CLANG_WARN_QUOTED_INCLUDE_IN_FRAMEWORK_HEADER = NO;""")
s = s.replace("MediaToolbox,", "MediaToolbox, \"-framework\", Python,")
s = s.replace(section, section + """
        %s = {
            isa = PBXShellScriptBuildPhase;
            alwaysOutOfDate = 1;
            buildActionMask = 2147483647;
            files = ();
            name = "Embed device test runtime";
            runOnlyForDeploymentPostprocessing = 0;
            shellPath = /bin/bash;
            shellScript = "bash \\"$SRCROOT/../../../../ios/Probe/embed.sh\\"";
        };
""" % phase)
p.write_text(s)
PY
plutil -lint Musica.xcodeproj/project.pbxproj
