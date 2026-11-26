# Folio Draw and the portable base

Folio Draw (pictures and embroidery) for Folio Studio, written in Rust on Folio's portable platform
layer and toolkit. The repository keeps its old name: it began as Folio Cork, which was
discontinued on 26 November 2026, together with the Rust rewrites of the other apps that were tried
here and abandoned.

- `crates/folio-platform`: the only code that talks to the operating system.
  - Covers the window, input, clipboard, sound, files, sockets, threads, printing and capture.
  - Linux (X11 and Wayland). Windows and macOS stay reachable through the same layer but are not
    tested (see [docs/PORTABILITY.md](docs/PORTABILITY.md)).
  - Its contract is in [docs/PLATFORM.md](docs/PLATFORM.md).
- `crates/folio-kit`: the Folio toolkit.
  - A software renderer, text, and the ribbon with KeyTips and ScreenTips.
  - A title bar in the app colour, menus, dialogs, a file browser, light and dark themes.
- `crates/folio-math`: the deterministic maths the engine and toolkit share.
- `folio-draw`: Folio Draw. Its own page is [folio-draw/README.md](folio-draw/README.md).
  - Its engine is `crates/folio-draw-engine`.
  - `folio-draw/build-deb.sh` builds its package; `tools/release-draw.sh` is its release run.
- `fonts`, `packaging-fonts`, `build-fonts-deb.sh`: the fonts that ship with Folio (Carlito,
  Liberation Serif, Liberation Mono) as the folio-fonts package.
- `docs`: [portability rules](docs/PORTABILITY.md), [file formats](docs/FORMATS.md),
  [platform contract](docs/PLATFORM.md).

## Commands

| Command | What it does |
|---|---|
| `cargo test --workspace` | Unit tests, pixel tests, and the platform conformance tests. |
| `tools/check-portability.sh` | The portability rules that a machine can check. |
| `tools/conformance.sh` | Window conformance on a real display (X11, or Wayland through Weston). |
| `folio-draw --ui-test DIR [--headless]` | Draw's window test, in a window or in memory. |
| `folio-draw --embroider PICTURE -o DESIGN.pes` | A picture turned into a machine file, without a window. |
| `tools/release-draw.sh` | Draw's release run: the tests from source, the .deb, the installed tests on three machines, and the Wayland pass. |

## Licence

MIT — see [LICENSE](LICENSE). Folio is free to use, read, change and pass on,
including in your own products. The fonts in `folio-fonts` are not ours: Carlito
and Liberation are under the SIL Open Font License 1.1, and their licences ship
beside them.
