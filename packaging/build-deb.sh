#!/usr/bin/env bash
# Build a Debian package for epsp-peer-rs (GUI + CLI).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
DEBIAN_REVISION="${DEBIAN_REVISION:-1}"
ARCH="$(dpkg --print-architecture)"
PACKAGE_VERSION="${VERSION}-${DEBIAN_REVISION}"
OUT_DIR="${OUT_DIR:-$ROOT/dist}"
OUT_FILE="$OUT_DIR/epsp-peer-rs_${PACKAGE_VERSION}_${ARCH}.deb"

if [[ "${SKIP_BUILD:-0}" != "1" ]]; then
    cargo build --release --features gui --bins
fi

for bin in epsp-peer-gui epsp-peer-rs; do
    if [[ ! -x "target/release/$bin" ]]; then
        echo "missing executable: target/release/$bin" >&2
        exit 1
    fi
done

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
chmod 0755 "$STAGE"

install -d \
    "$STAGE/DEBIAN" \
    "$STAGE/usr/bin" \
    "$STAGE/usr/share/applications" \
    "$STAGE/usr/share/icons/hicolor/512x512/apps" \
    "$STAGE/usr/share/doc/epsp-peer-rs"

install -m 0755 target/release/epsp-peer-gui "$STAGE/usr/bin/epsp-peer-gui"
install -m 0755 target/release/epsp-peer-rs "$STAGE/usr/bin/epsp-peer-rs"
install -m 0644 packaging/epsp-peer-rs.desktop \
    "$STAGE/usr/share/applications/epsp-peer-rs.desktop"
install -m 0644 packaging/epsp-peer-rs.png \
    "$STAGE/usr/share/icons/hicolor/512x512/apps/epsp-peer-rs.png"
install -m 0644 README.md PARITY.md assets/LICENSES.md \
    "$STAGE/usr/share/doc/epsp-peer-rs/"

cat > "$STAGE/usr/share/doc/epsp-peer-rs/copyright" <<'EOF'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: epsp-peer-rs
Source: https://github.com/Beaker3070/epsp-peer-rs

Files: *
Copyright: 2018 P2PQuake development team
           2026 Beaker3070
License: MIT

Files: assets/*
Copyright: 2018 P2PQuake development team
License: MIT
Comment: Bundled map, icon, sound and data files are described in
 LICENSES.md in this directory. The Japan map includes GSI tiles
 (CC BY 4.0 compatible) and GSHHG-derived data (LGPL v3). EEW voice
 audio was generated with VOICEVOX: Shikoku Metan.

License: MIT
 Permission is hereby granted, free of charge, to any person obtaining a copy
 of this software and associated documentation files (the "Software"), to deal
 in the Software without restriction, including without limitation the rights
 to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 copies of the Software, and to permit persons to whom the Software is
 furnished to do so, subject to the following conditions:
 .
 The above copyright notice and this permission notice shall be included in
 all copies or substantial portions of the Software.
 .
 THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
 THE SOFTWARE.
EOF
chmod 0644 "$STAGE/usr/share/doc/epsp-peer-rs/copyright"

INSTALLED_SIZE="$(du -sk "$STAGE/usr" | awk '{print $1}')"

cat > "$STAGE/DEBIAN/control" <<EOF
Package: epsp-peer-rs
Version: $PACKAGE_VERSION
Section: net
Priority: optional
Architecture: $ARCH
Maintainer: Beaker3070 <Beaker3070@users.noreply.github.com>
Installed-Size: $INSTALLED_SIZE
Depends: libc6, libgcc-s1, libxkbcommon0, libxkbcommon-x11-0, libgl1, libegl1, libx11-6, libxcb1, libwayland-client0
Recommends: curl, ffmpeg | mpg123 | mpv, fonts-noto-cjk | fonts-ipafont, notification-daemon
Homepage: https://github.com/Beaker3070/epsp-peer-rs
Description: EPSP (P2PQuake) peer client in Rust
 epsp-peer-rs is a Rust port of the P2PQuake EPSP peer client. It joins
 the EPSP peer network and displays earthquake, tsunami, EEW and
 userquake information in a native GUI. A CLI daemon is also included.
EOF

mkdir -p "$OUT_DIR"
dpkg-deb --build --root-owner-group "$STAGE" "$OUT_FILE" >/dev/null
echo "$OUT_FILE"
