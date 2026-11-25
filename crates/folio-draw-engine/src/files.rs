//! Opening and saving pictures by content, in every format the engine codes itself.

use crate::doc::Doc;
use crate::{bmp, gif, ico, jpeg, ora, png, psd, tiff, webp};

/// Formats Draw saves, as the Save As list names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    OpenRaster,
    Bmp24,
    Bmp32,
    Jpeg,
    Gif,
    GifAnimation,
    Webp,
    WebpAnimation,
    Tiff,
    Ico,
    Psd,
}

impl Format {
    /// The format a file name asks for (the last dot), PNG when it says nothing known.
    pub fn from_name(name: &str) -> Format {
        Format::from_ext(&ext_of(name)).unwrap_or(Format::Png)
    }

    /// The format an ending names (lower or upper case, no dot), if Draw writes it.
    pub fn from_ext(ext: &str) -> Option<Format> {
        Some(match ext.to_ascii_lowercase().as_str() {
            "png" => Format::Png,
            "ora" => Format::OpenRaster,
            "bmp" | "dib" => Format::Bmp24,
            "jpg" | "jpeg" | "jpe" | "jfif" => Format::Jpeg,
            "gif" => Format::Gif,
            "webp" => Format::Webp,
            "tif" | "tiff" => Format::Tiff,
            "ico" => Format::Ico,
            "psd" => Format::Psd,
            _ => return None,
        })
    }

    /// The format to save a document in under this name: refused when the ending isn't one
    /// Draw writes; a GIF or WebP of a picture with frames (Frames view, more than one frame)
    /// is written as an animation (D10-02, D10-07).
    pub fn for_saving(name: &str, doc: &Doc) -> Result<Format, String> {
        let ext = ext_of(name);
        let f = Format::from_ext(&ext).ok_or_else(|| {
            let what = if ext.is_empty() { "a name with no ending".to_string() } else { format!(".{ext} files") };
            format!("Folio Draw can't save {what}. It saves {SAVE_NAMES}.")
        })?;
        let frames = doc.solo && doc.layers.len() > 1;
        Ok(match f {
            Format::Gif if frames => Format::GifAnimation,
            Format::Webp if frames => Format::WebpAnimation,
            f => f,
        })
    }
    /// Whether this format keeps layers (otherwise the picture is flattened).
    pub fn keeps_layers(self) -> bool {
        matches!(self, Format::OpenRaster | Format::Psd | Format::GifAnimation | Format::WebpAnimation)
    }
}

/// The quality JPEG files are saved at (D10-12: fixed, no dialog).
pub const JPEG_QUALITY: u32 = 90;

/// The endings Draw saves, first the one it offers.
pub const SAVE_EXTS: &[&str] = &["png", "jpg", "jpeg", "jpe", "bmp", "dib", "gif", "webp", "tif", "tiff", "ico", "ora", "psd"];
/// The same, in words.
pub const SAVE_NAMES: &str = "PNG, JPEG (.jpg), BMP, GIF, WebP, TIFF (.tif), icons (.ico), OpenRaster (.ora) and Photoshop (.psd)";

