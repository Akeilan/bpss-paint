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
if [ -d "$J" ]; then
  for d in /root/.cargo /root/.rustup "$WS"; do mkdir -p "$J$d"; mountpoint -q "$J$d" || mount --bind "$d" "$J$d"; done
  chroot $J bash -c "export PATH=/root/.cargo/bin:\$PATH CARGO_TARGET_DIR=/tmp/draw-target; cd $WS && cargo build --release -q -p bpss-paint"
  BIN=$J/tmp/draw-target/release/bpss-paint
else
  # no 22.04 build root: build here, for this system and newer (BPSS is built for 24.04 since 1.17)
  (cd "$WS" && cargo build --release -q -p bpss-paint)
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
dpkg-deb --root-owner-group --build -Zxz "$STAGE" "$OUT/bpss-paint_${VERSION}_amd64.deb"
echo "Built $OUT/bpss-paint_${VERSION}_amd64.deb"
