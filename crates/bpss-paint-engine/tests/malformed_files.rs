//! SR-62: damaged files are refused with a message, never a crash. Every reader is fed its own
//! good files cut short at many lengths and with bytes changed (a fixed, repeatable set), and
//! must return Ok or Err without panicking.

use bpss_paint_engine::doc::Doc;
use bpss_paint_engine::{emb, jpeg, png, psd, tiff, webp};
use std::panic::{catch_unwind, AssertUnwindSafe};

fn data(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// Cut and changed copies of `seed`, the same every run.
fn variants(seed: &[u8], changed: usize) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let n = seed.len();
    let mut cuts: Vec<usize> = (0..n.min(96)).collect();
    for k in 0..160 {
        cuts.push(n * k / 160);
    }
    cuts.extend([n.saturating_sub(1), n.saturating_sub(2), n.saturating_sub(5)]);
    for c in cuts {
        out.push(seed[..c.min(n)].to_vec());
    }
    let mut s: u64 = 0x9E37_79B9_7F4A_7C15 ^ n as u64;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    for _ in 0..changed {
        let mut v = seed.to_vec();
        if v.is_empty() {
            break;
        }
        let k = 1 + (rnd() % 6) as usize;
        for _ in 0..k {
            // mostly the headers, where the structure is
            let at = if rnd() % 3 != 0 { (rnd() as usize) % v.len().min(512) } else { (rnd() as usize) % v.len() };
            v[at] = match rnd() % 4 {
                0 => 0,
                1 => 0xFF,
                2 => v[at] ^ (1 << (rnd() % 8)),
                _ => rnd() as u8,
            };
        }
        out.push(v);
    }
    // the seed's start followed by noise
    for len in [16usize, 64, 300] {
        let mut v = seed[..seed.len().min(len)].to_vec();
        for _ in 0..200 {
            v.push(rnd() as u8);
        }
        out.push(v);
    }
    out
}

thread_local!(static WHERE: std::cell::RefCell<String> = Default::default());

fn check<T>(what: &str, seeds: &[Vec<u8>], read: impl Fn(&[u8]) -> Result<T, String>) {
    // one quiet hook for the whole run (tests run side by side): it notes where a reader panicked
    static HOOK: std::sync::Once = std::sync::Once::new();
    HOOK.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
            if at.contains("tests/malformed_files.rs") {
                eprintln!("{info}"); // this test's own verdict
            }
            WHERE.with(|w| *w.borrow_mut() = at);
        }))
    });
    let mut crashed = Vec::new();
    for (i, seed) in seeds.iter().enumerate() {
        assert!(read(seed).is_ok(), "{what}: seed {i} must open");
        let n = std::env::var("FUZZ_N").ok().and_then(|v| v.parse().ok()).unwrap_or(400);
        for (j, v) in variants(seed, n).iter().enumerate() {
            if catch_unwind(AssertUnwindSafe(|| {
                let _ = read(v);
            }))
            .is_err()
            {
                let at = WHERE.with(|w| w.borrow().clone());
                crashed.push(format!("seed {i} variant {j} ({} bytes) at {at}", v.len()));
            }
        }
    }
    assert!(crashed.is_empty(), "{what}: {} damaged files crashed the reader, e.g. {:?}", crashed.len(), &crashed[..crashed.len().min(40)]);
}

fn bands() -> png::Image {
    png::decode(&data("bands.png")).unwrap()
}

#[test]
fn damaged_jpegs_are_refused() {
    let b = bands();
    check(
        "JPEG",
        &[data("exif_rot6.jpg"), data("progressive_small.jpg"), jpeg::encode(b.w, b.h, &b.px, 85)],
        |d| jpeg::decode(d).map(|_| ()),
    );
}

#[test]
fn damaged_webps_are_refused() {
    let b = bands();
    let half = b.px.iter().map(|v| v / 2).collect::<Vec<u8>>();
    check(
        "WebP",
        &[
            data("lossy_small.webp"),
            webp::encode(b.w, b.h, &b.px),
            webp::encode_animation(b.w, b.h, &[(&b.px[..], 100), (&half[..], 100)], Some(0)),
        ],
        |d| webp::decode_frames(d).map(|_| ()),
    );
}

