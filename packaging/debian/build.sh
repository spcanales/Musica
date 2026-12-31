#!/bin/bash
# Build from the locked Rust sources on Debian. Pass one or both Debian architectures.
set -euo pipefail
cd "$(dirname "$0")/../.."
export LC_ALL=C
umask 022
host=$(dpkg --print-architecture)
if (( $# == 0 )); then set -- "$host"; fi
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)
# Debian orders previews before the stable release. Escape ~ so Bash keeps it literal.
deb_version=${version/-/\~}
dpkg --validate-version "$deb_version"
id=local.musica.player
desktop="packaging/debian/$id.desktop"
desktop-file-validate "$desktop"
out="${MUSICA_DEB_DIR:-$PWD/dist}"
mkdir -p "$out"
out=$(realpath "$out")
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
for arch in "$@"; do
    case "$arch" in
        arm64) cpu=aarch64; machine=AArch64 ;;
        amd64) cpu=x86_64; machine='Advanced Micro Devices X86-64' ;;
        *) echo "Arquitectura no admitida: $arch" >&2; exit 2 ;;
    esac
    target="$cpu-unknown-linux-gnu"
    if [[ "$arch" != "$host" ]]; then
        # Use the target's ALSA headers and linker, never the host's libasound.
        var=${target//-/_}
        export "CARGO_TARGET_${var^^}_LINKER=$cpu-linux-gnu-gcc"
        export "CC_$var=$cpu-linux-gnu-gcc"
        export "PKG_CONFIG_ALLOW_CROSS_$var=1"
        export "PKG_CONFIG_LIBDIR_$var=/usr/lib/$cpu-linux-gnu/pkgconfig:/usr/share/pkgconfig"
    fi
    cargo build --locked --release --target "$target"
    bin="${CARGO_TARGET_DIR:-target}/$target/release/musica"
    readelf -h "$bin" | grep -F "Machine:" | grep -F "$machine" >/dev/null
    glibc=$(readelf --version-info "$bin" | grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' | cut -d_ -f2 | sort -V | tail -1)
    root="$stage/$arch"
    runtime="$root/usr/lib/musica"
    docs="$root/usr/share/doc/musica"
    install -Dm755 "$bin" "$root/usr/bin/musica"
    install -Dm644 "$desktop" "$root/usr/share/applications/$id.desktop"
    for size in 48 128 256 512; do
        install -Dm644 "assets/icon-$size.png" "$root/usr/share/icons/hicolor/${size}x$size/apps/$id.png"
    done
    install -Dm755 packaging/debian/yt-dlp "$runtime/yt-dlp"
    install -Dm644 macos/stream_worker.py "$runtime/stream_worker.py"
    install -Dm644 -t "$runtime/runtime" macos/runtime/*.whl
    install -Dm644 LICENSE "$docs/copyright"
    install -Dm644 assets/themes/LICENSES.txt "$docs/themes.txt"
    install -Dm644 packaging/debian/README.md "$docs/README.md"
    size=$(du -sk "$root/usr" | cut -f1)
    mkdir -p "$root/DEBIAN"
    cat > "$root/DEBIAN/control" <<CONTROL
Package: musica
Version: $deb_version
Architecture: $arch
Section: sound
Priority: optional
Maintainer: spcanales <40069448+spcanales@users.noreply.github.com>
Homepage: https://github.com/spcanales/Musica
Installed-Size: $size
Depends: libc6 (>= $glibc), libgcc-s1, libasound2t64 | libasound2, libgl1, libegl1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-cursor0, libwayland-egl1, python3 (>= 3.11), ca-certificates, ffmpeg, xdg-utils, pkexec
Recommends: xdg-desktop-portal, xdg-desktop-portal-gtk, nodejs, polkit-1-auth-agent | lxpolkit
Description: Musica desktop audio player with DJ mode
 Rust music player based on Senthym with a local library, streaming,
 BPM-aware crossfades and MPRIS media controls for Linux desktops.
CONTROL
    file="Musica-linux-$arch.deb"
    dpkg-deb --root-owner-group -Zxz -z4 --build "$root" "$stage/$file"
    test "$(dpkg-deb -f "$stage/$file" Architecture)" = "$arch"
    install -m644 "$stage/$file" "$out/$file"
    (cd "$out" && sha256sum "$file" > "$file.sha256" && sha256sum -c "$file.sha256")
done
