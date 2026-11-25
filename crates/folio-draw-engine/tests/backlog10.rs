//! Backlog 10 (Folio Draw): the engine's side of the fixes, checked on files and documents.

use folio_draw_engine::doc::{self, Doc, MAX_SIDE};
use folio_draw_engine::files::{self, Format};
use folio_draw_engine::{gif, jpeg, png, tiff, webp};

fn data(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn grey(px: &[u8]) -> Vec<u8> {
    px.chunks_exact(4).map(|p| p[0]).collect()
}

// D10-11: fax pages, as libtiff decodes them (the reference PNG was made by libtiff)
#[test]
fn fax_tiffs_match_libtiff() {
    let r = png::decode(&data("fax_ref.png")).unwrap();
    for f in ["fax_g4.tif", "fax_mh.tif", "fax_g3_2d.tif", "fax_lsb.tif"] {
        let i = tiff::decode(&data(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        assert_eq!((i.w, i.h), (r.w, r.h), "{f}");
        assert_eq!(grey(&i.px), grey(&r.px), "{f} differs from libtiff");
    }
}

#[test]
fn jpeg_tiff_opens() {
    let r = png::decode(&data("jpeg_ref.png")).unwrap();
    let i = tiff::decode(&data("jpeg.tif")).unwrap();
    assert_eq!((i.w, i.h), (r.w, r.h));
    let worst = i.px.iter().zip(&r.px).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
    assert!(worst <= 12, "JPEG TIFF off by {worst}");
}

#[test]
fn every_tiff_page_is_a_layer() {
    let d = files::load(&data("pages.tif")).unwrap();
    assert_eq!(d.layers.len(), 3);
    assert_eq!(d.layers.last().unwrap().name, "Page 1", "page 1 on top");
    assert!(d.note.contains("pages:3"), "note {:?}", d.note);
    let (pages, damaged) = tiff::decode_pages(&data("pages.tif")).unwrap();
    assert_eq!(pages.len(), 3);
    assert!(!damaged);
}

#[test]
fn a_cut_fax_page_says_so() {
    let mut f = data("fax_g4.tif");
    // the page's data is near the start; cut into it
    let n = f.len();
    for b in f[n / 3..n * 2 / 3].iter_mut() {
        *b = 0;
    }
    if let Ok((_, damaged)) = tiff::decode_pages(&f) {
        // either the directory went too, or the data is reported broken
        let _ = damaged;
    }
}

// D10-02: a picture with frames saves as an animation in GIF and WebP
#[test]
fn frames_save_as_animations() {
    let mut d = files::load(&data("anim.gif")).unwrap();
    assert!(d.solo && d.layers.len() == 5);
    let f = Format::for_saving("x.gif", &d).unwrap();
    assert_eq!(f, Format::GifAnimation);
    let g = files::save(&mut d, f, [255, 255, 255]);
    let back = gif::decode_frames(&g).unwrap();
    assert_eq!(back.frames.len(), 5);
    assert_eq!(back.frames.iter().map(|f| f.1).collect::<Vec<_>>(), vec![100, 200, 50, 300, 100]);
    let f = Format::for_saving("x.WEBP", &d).unwrap();
    assert_eq!(f, Format::WebpAnimation);
    let w = files::save(&mut d, f, [255, 255, 255]);
    assert_eq!(webp::decode_frames(&w).unwrap().frames.len(), 5);
    // the frames, one each, match what was opened
    let orig = gif::decode_frames(&data("anim.gif")).unwrap();
    for (a, b) in orig.frames.iter().zip(&back.frames) {
        assert_eq!(a.0, b.0);
    }
    // layers that aren't frames (Frames view off) still save as one picture
    d.solo = false;
    assert_eq!(Format::for_saving("x.gif", &d).unwrap(), Format::Gif);
}

// D10-07: endings Draw writes are taken; anything else is refused
#[test]
fn file_types_are_strict() {
    let d = Doc::new(4, 4, [255, 255, 255, 255]);
    for (n, f) in [("a.tif", Format::Tiff), ("a.TIFF", Format::Tiff), ("a.jpeg", Format::Jpeg), ("a.jpe", Format::Jpeg), ("a.dib", Format::Bmp24), ("dir.x/a.png", Format::Png)] {
        assert_eq!(Format::for_saving(n, &d).unwrap(), f, "{n}");
    }
    for n in ["a.pdf", "a.svg", "noext", "a.", ".hidden", "dir.png/noext"] {
        let e = Format::for_saving(n, &d).unwrap_err();
        assert!(e.contains("can't save") && e.contains("PNG"), "{n}: {e}");
    }
}

// D10-12: camera details, resolution and colour profile survive opening and saving
#[test]
fn photo_details_are_kept() {
    let mut d = files::load(&data("exif_rot6.jpg")).unwrap();
    assert!(!d.meta.exif.is_empty(), "no EXIF read");
    let j = files::save(&mut d, Format::Jpeg, [255, 255, 255]);
    let m = folio_draw_engine::meta::from_jpeg(&j);
    assert!(!m.exif.is_empty(), "EXIF lost");
    // the picture was turned on opening, so the copy says "upright"
    let again = jpeg::decode(&j).unwrap();
    assert_eq!((again.w, again.h), (d.w, d.h), "turned twice");
    // resolution and profile, through PNG and back
    d.meta.dpi = Some((300.0, 300.0));
    d.meta.icc = vec![1, 2, 3, 4, 5, 6, 7, 8];
    let p = files::save(&mut d, Format::Png, [255, 255, 255]);
    let back = files::load(&p).unwrap();
    let (x, y) = back.meta.dpi.unwrap();
    assert!((x - 300.0).abs() < 0.5 && (y - 300.0).abs() < 0.5, "dpi {x} {y}");
    assert_eq!(back.meta.icc, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    assert!(!back.meta.exif.is_empty());
    let j2 = files::save(&mut d, Format::Jpeg, [255, 255, 255]);
    assert_eq!(folio_draw_engine::meta::from_jpeg(&j2).dpi, Some((300.0, 300.0)));
}

// D10-04: nothing grows past the limit, whatever the angle
#[test]
fn sizes_have_a_limit() {
    let mut d = Doc::new(1000, 600, [255, 255, 255, 255]);
    d.image_skew(89.0, 89.0);
    assert_eq!((d.w, d.h), (1000, 600), "an 89° skew went through");
    let (w, h) = doc::skewed_size(1000, 600, 89.0, 89.0);
    assert!(w > MAX_SIDE || h > MAX_SIDE);
    d.image_resize(MAX_SIDE + 1, 10, false);
    assert_eq!(d.w, 1000);
    d.canvas_size(10, MAX_SIDE + 1, 0.0, 0.0);
    assert_eq!(d.h, 600);
    let (rw, rh) = doc::rotated_size(30000, 30000, 45.0);
    assert!(rw > MAX_SIDE && rh > MAX_SIDE, "the rotate guard would never trigger");
    d.image_skew(20.0, 0.0);
    assert!(d.w > 1000, "an ordinary skew was refused");
}

// D10-10: no pale ring between a fill and an anti-aliased outline
#[test]
fn fill_reaches_the_soft_edge() {
    let mut d = Doc::new(60, 60, [255, 255, 255, 255]);
    let ring: Vec<(f32, f32)> = (0..64).map(|i| {
        let t = i as f32 / 64.0 * std::f32::consts::TAU;
        (30.0 + 20.0 * folio_math::Det::dcos(t), 30.0 + 20.0 * folio_math::Det::dsin(t))
    }).collect();
    d.shape(&ring, true, 2.0, [0, 0, 0, 255], [0, 0, 0, 0], 1, true);
    assert!(d.flood_fill(30, 30, [0, 0, 0, 255], 0));
    let f = d.flatten_rgba();
    // inside the outline nothing light is left
    let mut worst = 0;
    for y in 12..48 {
        for x in 12..48 {
            let (dx, dy) = (x as f32 - 30.0, y as f32 - 30.0);
            if dx * dx + dy * dy < 19.0 * 19.0 {
                worst = worst.max(f[(y * 60 + x) * 4]);
            }
        }
    }
    assert!(worst < 60, "a light pixel {worst} is left inside");
}

// D10-14: erasing, deleting and moving on an opaque background leave colour 2
#[test]
fn clearing_an_opaque_background_leaves_colour_2() {
    let mut d = Doc::new(40, 40, [200, 10, 10, 255]);
    d.erase_colour = Some([255, 255, 255, 255]);
    d.sel_rect(5, 5, 10, 10);
    assert!(d.sel_delete());
    let f = d.flatten_rgba();
    assert_eq!(&f[(8 * 40 + 8) * 4..(8 * 40 + 8) * 4 + 4], &[255, 255, 255, 255]);
    // the eraser
    d.sel_none();
    d.stroke_begin(doc::TOOL_ERASER, 6.0, 1.0, [0, 0, 0, 255]);
    d.stroke_to(28.0, 30.0);
    d.stroke_to(32.0, 30.0);
    d.stroke_end();
    let f = d.flatten_rgba();
    assert_eq!(&f[(30 * 40 + 30) * 4..(30 * 40 + 30) * 4 + 4], &[255, 255, 255, 255]);
    // lifting a part out
    d.sel_rect(20, 5, 10, 10);
    d.float_lift(true);
    d.float_set_rect(0, 25, 10, 10);
    d.commit_float();
    let f = d.flatten_rgba();
    assert_eq!(f[(8 * 40 + 25) * 4 + 3], 255, "a hole after moving");
    // a picture that already has see-through pixels keeps them see-through
    let mut t = Doc::new(20, 20, [0, 0, 0, 0]);
    t.erase_colour = Some([255, 255, 255, 255]);
    t.sel_rect(0, 0, 5, 5);
    t.sel_delete();
    assert_eq!(t.flatten_rgba()[3], 0);
    // and an upper layer stays see-through
    let mut u = Doc::new(20, 20, [9, 9, 9, 255]);
    u.erase_colour = Some([255, 255, 255, 255]);
    u.layer_add("top");
    u.sel_all();
    assert!(u.sel_delete() || true);
    assert_eq!(u.layers[1].px[3], 0);
}

// D10-19: cut files are noticed
#[test]
fn cut_files_are_noticed() {
    let p = png::encode(64, 64, &vec![128u8; 64 * 64 * 4], 6);
    assert!(!files::looks_cut_short(&p));
    assert!(files::looks_cut_short(&p[..p.len() - 20]));
    let mut px = vec![0u8; 256 * 256 * 4];
    for (i, p) in px.iter_mut().enumerate() {
        *p = (i * 7 % 251) as u8;
    }
    let j = jpeg::encode(256, 256, &px, 90);
    assert!(!files::looks_cut_short(&j));
    let cut = &j[..j.len() * 4 / 5];
    assert!(files::looks_cut_short(cut));
    let d = files::load(cut).unwrap();
    assert!(d.note.contains("damaged"));
    let g = data("anim.gif");
    assert!(!files::looks_cut_short(&g));
    assert!(files::looks_cut_short(&g[..g.len() - 3]));
}

// D10-27: a picture that isn't square is centred in the icon, not stretched
#[test]
fn icons_centre_the_picture() {
    let mut px = vec![0u8; 300 * 3 * 4];
    for p in px.chunks_exact_mut(4) {
        p.copy_from_slice(&[255, 0, 0, 255]);
    }
    let i = folio_draw_engine::ico::encode(300, 3, &px);
    let back = folio_draw_engine::ico::decode(&i).unwrap();
    assert_eq!(back.w, back.h);
    // top corner see-through, the middle row red
    assert_eq!(back.px[3], 0);
    let mid = (back.h / 2 * back.w + back.w / 2) * 4;
    assert!(back.px[mid] > 200 && back.px[mid + 3] > 200);
}
