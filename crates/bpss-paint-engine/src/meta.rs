//! What a picture file says about itself besides its pixels (D10-12): print resolution, the
//! camera's EXIF block and the colour profile. Read from PNG and JPEG, written back to them, so
//! opening and saving a photo keeps them -- except that only harmless EXIF details are written
//! back (see `exif_for_saving`): no location and no thumbnail of the original.

use crate::deflate;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    /// Dots per inch across and down, when the file said.
    pub dpi: Option<(f32, f32)>,
    /// The EXIF block as stored after "Exif\0\0" (a little TIFF file: "II" or "MM" first).
    pub exif: Vec<u8>,
    /// An ICC colour profile.
    pub icc: Vec<u8>,
}

impl Meta {
    pub fn is_empty(&self) -> bool {
        self.dpi.is_none() && self.exif.is_empty() && self.icc.is_empty()
    }
}

fn be16(d: &[u8], i: usize) -> usize {
    ((d[i] as usize) << 8) | d[i + 1] as usize
}

/// The EXIF block with its orientation set to "upright": Draw has already turned the picture.
pub fn exif_upright(t: &[u8]) -> Vec<u8> {
    let mut t = t.to_vec();
    if t.len() < 8 || !(t.starts_with(b"II") || t.starts_with(b"MM")) {
        return Vec::new();
    }
    let le = t[0] == b'I';
    let r16 = |t: &[u8], i: usize| -> Option<u16> {
        let b = t.get(i..i + 2)?;
        Some(if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) })
    };
    let r32 = |t: &[u8], i: usize| -> Option<u32> {
        let b = t.get(i..i + 4)?;
        Some(if le { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) })
    };
    let Some(ifd) = r32(&t, 4).map(|v| v as usize) else { return t };
    let Some(n) = r16(&t, ifd).map(|v| v as usize) else { return t };
    for i in 0..n {
        let e = ifd + 2 + i * 12;
        if r16(&t, e) == Some(0x0112) && e + 10 <= t.len() {
            let one = if le { [1u8, 0] } else { [0u8, 1] };
            t[e + 8..e + 10].copy_from_slice(&one);
        }
    }
    t
}

