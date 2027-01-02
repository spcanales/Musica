"""Create a portable Xcode project from an explicit list of public files."""
import hashlib
from pathlib import Path
import re
import sys
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[1]
KIT = Path("Musica para iPhone")
DSP = ("ios/Native/DSP.rs", "src/audio/eq_dsp.rs", "src/audio/beat.rs",
       "android/native/eq.rs", "android/native/mix.rs")
TARGETS = ("aarch64-apple-ios", "aarch64-apple-ios-sim")
FILES = (
    "LICENSE", "ios/Info.plist", "ios/README.md", "ios/build-rust.sh", "ios/test.sh",
    "ios/Musica.xcodeproj/project.pbxproj",
    "ios/Musica.xcodeproj/xcshareddata/xcschemes/Musica.xcscheme",
    "ios/Native/Audio.c", "ios/Native/Audio.h",
    "ios/Assets.xcassets/Contents.json",
    "ios/Assets.xcassets/AppIcon.appiconset/Contents.json",
    "ios/Assets.xcassets/AppIcon.appiconset/Musica.png",
    "ios/Assets.xcassets/Brand.imageset/Contents.json",
    "ios/Assets.xcassets/Brand.imageset/Musica.png",
    "ios/Probe/Apollo.swift", "ios/Probe/Bridge.c", "ios/Probe/musica_stream.py",
    "ios/Probe/prepare.sh", "ios/Probe/embed.sh",
    "assets/ios-autocomplete.png", "assets/ios-offline.png", "assets/ios-discovery.png",
    "assets/ios-home.png", "assets/ios-native.png", "assets/ios-dj.png", "assets/ios-eq.png",
)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def package(version, build, libs):
    core = version.split("-", 1)[0]
    if not re.fullmatch(r"\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?", version) or not re.fullmatch(r"[1-9]\d*", build):
        raise ValueError("Versión o número de compilación inválido")
    out = ROOT / "dist" / "Musica-iOS-Xcode.zip"
    out.parent.mkdir(exist_ok=True)
    swift = sorted(p.relative_to(ROOT).as_posix() for p in (ROOT / "ios/Musica").glob("*.swift"))
    wheels = sorted(p.relative_to(ROOT).as_posix() for p in (ROOT / "macos/runtime").glob("*.whl"))
    if not any(name.startswith("macos/runtime/yt_dlp-") for name in wheels):
        raise ValueError("Falta yt-dlp para la edición nativa opcional")
    if "ios/Musica/MusicaApp.swift" not in swift:
        raise ValueError("No se encuentra la app de iPhone")
    with ZipFile(out, "w", compression=ZIP_DEFLATED) as archive:
        for name in (*FILES, *DSP, *swift, *wheels):
            path = ROOT / name
            if not path.is_file() or path.resolve() != path:
                raise ValueError(name)
            if name.endswith(".pbxproj"):
                project = path.read_text()
                for key, value in (("MARKETING_VERSION", core), ("CURRENT_PROJECT_VERSION", build)):
                    project, count = re.subn(rf"{key} = [\d.]+;", f"{key} = {value};", project)
                    if count != 2:
                        raise ValueError(f"Se esperan dos configuraciones para {key}")
                archive.writestr(str(KIT / name), project)
            else:
                archive.write(path, KIT / name)
        for target in TARGETS:
            data = (libs / f"{target}.a").read_bytes()
            if not data.startswith(b"!<arch>\n"):
                raise ValueError(f"Biblioteca inválida para {target}")
            base = f"Prebuilt/{target}"
            sums = []
            for name in DSP:
                relative = name[4:] if name.startswith("ios/") else "../" + name
                sums.append(f"{digest((ROOT/name).read_bytes())}  {relative}\n")
            sums.append(f"{digest(data)}  {base}.a\n")
            archive.writestr(str(KIT / "ios" / (base + ".a")), data)
            archive.writestr(str(KIT / "ios" / (base + ".sha256")), "".join(sums))
        archive.writestr(str(KIT / "LEEME.txt"),
            f"Musica {version} para iPhone · by sp001\n\n"
            "Conserva las carpetas juntas y abre ios/Musica.xcodeproj en Xcode.\n"
            "Selecciona tu Personal Team en Signing & Capabilities, elige el iPhone y pulsa ⌘R.\n"
            "Consulta ios/README.md para ver las instrucciones completas.\n")
    out.with_suffix(".zip.sha256").write_text(f"{digest(out.read_bytes())}  {out.name}\n")


if __name__ == "__main__":
    package(sys.argv[1], sys.argv[2], Path(sys.argv[3]))
