//! SR-41: a saved copy of a photo doesn't carry where it was taken, nor a thumbnail of the
//! picture as it was before cropping or painting over.

use bpss_paint_engine::files::{self, Format};
use bpss_paint_engine::{jpeg, meta};

/// A little-endian EXIF block: make, orientation, a GPS block, and a thumbnail IFD whose JPEG
/// is `thumb`.
fn gps_exif(thumb: &[u8]) -> Vec<u8> {
    let mut t = b"II\x2a\0\x08\0\0\0".to_vec();
    let ent = |t: &mut Vec<u8>, tag: u16, ty: u16, n: u32, v: u32| {
        t.extend_from_slice(&tag.to_le_bytes());
        t.extend_from_slice(&ty.to_le_bytes());
        t.extend_from_slice(&n.to_le_bytes());
        t.extend_from_slice(&v.to_le_bytes());
    };
    // IFD0 at 8: 3 entries (2 + 36 + 4 = 42) -> ends at 50
    // GPS IFD at 50: 2 entries (2 + 24 + 4 = 30) -> ends at 80; latitude (3 rationals) at 80..104
    // IFD1 at 104: 2 entries (30) -> ends at 134; thumbnail at 134
    t.extend_from_slice(&3u16.to_le_bytes());
    ent(&mut t, 0x010F, 2, 4, u32::from_le_bytes(*b"Cam\0"));
    ent(&mut t, 0x0112, 3, 1, 1);
    ent(&mut t, 0x8825, 4, 1, 50);
    t.extend_from_slice(&104u32.to_le_bytes());
    t.extend_from_slice(&2u16.to_le_bytes());
    ent(&mut t, 0x0001, 2, 2, u32::from_le_bytes(*b"N\0\0\0"));
    ent(&mut t, 0x0002, 5, 3, 80);
    t.extend_from_slice(&0u32.to_le_bytes());
    for (n, d) in [(43u32, 1u32), (9, 1), (4321, 100)] {
        t.extend_from_slice(&n.to_le_bytes());
        t.extend_from_slice(&d.to_le_bytes());
    }
    assert_eq!(t.len(), 104);
    t.extend_from_slice(&2u16.to_le_bytes());
    ent(&mut t, 0x0201, 4, 1, 134);
    ent(&mut t, 0x0202, 4, 1, thumb.len() as u32);
    t.extend_from_slice(&0u32.to_le_bytes());
    t.extend_from_slice(thumb);
    t
}

fn tags(exif: &[u8]) -> (Vec<u16>, u32) {
    assert!(exif.starts_with(b"II"), "saved EXIF not little-endian");
    let r16 = |i: usize| u16::from_le_bytes([exif[i], exif[i + 1]]);
    let ifd = u32::from_le_bytes(exif[4..8].try_into().unwrap()) as usize;
    let n = r16(ifd) as usize;
    let t = (0..n).map(|i| r16(ifd + 2 + i * 12)).collect();
    let e = ifd + 2 + n * 12;
    (t, u32::from_le_bytes(exif[e..e + 4].try_into().unwrap()))
}

#[test]
fn cropped_copy_has_no_location_or_thumbnail() {
    let (w, h) = (64, 48);
    let px: Vec<u8> = (0..w * h).flat_map(|i| [(i % 251) as u8, (i % 7 * 30) as u8, 90, 255]).collect();
    let thumb = jpeg::encode(8, 6, &vec![200u8; 8 * 6 * 4], 80);
    let exif = gps_exif(&thumb);
    let plain = jpeg::encode(w, h, &px, 90);
    let mut photo = plain[..2].to_vec();
    let len = exif.len() + 8;
    photo.extend_from_slice(&[0xFF, 0xE1, (len >> 8) as u8, len as u8]);
    photo.extend_from_slice(b"Exif\0\0");
    photo.extend_from_slice(&exif);
    photo.extend_from_slice(&plain[2..]);

    let mut d = files::load(&photo).unwrap();
    assert_eq!(d.meta.exif, exif, "EXIF not read");
    d.crop(10, 10, 20, 20);
    for f in [Format::Jpeg, Format::Png] {
        let out = files::save(&mut d, f, [255, 255, 255]);
        let m = files::load(&out).unwrap().meta;
        assert!(!m.exif.is_empty(), "{f:?}: harmless details dropped too");
        let (t, next) = tags(&m.exif);
        assert!(!t.contains(&0x8825), "{f:?}: GPS IFD kept");
        assert!(t.contains(&0x010F), "{f:?}: camera make dropped");
        assert_eq!(next, 0, "{f:?}: thumbnail IFD kept");
        // neither the thumbnail's bytes nor the latitude are anywhere in the file
        assert!(!out.windows(thumb.len()).any(|x| x == thumb.as_slice()), "{f:?}: thumbnail in file");
        assert!(!out.windows(8).any(|x| x == [43, 0, 0, 0, 1, 0, 0, 0]), "{f:?}: latitude in file");
        assert_eq!(meta::exif_for_saving(&m.exif), m.exif, "{f:?}: not stable");
    }
}
