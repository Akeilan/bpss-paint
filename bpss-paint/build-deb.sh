#!/bin/sh
# Builds bpss-paint_<version>_amd64.deb. The binary is built on Ubuntu 22.04 (/srv/jammy) when
# that build root exists, so it runs on 22.04 and later; otherwise here, for 24.04 and later.   sh build-deb.sh [OUTDIR]
set -e
HERE="$(cd "$(dirname "$0")" && pwd)"
WS="$(cd "$HERE/.." && pwd)"
VERSION="$(sed -n 's/^Version: //p' "$HERE/packaging/DEBIAN/control")"
CARGOV="$(sed -n 's/^version = "\(.*\)"/\1/p' "$HERE/Cargo.toml" | head -1)"
[ "$VERSION" = "$CARGOV" ] || { echo "version mismatch: control $VERSION, Cargo $CARGOV"; exit 1; }
OUT="${1:-$HERE}"
J=/srv/jammy
# The published binary must not carry the build machine's paths (home folder, user name, the
# cargo registry): panic messages and debug info name source files, so map them to neutral
# prefixes. When several prefixes match rustc uses the last one, so the general home folder
# comes first and the more specific registry and workspace after it.
remap() {  # remap HOME CARGO_HOME WORKSPACE
  echo "--remap-path-prefix=$1=/~ --remap-path-prefix=$2/registry=/cargo/registry --remap-path-prefix=$2/git=/cargo/git --remap-path-prefix=$3=/build"
}
if [ -d "$J" ]; then
  for d in /root/.cargo /root/.rustup "$WS"; do mkdir -p "$J$d"; mountpoint -q "$J$d" || mount --bind "$d" "$J$d"; done
  chroot $J bash -c "export PATH=/root/.cargo/bin:\$PATH CARGO_TARGET_DIR=/tmp/draw-target RUSTFLAGS='$(remap /root /root/.cargo "$WS")'; cd $WS && cargo build --release -q -p bpss-paint"
  BIN=$J/tmp/draw-target/release/bpss-paint
else
  # no 22.04 build root: build here, for this system and newer (BPSS is built for 24.04 since 1.17)
  (cd "$WS" && RUSTFLAGS="${RUSTFLAGS:-} $(remap "$HOME" "${CARGO_HOME:-$HOME/.cargo}" "$WS")" cargo build --release -q -p bpss-paint)
  BIN="${CARGO_TARGET_DIR:-$WS/target}/release/bpss-paint"
fi
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
cp -a "$HERE/packaging/root/." "$STAGE/"
install -D -m 755 "$BIN" "$STAGE/usr/bin/bpss-paint"
install -D -m 644 "$WS/NOTICE" "$STAGE/usr/share/doc/bpss-paint/NOTICE"
"$BIN" --write-icon-svg /tmp/bpss-paint-icon.svg
install -D -m 644 /tmp/bpss-paint-icon.svg "$STAGE/usr/share/icons/hicolor/scalable/apps/bpss-paint.svg"
for s in 16 24 32 48 64 128 256; do
  mkdir -p "$STAGE/usr/share/icons/hicolor/${s}x${s}/apps"
  "$BIN" --write-icon "$STAGE/usr/share/icons/hicolor/${s}x${s}/apps/bpss-paint.png" $s
done
mkdir -p "$STAGE/DEBIAN"
cp "$HERE/packaging/DEBIAN/"* "$STAGE/DEBIAN/"
chmod 755 "$STAGE/DEBIAN/postinst" "$STAGE/DEBIAN/postrm"
SIZE="$(du -sk "$STAGE" | cut -f1)"
sed -i "s/^Installed-Size: .*/Installed-Size: $SIZE/" "$STAGE/DEBIAN/control"
# refuse to package a binary that still names a home folder
if strings "$BIN" | grep -q '/home/\|/root/\.'; then echo "the binary still carries build paths:"; strings "$BIN" | grep '/home/\|/root/\.' | head -5; exit 1; fi
dpkg-deb --root-owner-group --build -Zxz "$STAGE" "$OUT/bpss-paint_${VERSION}_amd64.deb"
echo "Built $OUT/bpss-paint_${VERSION}_amd64.deb"
