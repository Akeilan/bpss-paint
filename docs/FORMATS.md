# File formats

Cork was discontinued on 26 November 2026. What is left of its formats is the one other apps still hold.

## Diagrams inside other documents: PNG with a `foLK` chunk

Word Processor, Spreadsheet and Presentations hold a Cork diagram as an ordinary PNG picture (K3-08). Office and other viewers just show the picture.
- The picture is the first page's shapes at 2x, transparent around them.
- One private chunk named `foLK` sits just before `IEND`. Its data is the whole drawing as `.vsdx` bytes, with the usual PNG CRC.
- The name marks it ancillary, private and not safe to copy, so an editor that changes the pixels drops it.
- The apps' side is `bpss/shared/corkembed.py`. Double-click writes the picture to a temporary `Diagram.png` and starts `bpss-cork` on it (or `BPSS_CORK`). Each change to that file replaces the picture, keeping its place and scale.
- With Cork gone, double-clicking such a picture says it can't be edited; it stays a picture, and its file keeps the drawing.