/// The EXIF block a saved copy carries. It is rebuilt rather than copied: only the camera's make
/// and model, the dates and an "upright" orientation are kept. Where the picture was taken (the GPS
/// block), the embedded thumbnail of the unedited picture, the maker's private notes, serial
/// numbers and the stale pixel sizes are all left out, so a crop or a painted-over area can't be
/// undone from the copy's own metadata.
pub fn exif_for_saving(t: &[u8]) -> Vec<u8> {
    if t.len() < 8 || !(t.starts_with(b"II") || t.starts_with(b"MM")) {
        return Vec::new();
    }
    let le = t[0] == b'I';
    let r16 = |i: usize| -> Option<u16> {
        let b = t.get(i..i.checked_add(2)?)?;
        Some(if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) })
    };
    let r32 = |i: usize| -> Option<u32> {
        let b = t.get(i..i.checked_add(4)?)?;
        Some(if le { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) })
    };
    // An ASCII entry's text (without its ending NUL), if the entry is one and is sensible.
    let ascii = |e: usize| -> Option<Vec<u8>> {
        if r16(e + 2)? != 2 {
            return None;
        }
        let n = r32(e + 4)? as usize;
        if n == 0 || n > 256 {
            return None;
        }
        let at = if n <= 4 { e + 8 } else { r32(e + 8)? as usize };
        let mut s = t.get(at..at.checked_add(n)?)?.to_vec();
        while s.last() == Some(&0) {
            s.pop();
        }
        if s.is_empty() || s.iter().any(|&c| c < 0x20 || c > 0x7E) {
            return None;
        }
        Some(s)
    };
    // (tag, text) pairs worth keeping from one IFD
    let pick = |ifd: usize, keep: &[u16]| -> Vec<(u16, Vec<u8>)> {
        let mut v = Vec::new();
        let Some(n) = r16(ifd) else { return v };
        for i in 0..(n as usize).min(512) {
            let e = ifd + 2 + i * 12;
            let Some(tag) = r16(e) else { break };
            if keep.contains(&tag) {
                if let Some(s) = ascii(e) {
                    v.push((tag, s));
                }
            }
        }
        v
    };
    let Some(ifd0) = r32(4).map(|v| v as usize) else { return Vec::new() };
    // make, model, date and time
    let mut main = pick(ifd0, &[0x010F, 0x0110, 0x0132]);
    main.sort_by_key(|p| p.0);
    main.dedup_by_key(|p| p.0);
    let mut sub = Vec::new();
    if let Some(n) = r16(ifd0) {
        for i in 0..(n as usize).min(512) {
            let e = ifd0 + 2 + i * 12;
            if r16(e) == Some(0x8769) {
                if let Some(o) = r32(e + 8) {
                    // when taken, when digitised
                    sub = pick(o as usize, &[0x9003, 0x9004]);
                    sub.sort_by_key(|p| p.0);
                    sub.dedup_by_key(|p| p.0);
                }
                break;
            }
        }
    }

    // Written little-endian: IFD0 (entries in tag order), the Exif IFD, then the texts.
    let n0 = main.len() + 1 + usize::from(!sub.is_empty());
    let ifd0_len = 2 + n0 * 12 + 4;
    let sub_at = 8 + ifd0_len;
    let sub_len = if sub.is_empty() { 0 } else { 2 + sub.len() * 12 + 4 };
    let mut data_at = sub_at + sub_len;
    let mut out = b"II\x2a\0\x08\0\0\0".to_vec();
    let mut data = Vec::new();
    let entry = |out: &mut Vec<u8>, data: &mut Vec<u8>, data_at: &mut usize, tag: u16, s: &[u8]| {
        let mut s = s.to_vec();
        s.push(0);
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&(s.len() as u32).to_le_bytes());
        if s.len() <= 4 {
            s.resize(4, 0);
            out.extend_from_slice(&s);
        } else {
            out.extend_from_slice(&(*data_at as u32).to_le_bytes());
            if s.len() % 2 == 1 {
                s.push(0);
            }
            *data_at += s.len();
            data.extend_from_slice(&s);
        }
    };
    out.extend_from_slice(&(n0 as u16).to_le_bytes());
    for (tag, s) in main.iter().filter(|p| p.0 < 0x0112) {
        entry(&mut out, &mut data, &mut data_at, *tag, s);
    }
    // orientation: upright, Draw has already turned the picture
    out.extend_from_slice(&[0x12, 0x01, 3, 0, 1, 0, 0, 0, 1, 0, 0, 0]);
    for (tag, s) in main.iter().filter(|p| p.0 > 0x0112) {
        entry(&mut out, &mut data, &mut data_at, *tag, s);
    }
    if !sub.is_empty() {
        out.extend_from_slice(&[0x69, 0x87, 4, 0, 1, 0, 0, 0]);
        out.extend_from_slice(&(sub_at as u32).to_le_bytes());
    }
    // no next IFD: no thumbnail
    out.extend_from_slice(&[0, 0, 0, 0]);
    if !sub.is_empty() {
        out.extend_from_slice(&(sub.len() as u16).to_le_bytes());
        for (tag, s) in &sub {
            entry(&mut out, &mut data, &mut data_at, *tag, s);
        }
        out.extend_from_slice(&[0, 0, 0, 0]);
    }
    out.extend_from_slice(&data);
    out
}

/// A JPEG's metadata: JFIF density, APP1 EXIF and the APP2 colour profile (in its pieces).
pub fn from_jpeg(d: &[u8]) -> Meta {
    let mut m = Meta::default();
    let mut icc: Vec<(u8, Vec<u8>)> = Vec::new();
    let mut pos = 2;
    while pos + 4 <= d.len() && d[pos] == 0xFF {
        let mk = d[pos + 1];
        if mk == 0xD8 || (0xD0..=0xD7).contains(&mk) || mk == 0x01 || mk == 0xFF {
            pos += if mk == 0xFF { 1 } else { 2 };
            continue;
        }
        if mk == 0xDA || mk == 0xD9 {
            break;
        }
        let len = be16(d, pos + 2);
        if len < 2 || pos + 2 + len > d.len() {
            break;
        }
        let s = &d[pos + 4..pos + 2 + len];
        match mk {
            0xE0 if s.starts_with(b"JFIF\0") && s.len() >= 12 => {
                let (units, x, y) = (s[7], be16(s, 8) as f32, be16(s, 10) as f32);
                if x > 0.0 && y > 0.0 {
                    match units {
                        1 => m.dpi = Some((x, y)),
                        2 => m.dpi = Some((x * 2.54, y * 2.54)),
                        _ => {}
                    }
                }
            }
            0xE1 if s.starts_with(b"Exif\0\0") && m.exif.is_empty() => m.exif = s[6..].to_vec(),
            0xE2 if s.starts_with(b"ICC_PROFILE\0") && s.len() > 14 => icc.push((s[12], s[14..].to_vec())),
            _ => {}
        }
        pos += 2 + len;
    }
    icc.sort_by_key(|p| p.0);
    m.icc = icc.into_iter().flat_map(|p| p.1).collect();
    m
}