#[test]
fn damaged_embroidery_is_refused() {
    let p = emb::formats::read(&emb::formats::write_pes(&sample(), "x")).unwrap();
    check(
        "embroidery",
        &[
            emb::formats::write_pes(&p, "fuzz"),
            emb::formats::write_pec_file(&p, "fuzz"),
            emb::formats::write_dst(&p, "fuzz"),
            emb::formats2::write_jef(&p, "20261225120000"),
            emb::formats2::write_xxx(&p),
            emb::formats2::write_vp3(&p, "fuzz"),
        ],
        |d| emb::formats::read(d).map(|_| ()),
    );
    check("EXP", &[emb::formats2::write_exp(&p)], |d| emb::formats::read_named(d, "exp").map(|_| ()));
    // too short to hold a version
    for d in [&b"#PES"[..], b"#PES00", b"#PEC0001"] {
        assert!(emb::formats::read(d).is_err());
    }
}

#[test]
fn damaged_tiffs_are_refused() {
    let b = bands();
    check(
        "TIFF",
        &[data("pages.tif"), data("jpeg.tif"), data("fax_g4.tif"), tiff::encode(b.w, b.h, &b.px)],
        |d| tiff::decode_pages(d).map(|_| ()),
    );
}

#[test]
fn damaged_photoshop_files_are_refused() {
    let b = bands();
    let doc = Doc::from_rgba(b.w, b.h, b.px.clone(), "bands");
    check("PSD", &[psd::save(&doc)], |d| psd::load(d).map(|_| ()));
}

fn sample() -> emb::plan::Plan {
    use emb::plan::*;
    let red = Thread { rgb: [237, 23, 31], pec: Some(5), name: "Red".into() };
    let black = Thread { rgb: [0, 0, 0], pec: Some(20), name: "Black".into() };
    let mut a = vec![(-10.0, -10.0, JUMP), (-10.0, -10.0, ST)];
    for i in 0..50 {
        a.push((-10.0 + i as f32 * 0.4, if i % 2 == 0 { -10.0 } else { -5.0 }, ST));
    }
    a.push((10.0, 10.0, TRIM));
    a.push((15.0, 12.0, JUMP));
    a.push((15.0, 12.0, ST));
    let b = vec![(0.0, 20.0, JUMP), (0.0, 20.0, ST), (3.5, 20.0, ST), (6.9, 21.0, ST)];
    Plan { blocks: vec![Block { thread: red, cmds: a, stop: false }, Block { thread: black, cmds: b, stop: false }] }
}

/// A tiny uncompressed TIFF whose tiles claim to be `tw` × `th` pixels.
fn tiled_tiff(tw: u32, th: u32) -> Vec<u8> {
    let entries: [(u16, u16, u32); 8] = [(256, 4, 16), (257, 4, 16), (258, 3, 8), (259, 3, 1), (262, 3, 1), (322, 4, tw), (323, 4, th), (324, 4, 8 + 2 + 9 * 12 + 4)];
    let mut d = b"II*\0".to_vec();
    d.extend_from_slice(&8u32.to_le_bytes());
    d.extend_from_slice(&9u16.to_le_bytes());
    let put = |d: &mut Vec<u8>, tag: u16, ty: u16, v: u32| {
        d.extend_from_slice(&tag.to_le_bytes());
        d.extend_from_slice(&ty.to_le_bytes());
        d.extend_from_slice(&1u32.to_le_bytes());
        d.extend_from_slice(&v.to_le_bytes());
    };
    for (t, ty, v) in entries {
        put(&mut d, t, ty, v);
    }
    put(&mut d, 325, 4, 256);
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend(std::iter::repeat(128u8).take(256));
    d
}

#[test]
fn tiff_tiles_have_a_limit() {
    // an ordinary 16 × 16 tile opens
    let ok = tiff::decode(&tiled_tiff(16, 16)).unwrap();
    assert_eq!((ok.w, ok.h), (16, 16));
    // tiles of a billion pixels a side are refused in words, not allocated
    let e = tiff::decode(&tiled_tiff(1 << 30, 1 << 30)).map(|_| ()).unwrap_err();
    assert!(e.contains("too large"), "{e}");
    let e = tiff::decode(&tiled_tiff(16, 1 << 24)).map(|_| ()).unwrap_err();
    assert!(e.contains("too large"), "{e}");
}

