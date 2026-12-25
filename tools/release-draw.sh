#!/bin/bash
# Paint release checks (the Rust version on the portable base): unit tests, the portability
# rules, the window test on X and without a display and the command line from source, the .deb,
# then the installed package on 22.04, 22.04 without LibreOffice and 24.04, and a Wayland pass
# on 24.04.   XD=<X display> tools/release-draw.sh
# Everything is found from this checkout: SUITE = the suite checkout (default next to this one),
# OUT = where the debs go (default ../build), OLD_DEBS = the folder holding the last folio-draw and
# folio-fonts debs (default OUT), LOCK = the dpkg lock shared with the suite's scripts. The test
# machines (MACHINES, chroots) need root and must exist.
set -u
R=$(cd "$(dirname "$0")/.." && pwd)
SUITE=${SUITE:-$(dirname "$R")/suite}
OUT=${OUT:-$(dirname "$R")/build}; mkdir -p "$OUT"
OLD_DEBS=${OLD_DEBS:-$OUT}
LOCK=${LOCK:-${TMPDIR:-/tmp}/bpss-dpkg.lock}
XD=${XD:-99}
V=$(sed -n 's/^Version: //p' $R/bpss-paint/packaging/DEBIAN/control)
PIC=$R/crates/bpss-paint-engine/tests/data/bands.png
"$SUITE/tools/mounts.sh" >/dev/null 2>&1
pgrep -x Xvfb -a | grep -q ":$XD " || { rm -f /tmp/.X$XD-lock /tmp/.X11-unix/X$XD; setsid -f Xvfb :$XD -screen 0 1600x1000x24 -nolisten tcp </dev/null >/dev/null 2>&1; sleep 1; }
if [ -z "${INSTALLED_ONLY:-}" ]; then
  echo "== portability rules (X3-12)"
  (cd $R && tools/check-portability.sh)
  echo "== unit tests (no display)"
  # once, into a file: running the whole workspace's tests twice doubles the wait
  (cd $R && cargo test -q --release --no-fail-fast --workspace > /tmp/draw-tests.log 2>&1; grep -E "test result: FAILED|panicked" /tmp/draw-tests.log; echo "  $(grep -c 'test result: ok' /tmp/draw-tests.log) test groups ok")
  echo "== window test (source): X and without a display"
  (cd $R && cargo build -q --release -p bpss-paint && rm -rf /tmp/draw-ui-src && DISPLAY=:$XD WAYLAND_DISPLAY= timeout 300 ./target/release/bpss-paint --ui-test /tmp/draw-ui-src 2>&1 | grep -E "^FAIL|passed")
  (cd $R && rm -rf /tmp/draw-hl-src && DISPLAY= WAYLAND_DISPLAY= timeout 300 ./target/release/bpss-paint --ui-test /tmp/draw-hl-src --headless | grep -E "^FAIL|passed" | sed 's/^/no display: /')
  echo "== the command line (source)"
  (cd $R && D=$(mktemp -d) && ./target/release/bpss-paint --embroider $PIC -o $D/cli.pes --size 4x4 --colours 4 | tail -1 && ./target/release/bpss-paint --convert $PIC $D/cli.ora && echo "  --convert wrote $(stat -c%s $D/cli.ora) bytes of OpenRaster")
  # backlog 10: what the command line refuses, and says why
  (cd $R && D=$(mktemp -d); ./target/release/bpss-paint --convert $PIC $D/x.pdf 2>$D/e; c1=$?; ./target/release/bpss-paint --bogus 2>/dev/null >/dev/null; c2=$?; ./target/release/bpss-paint --embroider $PIC -o $D/x.bad 2>/dev/null; c3=$?; [ $c1 = 1 ] && [ $c2 = 2 ] && [ $c3 = 2 ] && [ ! -e $D/x.pdf ] && grep -q "can't save .pdf" $D/e && echo "  refusals: ok" || echo "FAIL refusals: $c1 $c2 $c3")
