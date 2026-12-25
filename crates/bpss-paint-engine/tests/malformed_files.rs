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