/// A file name's ending, lower case, without the dot ("" when it has none).
fn ext_of(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rfind('.') {
        Some(i) if i > 0 => base[i + 1..].to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// A picture file's bytes as a document: by content, not by name. Anything the person should
/// hear about how it came in is in the document's note (see `add_note`).
pub fn load(data: &[u8]) -> Result<Doc, String> {
    let mut d = load_inner(data)?;
    if looks_cut_short(data) {
        add_note(&mut d, "damaged");
    }
    if d.frames_truncated {
        add_note(&mut d, "frames-truncated");
    }
    Ok(d)
}

fn load_inner(data: &[u8]) -> Result<Doc, String> {
    if png::is_png(data) {
        png::decode(data).map(|i| Doc::from_rgba(i.w, i.h, i.px, "Background")).map(|mut d| {
            d.meta = crate::meta::from_png(data);
            d
        })
    } else if bmp::is_bmp(data) {
        bmp::decode(data).map(|i| Doc::from_rgba(i.w, i.h, i.px, "Background"))
    } else if jpeg::is_jpeg(data) {
        jpeg::decode(data).map(|i| Doc::from_rgba(i.w, i.h, i.px, "Background")).map(|mut d| {
            d.meta = crate::meta::from_jpeg(data);
            d
        })
    } else if gif::is_gif(data) {
        gif::decode_frames(data).map(frames_doc)
    } else if webp::is_webp(data) {
        webp::decode_frames(data).map(frames_doc)
    } else if tiff::is_tiff(data) {
        tiff::decode_pages(data).map(|(pages, damaged)| {
            let mut d = pages_doc(pages);
            if damaged {
                add_note(&mut d, "damaged");
            }
            d
        })
    } else if ico::is_ico(data) {
        ico::decode(data).map(|i| Doc::from_rgba(i.w, i.h, i.px, "Background"))
    } else if data.len() > 4 && &data[..4] == b"PK\x03\x04" {
        ora::load(data)
    } else if psd::is_psd(data) {
        psd::load(data)
    } else {
        Err("Folio Draw can't read this kind of picture.".into())
    }
}

/// Add a note for the opener to show ("damaged", "frames-truncated", "pages:N"...).
pub fn add_note(doc: &mut Doc, code: &str) {
    if !doc.note.split(',').any(|n| n == code) {
        if !doc.note.is_empty() {
            doc.note.push(',');
        }
        doc.note.push_str(code);
    }
}

/// Whether a file stops before it should (D10-19): a PNG without its end chunk or with a
/// chunk cut short, a JPEG without its end marker, a GIF without its trailer.
pub fn looks_cut_short(data: &[u8]) -> bool {
    if png::is_png(data) {
        let mut pos = 8;
        while pos + 12 <= data.len() {
            let len = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
            if &data[pos + 4..pos + 8] == b"IEND" {
                return false;
            }
            pos = match (pos + 12).checked_add(len) {
                Some(p) if p <= data.len() => p,
                _ => return true,
            };
        }
        return true;
    }
    if jpeg::is_jpeg(data) {
        let tail = &data[data.len().saturating_sub(8192)..];
        return !tail.windows(2).any(|w| w == [0xFF, 0xD9]);
    }
    if gif::is_gif(data) {
        let end = data.iter().rposition(|&b| b != 0).unwrap_or(0);
        return data[end] != 0x3B;
    }
    false
}

/// Pages as layers, the first page on top; a canvas big enough for the biggest.
fn pages_doc(pages: Vec<crate::png::Image>) -> Doc {
    if pages.len() == 1 {
        let i = pages.into_iter().next().unwrap();
        return Doc::from_rgba(i.w, i.h, i.px, "Background");
    }
    let (w, h) = pages.iter().fold((1, 1), |a, p| (a.0.max(p.w), a.1.max(p.h)));
    let n = pages.len();
    let mut doc = Doc::empty(w, h);
    for (i, p) in pages.into_iter().enumerate().rev() {
        let mut px = vec![0u8; w * h * 4];
        for y in 0..p.h {
            px[y * w * 4..(y * w + p.w) * 4].copy_from_slice(&p.px[y * p.w * 4..(y + 1) * p.w * 4]);
        }
        doc.push_layer(&format!("Page {}", i + 1), px, 1.0, true, 0);
    }
    doc.active = n - 1;
    add_note(&mut doc, &format!("pages:{n}"));
    doc
}

/// A picture file's bytes as one RGBA image (for pasting or inserting a picture).
pub fn decode(data: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let doc = load(data)?;
    Ok((doc.w, doc.h, doc.flatten_rgba()))
}

/// An animation as a document: every frame becomes a layer, bottom = first frame.
fn frames_doc(f: gif::Frames) -> Doc {
    if f.frames.len() == 1 {
        let (px, _) = f.frames.into_iter().next().unwrap();
        return Doc::from_rgba(f.w, f.h, px, "Background");
    }
    let mut doc = Doc::empty(f.w, f.h);
    for (i, (px, delay)) in f.frames.into_iter().enumerate() {
        doc.push_layer(&format!("Frame {}", i + 1), px, 1.0, true, 0);
        doc.layers.last_mut().unwrap().delay_ms = delay;
    }
    doc.active = 0;
    doc.solo = true;
    doc.gif_loop = f.loop_count.map_or(-1, |v| v as i32);
    doc.frames_truncated = f.truncated;
    doc
}

/// Layers as animation frames (bottom first), each with its opacity applied.
fn layer_frames(doc: &Doc) -> Vec<Vec<u8>> {
    doc.layers
        .iter()
        .map(|l| {
            let mut px = l.px.clone();
            if l.opacity < 1.0 {
                for p in px.chunks_exact_mut(4) {
                    p[3] = (p[3] as f32 * l.opacity + 0.5) as u8;
                }
            }
            px
        })
        .collect()
}

/// The document's bytes in a format; flattened formats are put on `matte` where they can't
/// keep see-through pixels.
pub fn save(doc: &mut Doc, format: Format, matte: [u8; 3]) -> Vec<u8> {
    doc.commit_float();
    let anim = |doc: &Doc| {
        let frames = layer_frames(doc);
        let lc = if doc.gif_loop < 0 { None } else { Some(doc.gif_loop.min(65535) as u16) };
        let delays: Vec<u32> = doc.layers.iter().map(|l| if l.delay_ms == 0 { 100 } else { l.delay_ms }).collect();
        (frames, delays, lc)
    };
    match format {
        Format::Png => png::encode_meta(doc.w, doc.h, &doc.flatten_rgba(), 7, &doc.meta),
        Format::OpenRaster => ora::save(doc),
        Format::Bmp24 => bmp::encode(doc.w, doc.h, &doc.flatten_rgba(), false, matte),
        Format::Bmp32 => bmp::encode(doc.w, doc.h, &doc.flatten_rgba(), true, [255, 255, 255]),
        Format::Jpeg => {
            let mut px = doc.flatten_rgba();
            for p in px.chunks_exact_mut(4) {
                let a = p[3] as u32;
                for k in 0..3 {
                    p[k] = ((p[k] as u32 * a + matte[k] as u32 * (255 - a) + 127) / 255) as u8;
                }
                p[3] = 255;
            }
            jpeg::encode_meta(doc.w, doc.h, &px, JPEG_QUALITY, &doc.meta)
        }
        Format::Gif => gif::encode(doc.w, doc.h, &doc.flatten_rgba()),
        Format::GifAnimation => {
            let (frames, delays, lc) = anim(doc);
            let refs: Vec<(&[u8], u32)> = frames.iter().zip(delays).map(|(f, d)| (f.as_slice(), d)).collect();
            gif::encode_animation(doc.w, doc.h, &refs, lc)
        }
        Format::Webp => webp::encode(doc.w, doc.h, &doc.flatten_rgba()),
        Format::WebpAnimation => {
            let (frames, delays, lc) = anim(doc);
            let refs: Vec<(&[u8], u32)> = frames.iter().zip(delays).map(|(f, d)| (f.as_slice(), d)).collect();
            webp::encode_animation(doc.w, doc.h, &refs, lc)
        }
        Format::Tiff => tiff::encode(doc.w, doc.h, &doc.flatten_rgba()),
        Format::Ico => ico::encode(doc.w, doc.h, &doc.flatten_rgba()),
        Format::Psd => psd::save(doc),
    }
}