#[test]
fn photoshop_layers_have_a_limit() {
    let px = vec![200u8; 40 * 30 * 4];
    let mut doc = Doc::from_rgba(40, 30, px.clone(), "one");
    doc.push_layer("two", px.clone(), 1.0, true, 0);
    doc.push_layer("three", px, 1.0, true, 0);
    let mut d = psd::save(&doc);
    assert_eq!(psd::load(&d).unwrap().layers.len(), 3);
    // the same three layers on a 30,000-pixel-square canvas would need 14 GB
    d[14..18].copy_from_slice(&30000u32.to_be_bytes());
    d[18..22].copy_from_slice(&30000u32.to_be_bytes());
    let e = psd::load(&d).map(|_| ()).unwrap_err();
    assert!(e.contains("more memory"), "{e}");
}

fn crafted_zip(entries: &[(&str, &[u8], u16, Option<u32>, Option<&str>)]) -> Vec<u8> {
    use bpss_paint_engine::deflate::{crc32, deflate};
    let mut buf = Vec::new();
    let mut cds = Vec::new();
    for &(name, raw, method, fake_u, local_name_override) in entries {
        let body = if method == 8 { deflate(raw, 6) } else { raw.to_vec() };
        let crc = crc32(raw);
        let usize_ = fake_u.unwrap_or(raw.len() as u32);
        let lname = local_name_override.unwrap_or(name).as_bytes();
        let cname = name.as_bytes();
        let off = buf.len() as u32;
        buf.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        buf.extend_from_slice(&20u16.to_le_bytes());
        buf.extend_from_slice(&0x0800u16.to_le_bytes());
        buf.extend_from_slice(&method.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0x0021u16.to_le_bytes());
        buf.extend_from_slice(&crc.to_le_bytes());
        buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
        buf.extend_from_slice(&usize_.to_le_bytes());
        buf.extend_from_slice(&(lname.len() as u16).to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(lname);
        buf.extend_from_slice(&body);
        cds.push((cname.to_vec(), method, crc, body.len() as u32, usize_, off));
    }
    let cd_start = buf.len() as u32;
    for (cname, method, crc, csize, usize_, off) in &cds {
        buf.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        buf.extend_from_slice(&20u16.to_le_bytes());
        buf.extend_from_slice(&20u16.to_le_bytes());
        buf.extend_from_slice(&0x0800u16.to_le_bytes());
        buf.extend_from_slice(&method.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0x0021u16.to_le_bytes());
        buf.extend_from_slice(&crc.to_le_bytes());
        buf.extend_from_slice(&csize.to_le_bytes());
        buf.extend_from_slice(&usize_.to_le_bytes());
        buf.extend_from_slice(&(cname.len() as u16).to_le_bytes());
        buf.extend_from_slice(&[0; 12]);
        buf.extend_from_slice(&off.to_le_bytes());
        buf.extend_from_slice(cname);
    }
    let cd_size = buf.len() as u32 - cd_start;
    let n = cds.len() as u16;
    buf.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    buf.extend_from_slice(&[0; 4]);
    buf.extend_from_slice(&n.to_le_bytes());
    buf.extend_from_slice(&n.to_le_bytes());
    buf.extend_from_slice(&cd_size.to_le_bytes());
    buf.extend_from_slice(&cd_start.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf
}

#[test]
fn hostile_archives_and_oom_headers_are_refused() {
    use bpss_paint_engine::{deflate, gif, ora};

    // ORA with fake 4 GiB uncompressed size hint
    let z = crafted_zip(&[("stack.xml", b"<image w='1' h='1'><stack></stack></image>", 8, Some(0xFFFF_FFF0), None)]);
    let e = ora::load(&z).map(|_| ()).unwrap_err();
    assert!(e.contains("limit"), "{e}");

    // ORA with 20 MiB deflated stack.xml bomb
    let big = vec![0u8; 20 * 1024 * 1024];
    let z = crafted_zip(&[("stack.xml", &big, 8, None, None)]);
    let e = ora::load(&z).map(|_| ()).unwrap_err();
    assert!(e.contains("limit"), "{e}");

    // ORA with duplicate central-directory entry
    let xml = b"<image w='1' h='1'><stack></stack></image>";
    let z = crafted_zip(&[("stack.xml", xml, 0, None, None), ("stack.xml", xml, 0, None, None)]);
    let e = ora::load(&z).map(|_| ()).unwrap_err();
    assert!(e.contains("duplicate"), "{e}");

    // ORA with mismatched local header name
    let z = crafted_zip(&[("stack.xml", xml, 0, None, Some("FAKE.xml"))]);
    let e = ora::load(&z).map(|_| ()).unwrap_err();
    assert!(e.contains("mismatch"), "{e}");

    // GIF with 1x1 logical screen and 65535x65535 frame descriptor
    let mut g = b"GIF89a".to_vec();
    g.extend_from_slice(&1u16.to_le_bytes());
    g.extend_from_slice(&1u16.to_le_bytes());
    g.extend_from_slice(&[0x80, 0, 0, 0, 0, 0, 255, 255, 255, 0x2C]);
    g.extend_from_slice(&0u16.to_le_bytes());
    g.extend_from_slice(&0u16.to_le_bytes());
    g.extend_from_slice(&65535u16.to_le_bytes());
    g.extend_from_slice(&65535u16.to_le_bytes());
    g.extend_from_slice(&[0, 2, 2, 0x44, 1, 0, 0x3B]);
    assert!(gif::decode_frames(&g).is_err());

    // PNG 32768x32768 16-bit RGBA with tiny IDAT (would hint 8.58 GiB)
    let png_chunk = |out: &mut Vec<u8>, ty: &[u8; 4], body: &[u8]| {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(ty);
        out.extend_from_slice(body);
        let mut c = deflate::crc32_update(0, ty);
        c = deflate::crc32_update(c, body);
        out.extend_from_slice(&c.to_be_bytes());
    };
    let mut p = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&32768u32.to_be_bytes());
    ihdr.extend_from_slice(&32768u32.to_be_bytes());
    ihdr.extend_from_slice(&[16, 6, 0, 0, 0]);
    png_chunk(&mut p, b"IHDR", &ihdr);
    png_chunk(&mut p, b"IDAT", &deflate::zlib_compress(&[0, 0], 6));
    png_chunk(&mut p, b"IEND", &[]);
    assert!(png::decode(&p).is_err());

    // TIFF 10000x10000 with 20000x20000 tile, 8 spp, 16 bps (would allocate 1.6 GiB / 6.4 GiB)
    let entries: [(u16, u16, u32); 10] = [
        (256, 4, 10000),
        (257, 4, 10000),
        (258, 3, 16),
        (259, 3, 5),
        (262, 3, 2),
        (277, 3, 8),
        (322, 4, 20000),
        (323, 4, 20000),
        (324, 4, 8 + 2 + 10 * 12 + 4),
        (325, 4, 4),
    ];
    let mut t = b"II*\0".to_vec();
    t.extend_from_slice(&8u32.to_le_bytes());
    t.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for (tag, ty, v) in entries {
        t.extend_from_slice(&tag.to_le_bytes());
        t.extend_from_slice(&ty.to_le_bytes());
        t.extend_from_slice(&1u32.to_le_bytes());
        t.extend_from_slice(&v.to_le_bytes());
    }
    t.extend_from_slice(&0u32.to_le_bytes());
    t.extend_from_slice(&[0x80, 0, 1, 1]);
    assert!(tiff::decode(&t).is_err());

    // VP3 with negative block length must not overflow/panic
    let mut vp3 = emb::formats2::write_vp3(&sample(), "neg");
    // locate first block header [0, 5, 0] after the design header and flip its length to -1
    if let Some(pos) = vp3.windows(3).position(|w| w == [0, 5, 0]) {
        vp3[pos + 3..pos + 7].copy_from_slice(&(-1i32).to_be_bytes());
    }
    assert!(emb::formats::read(&vp3).is_err());
}