/// The segments to put after a JPEG's start marker: JFIF with the resolution, then EXIF and the
/// colour profile.
pub fn jpeg_segments(m: &Meta) -> Vec<u8> {
    let mut out = Vec::new();
    let (dx, dy) = m.dpi.unwrap_or((96.0, 96.0));
    let (dx, dy) = (dx.round().clamp(1.0, 65535.0) as u16, dy.round().clamp(1.0, 65535.0) as u16);
    out.extend_from_slice(&[0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 1, 1]);
    out.extend_from_slice(&dx.to_be_bytes());
    out.extend_from_slice(&dy.to_be_bytes());
    out.extend_from_slice(&[0, 0]);
    let exif = exif_for_saving(&m.exif);
    if !exif.is_empty() && exif.len() + 8 <= 65535 {
        let len = exif.len() + 8;
        out.extend_from_slice(&[0xFF, 0xE1, (len >> 8) as u8, len as u8]);
        out.extend_from_slice(b"Exif\0\0");
        out.extend_from_slice(&exif);
    }
    if !m.icc.is_empty() {
        let pieces: Vec<&[u8]> = m.icc.chunks(65519).collect();
        if pieces.len() <= 255 {
            for (i, p) in pieces.iter().enumerate() {
                let len = p.len() + 16;
                out.extend_from_slice(&[0xFF, 0xE2, (len >> 8) as u8, len as u8]);
                out.extend_from_slice(b"ICC_PROFILE\0");
                out.push(i as u8 + 1);
                out.push(pieces.len() as u8);
                out.extend_from_slice(p);
            }
        }
    }
    out
}

/// A PNG's metadata: pHYs, iCCP and eXIf.
pub fn from_png(d: &[u8]) -> Meta {
    let mut m = Meta::default();
    let mut pos = 8;
    while pos + 12 <= d.len() {
        let len = u32::from_be_bytes([d[pos], d[pos + 1], d[pos + 2], d[pos + 3]]) as usize;
        let ty = &d[pos + 4..pos + 8];
        let start = pos + 8;
        if start + len + 4 > d.len() {
            break;
        }
        let b = &d[start..start + len];
        match ty {
            b"pHYs" if len >= 9 && b[8] == 1 => {
                let x = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f32 * 0.0254;
                let y = u32::from_be_bytes([b[4], b[5], b[6], b[7]]) as f32 * 0.0254;
                if x > 0.0 && y > 0.0 {
                    m.dpi = Some((x, y));
                }
            }
            b"iCCP" => {
                if let Some(z) = b.iter().position(|&c| c == 0) {
                    if z + 2 <= b.len() {
                        if let Ok(p) = deflate::zlib_decompress(&b[z + 2..]) {
                            m.icc = p;
                        }
                    }
                }
            }
            b"eXIf" => m.exif = b.to_vec(),
            b"IDAT" | b"IEND" => {
                if ty == b"IEND" {
                    break;
                }
            }
            _ => {}
        }
        pos = start + len + 4;
    }
    m
}

