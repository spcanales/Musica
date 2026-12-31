#!/bin/bash
# Native build inside rust:slim-bookworm on each GitHub runner.
set -euo pipefail
arch=$(dpkg --print-architecture)
test "$arch" = "$1"
export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y --no-install-recommends build-essential pkg-config libasound2-dev desktop-file-utils python3

version=$(python3 macos/release_version.py "${TAG:-}" "$((GITHUB_RUN_NUMBER + 2))")
target=$(rustc -vV | awk '/^host:/ {print $2}')
export MUSICA_HOME="$PWD/target/test-data"
cargo test --locked --release --target "$target"
bash packaging/debian/build.sh "$arch"

MUSICA_TEST_DEB="$PWD/dist/Musica-linux-$arch.deb" \
  cargo test --locked --release --target "$target" -- --ignored --exact update::debian::validate_built_package

cd dist
file="Musica-linux-$arch.deb"
sha256sum -c "$file.sha256"
deb_version=${version/-/\~}
test "$(dpkg-deb -f "$file" Version)" = "$deb_version"
apt-get install -y --no-install-recommends "./$file"
test -x /usr/bin/pkexec
test "$(musica --version)" = "Musica $version"
/usr/lib/musica/yt-dlp --version
test -s /usr/lib/musica/stream_worker.py
