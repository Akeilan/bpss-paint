# Folio Draw

A quick, uncluttered picture editor for Zorin OS and Ubuntu, in the spirit of the classic desktop
paint program — and a machine-embroidery workshop. Part of Folio Studio.

Draw is written in Rust on Folio's portable base, described in the [workspace README](../README.md):
`crates/folio-platform` (the only code that talks to the operating system), `crates/folio-kit` (the
renderer, text and ribbon) and `crates/folio-math` (the deterministic maths every engine uses). Its
own engine is `crates/folio-draw-engine`, which depends on nothing but `folio-math`. It replaced the
GTK version in 1.11.0 and does everything that one did.

## What it does

- **Painting**: pencil, brushes, airbrush, eraser, fill, gradients, shapes, curves, text, and a
  stabilizer for a steadier line.
- **Selections**: rectangle, ellipse, lasso, polygon and magic wand, with tolerance and
  contiguous or not; move, crop, resize, rotate, flip.
- **Magic Select**: drag a box round the subject and it is cut out, ready to drag where you want
  it; Ctrl leaves the picture whole and lifts a copy.
- **From a scanner or camera**: a page from a scanner (through SANE's `scanimage`) or a picture
  from a webcam (through ffmpeg); the window keeps working while it comes in, and Draw says which
  package to install when neither tool is there.
- **Layers**: any number, with opacity, blend modes, groups and real transparency.
- **Pictures**: colour adjustments, remove background, and a history pane.
- **Files**: PNG, JPEG, BMP, GIF, WebP, TIFF (including fax and JPEG-compressed pages, every
  page a layer), Windows icons, Photoshop PSD and OpenRaster (.ora, which keeps the layers). An
  animated GIF or WebP opens with one frame per layer and saves back as an animation. A photo keeps
  its camera details, resolution and colour profile. Every codec is Folio's own: no image library.
- **Safety**: saving never damages the old file, follows links and keeps permissions; replacing
  another file asks first; a recovery copy is kept every two minutes and offered back if Draw
  stops before saving.
- **Printing and pages**: page setup lays a picture across sheets, with a print preview.
- **Embroidery**: a picture becomes editable shapes with fill, satin and running stitches;
  lettering from a font, envelopes, node editing, a density view and a stitch-out simulator. Saves
  for the machine as PES, DST, JEF, EXP, VP3, XXX or PEC, with five hoop sizes and the PEC thread
  chart. Crop and Canvas size work on a design too: the hoop is reframed round the new picture and
  the stitching stays where it was on the fabric.

Everything stays on this computer: no cloud, no sign-in, no telemetry.

## What's new in 1.15.1

- Windows: printing, the printer list and wallpaper no longer flash a console window, files and addresses open through the shell, and a second Draw no longer offers to recover the first one's open files.

## What's new in 1.15.0

- Runs on Windows as part of Folio Studio's MSI: no console window, printing through the default PDF program, wallpaper and file opening through Windows.

## What's new in 1.14.0

- The arrows under Select, Brushes and Paste open their menus again: free-form, polygon and
  magic-wand selection, the brush kinds and Paste as new layer are back.
- Pictures with frames save as animated GIF and WebP.
- Save As asks before replacing another file, and takes `.tif` and `.jpeg`; an ending Draw can't
  write is refused instead of quietly becoming PNG.
- Resize, canvas size, rotate, skew and paste check the size and the free memory first, and say
  so. A recovery copy is kept while there are unsaved changes.
- The selection outline is the size dragged; one click clears it.
- After typing text, the picture stays the layer you draw, select and delete on.
- Erasing or moving part of a picture with no see-through pixels leaves colour 2, as Paint does.
- Fill reaches into anti-aliased edges, so no pale ring is left.
- Fax and JPEG TIFFs open; every page of a multi-page TIFF is a layer.
- Scroll bars; the whole picture stays in view when a pane opens or a crop is undone; zoomed far
  out, thin lines stay lines; gridlines at every zoom.
- Saving says what a file can't keep (layers, editable text, a non-square icon) and keeps a
  photo's details. Damaged files are opened with a word about it.
- The File page: a path can be typed (Ctrl+L), `~` is the home folder, Ctrl+H shows hidden files,
  the folder icons are back and errors are in plain words.
- Print offers Save as PDF, printer or not. Looking for a scanner no longer freezes the window.
- Set as background keeps its own copy, so the desktop doesn't lose it.
- Paste takes JPEG, GIF, WebP, BMP and TIFF from the clipboard on X11 (with `xclip`).
- History names every layer action; Properties counts the undo steps right.
- Command line: an unknown option, a type Draw can't write or a size of zero is an error that
  says so.

## Layout

| Path | What's in it |
| --- | --- |
| `src/app.rs` | the window: ribbon, commands, tools, panes |
| `src/emb.rs`, `src/letters.rs` | embroidery: shapes, lettering, density, stitch-out |
| `src/page.rs`, `src/clip.rs` | page setup and printing; the clipboard relay used by the suite test |
| `src/stabilizer.rs` | the steadier line |
| `src/uitest.rs` | the window test: 50 steps, run in a window or in memory |
| `../crates/folio-draw-engine` | the picture engine: layers, undo, codecs, embroidery planning |

## Commands

| Command | What it does |
|---|---|
| `cargo run -p folio-draw` | run it |
| `cargo test -p folio-draw -p folio-draw-engine` | its unit tests |
| `folio-draw --ui-test DIR [--headless]` | the window test, in a window or in memory |
| `folio-draw --embroider PICTURE OUT.pes` | a picture straight to a machine file |
| `folio-draw --convert IN OUT` | convert between picture formats |
| `folio-draw/build-deb.sh out/` | the package |
| `tools/release-draw.sh` | the release run: tests, the .deb, the three test machines, Wayland |

Needs the fonts in `../fonts` (the `folio-fonts` package installs them to
`/usr/share/folio/fonts`). The portability rules it is held to are in
[docs/PORTABILITY.md](../docs/PORTABILITY.md).