/// PNG chunks for the metadata, each as (type, body), to go before the pixel data.
pub fn png_chunks(m: &Meta) -> Vec<([u8; 4], Vec<u8>)> {
    let mut v = Vec::new();
    if let Some((x, y)) = m.dpi {
        let mut b = Vec::with_capacity(9);
        b.extend_from_slice(&((x / 0.0254).round() as u32).to_be_bytes());
        b.extend_from_slice(&((y / 0.0254).round() as u32).to_be_bytes());
        b.push(1);
        v.push((*b"pHYs", b));
    }
    if !m.icc.is_empty() {
        let mut b = b"ICC profile\0\0".to_vec();
        b.extend_from_slice(&deflate::zlib_compress(&m.icc, 6));
        v.push((*b"iCCP", b));
    }
    let exif = exif_for_saving(&m.exif);
    if !exif.is_empty() {
        v.push((*b"eXIf", exif));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exif_orientation_is_set_upright() {
        // little-endian TIFF: one entry, orientation 6
        let mut t = b"II\x2a\0\x08\0\0\0".to_vec();
        t.extend_from_slice(&[1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0]);
        let u = exif_upright(&t);
        assert_eq!(u[8 + 2 + 8], 1);
        assert_eq!(u.len(), t.len());
    }

    #[test]
    fn jpeg_segments_read_back() {
        let m = Meta { dpi: Some((300.0, 300.0)), exif: b"MM\0\x2a\0\0\0\x08\0\0".to_vec(), icc: vec![7u8; 70000] };
        let mut d = vec![0xFF, 0xD8];
        d.extend_from_slice(&jpeg_segments(&m));
        d.extend_from_slice(&[0xFF, 0xD9]);
        let back = from_jpeg(&d);
        assert_eq!((back.dpi, &back.icc), (m.dpi, &m.icc));
        assert_eq!(back.exif, exif_for_saving(&m.exif));
    }

    // SR-41: only harmless details go into a saved copy's EXIF
    #[test]
    fn saved_exif_keeps_only_harmless_details() {
        // big-endian TIFF: IFD0 = make "Cam", model "Model X1", orientation 6, GPS pointer;
        // next IFD (a thumbnail) at once after the GPS IFD
        let mut t = b"MM\0\x2a\0\0\0\x08".to_vec();
        let ent = |t: &mut Vec<u8>, tag: u16, ty: u16, n: u32, v: [u8; 4]| {
            t.extend_from_slice(&tag.to_be_bytes());
            t.extend_from_slice(&ty.to_be_bytes());
            t.extend_from_slice(&n.to_be_bytes());
            t.extend_from_slice(&v);
        };
        // IFD0 at 8: 4 entries -> 2 + 48 + 4 = 54 bytes, ends at 62; "Model X1\0" at 62 (9 bytes,
        // padded to 10); GPS IFD at 72: 1 entry -> 18 bytes, ends at 90; IFD1 at 90
        t.extend_from_slice(&4u16.to_be_bytes());
        ent(&mut t, 0x010F, 2, 4, *b"Cam\0");
        ent(&mut t, 0x0110, 2, 9, 62u32.to_be_bytes());
        ent(&mut t, 0x0112, 3, 1, [0, 6, 0, 0]);
        ent(&mut t, 0x8825, 4, 1, 72u32.to_be_bytes());
        t.extend_from_slice(&90u32.to_be_bytes());
        t.extend_from_slice(b"Model X1\0\0");
        t.extend_from_slice(&1u16.to_be_bytes());
        ent(&mut t, 0x0001, 2, 2, *b"N\0\0\0");
        t.extend_from_slice(&0u32.to_be_bytes());
        t.extend_from_slice(&1u16.to_be_bytes());
        ent(&mut t, 0x0201, 4, 1, 0u32.to_be_bytes());
        t.extend_from_slice(&0u32.to_be_bytes());
        let u = exif_for_saving(&t);
        assert!(u.starts_with(b"II\x2a\0\x08\0\0\0"));
        let r16 = |i: usize| u16::from_le_bytes([u[i], u[i + 1]]);
        let n = r16(8) as usize;
        let tags: Vec<u16> = (0..n).map(|i| r16(10 + i * 12)).collect();
        assert_eq!(tags, vec![0x010F, 0x0110, 0x0112]);
        assert_eq!(r16(10 + 2 * 12 + 8), 1, "not upright");
        let next = 10 + n * 12;
        assert_eq!(&u[next..next + 4], &[0, 0, 0, 0], "thumbnail IFD kept");
        assert!(u.windows(8).any(|w| w == b"Model X1"));
        // nothing that isn't a TIFF comes out empty
        assert!(exif_for_saving(b"junk").is_empty());
        assert!(exif_for_saving(b"II\x2a\0\xff\xff\xff\x7f").len() > 8);
    }
}
