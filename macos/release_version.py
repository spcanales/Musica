"""Apply a version tag to a disposable GitHub Actions checkout before signing."""
from pathlib import Path
import plistlib
import re
import sys

NUMBER = r"(?:0|[1-9][0-9]*)"
IDENTIFIER = rf"(?:{NUMBER}|[0-9]*[a-zA-Z-][a-zA-Z0-9-]*)"
VERSION = re.compile(rf"v?(?P<core>{NUMBER}\.{NUMBER}\.{NUMBER})(?:-(?P<pre>{IDENTIFIER}(?:\.{IDENTIFIER})*))?")


def prepare(root, tag, build):
    manifest = root / "Cargo.toml"
    lock = root / "Cargo.lock"
    info = root / "macos/Info.plist"
    cargo = manifest.read_text()
    current = re.search(r'(?m)^version = "([^"]+)"$', cargo)[1]
    match = VERSION.fullmatch(tag or current)
    if not match or not re.fullmatch(r"[1-9][0-9]*", build):
        raise ValueError("Se espera un tag como v1.4.0 o v1.4.0-rc.1 y un número de compilación positivo")
    version = match[0].lstrip("v")
    old = f'name = "musica"\nversion = "{current}"'
    new = f'name = "musica"\nversion = "{version}"'
    locked = lock.read_text()
    if cargo.count(old) != 1 or locked.count(old) != 1:
        raise ValueError("Cargo.toml y Cargo.lock deben coincidir para musica")
    plist = plistlib.loads(info.read_bytes())
    plist["CFBundleShortVersionString"] = match["core"]
    plist["CFBundleVersion"] = build
    manifest.write_text(cargo.replace(old, new))
    lock.write_text(locked.replace(old, new))
    info.write_bytes(plistlib.dumps(plist, sort_keys=False))
    return version


if __name__ == "__main__":
    print(prepare(Path.cwd(), sys.argv[1], sys.argv[2]))