fi
echo "== debs"
FV=$(sed -n 's/^Version: //p' $R/packaging-fonts/DEBIAN/control)
sh $R/build-fonts-deb.sh "$OUT" && ls -la "$OUT"/bpss-fonts_${FV}_all.deb
sh $R/bpss-paint/build-deb.sh "$OUT" && ls -la "$OUT"/bpss-paint_${V}_amd64.deb
for m in ${MACHINES:-/srv/jammy /srv/nolo /srv/noble}; do
  echo "== installed in $m"
  cp "$OUT"/bpss-paint_${V}_amd64.deb "$OUT"/bpss-fonts_${FV}_all.deb $m/tmp/
  cp "$OLD_DEBS"/folio-draw_1.15.1_amd64.deb "$OLD_DEBS"/folio-fonts_1.0.0-1_all.deb $m/tmp/
  cp $PIC $m/tmp/bands.png
  # over the last release under the old names (which these replace), then a clean install
  flock "$LOCK" chroot $m bash -c "export DEBIAN_FRONTEND=noninteractive
    dpkg -r bpss folio-studio >/dev/null 2>&1; dpkg -r bpss-paint bpss-fonts folio-draw folio-fonts >/dev/null 2>&1
    apt-get install -y -q /tmp/folio-fonts_1.0.0-1_all.deb /tmp/folio-draw_1.15.1_amd64.deb >/tmp/draw-old.log 2>&1 || tail -3 /tmp/draw-old.log
    echo \"before: \$(dpkg-query -W -f='\${Package} \${Version} ' folio-draw folio-fonts 2>/dev/null)\"
    apt-get install -y -q /tmp/bpss-fonts_${FV}_all.deb /tmp/bpss-paint_${V}_amd64.deb >/tmp/draw-install.log 2>&1 || tail -5 /tmp/draw-install.log
    dpkg -l folio-draw folio-fonts 2>/dev/null | grep -q '^ii' && echo 'FAIL the old packages are still installed' || echo 'old packages removed: ok'
    dpkg -r bpss-paint bpss-fonts >/dev/null 2>&1
    apt-get install -y -q /tmp/bpss-fonts_${FV}_all.deb /tmp/bpss-paint_${V}_amd64.deb >/tmp/draw-install.log 2>&1 || tail -5 /tmp/draw-install.log
    dpkg -l bpss-fonts bpss-paint | tail -2 | awk '{print \$1, \$2, \$3}'; bpss-paint --version"
  chroot $m bash -c "rm -rf /tmp/draw-ui; DISPLAY=:$XD WAYLAND_DISPLAY= timeout 300 bpss-paint --ui-test /tmp/draw-ui 2>&1 | grep -E '^FAIL|passed'; rm -rf /tmp/draw-hl; DISPLAY= WAYLAND_DISPLAY= timeout 300 bpss-paint --ui-test /tmp/draw-hl --headless | grep -E '^FAIL|passed' | sed 's/^/no display: /'; bpss-paint --embroider /tmp/bands.png -o /tmp/draw-cli.pes --size 4x4 --colours 4 | tail -1; ls /usr/share/bpss/fonts/Carlito-Regular.ttf >/dev/null && echo 'bundled fonts installed'; ls /usr/share/icons/hicolor/48x48/apps/bpss-paint.png >/dev/null && echo 'icons installed'"
  # the first start under the new name: settings copied from the old folder (kept), file-type defaults moved, MIME handler
  chroot $m bash -c "T=\$(mktemp -d); mkdir -p \$T/c/folio-draw \$T/d/applications; echo 'zoom=2' > \$T/c/folio-draw/settings.txt
    printf '[Default Applications]\nimage/png=org.folio.Draw.desktop\n' > \$T/d/applications/mimeapps.list
    XDG_CONFIG_HOME=\$T/c XDG_DATA_HOME=\$T/d DISPLAY=:$XD WAYLAND_DISPLAY= timeout 8 bpss-paint >/dev/null 2>&1
    [ -f \$T/c/bpss-paint/settings.txt ] && [ -f \$T/c/folio-draw/settings.txt ] && echo 'settings carried over: ok' || echo 'FAIL settings not carried over'
    grep -q 'image/png=org.bpss.Paint.desktop;' \$T/d/applications/mimeapps.list && echo 'file-type defaults moved: ok' || echo 'FAIL file-type defaults'
    update-desktop-database /usr/share/applications 2>/dev/null; grep -q 'image/png=.*org.bpss.Paint.desktop' /usr/share/applications/mimeinfo.cache && echo 'MIME handler registered: ok' || echo 'FAIL no MIME handler'; rm -rf \$T"
done
echo "== Wayland (Weston) on 24.04"
cp "$SUITE/tests/wl.sh" /srv/noble/tmp/wl.sh
chroot /srv/noble bash -c "rm -rf /tmp/draw-wl; DISPLAY=:$XD timeout 400 /tmp/wl.sh bpss-paint --ui-test /tmp/draw-wl 2>&1 | grep -E '^FAIL|passed'"
exit 0
