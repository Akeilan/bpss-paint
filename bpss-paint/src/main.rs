//! Paint on the portable base (D3-06). This is the version that ships: it matches what the
//! GTK one did, down to the file formats and the shape-layer descriptions, so documents move
//! between them.
// a window program on Windows, not a console one (its test output still goes to a pipe)
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod clip;
mod emb;
mod icons;
mod letters;
mod migrate;
mod page;
mod recovery;
mod ribbon_defs;
mod settings;
mod stabilizer;
mod uitest;
mod uitest_b10;

use bpss_kit::platform::{run, Image, WindowSpec};
use std::path::PathBuf;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn usage() {
    println!(
        "Usage: bpss-paint [FILE]\n       bpss-paint --ui-test [DIR] [--headless]\n       bpss-paint --convert IN OUT\n{EMB_HELP}       bpss-paint --version"
    );
}

const EMB_HELP: &str = "       bpss-paint --embroider PICTURE -o DESIGN.pes [--size 4x4] [--colours N]\n\
                        \x20                              [--threads brother|exact] [--crop]\n\
                        \x20        the output format follows the extension: .pes .dst .jef .exp .vp3 .xxx .pec\n\
                        \x20        --size     a hoop (4x4, 5x7, 6x10, 8x8, 8x12) or millimetres (100x100mm)\n\
                        \x20        --colours  exactly this many colours (the default works it out)\n\
                        \x20        --threads  brother (the 63-colour chart, the default) or exact\n\
                        \x20        --crop     trim the picture's border and fill the hoop\n";

/// `--embroider`: a picture (or an embroidery document) turned into a machine file.
fn embroider(args: &[String]) -> i32 {
    let (mut src, mut out, mut size, mut colours, mut threads, mut crop) = (None, None, "4x4".to_string(), 0u64, "brother".to_string(), false);
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let next = || args.get(i + 1).cloned();
        match a {
            "-o" | "--output" => match next() {
                Some(v) => {
                    out = Some(v);
                    i += 1;
                }
                None => return bad("--output needs a file name"),
            },
            "--size" => match next() {
                Some(v) => {
                    size = v;
                    i += 1;
                }
                None => return bad("--size needs a hoop"),
            },
            "--colours" | "--colors" => match next().and_then(|v| v.parse::<u64>().ok()) {
                Some(v) => {
                    colours = v.clamp(1, 30);
                    i += 1;
                }
                None => return bad("--colours needs a number"),
            },
            "--threads" => match next() {
                Some(v) if v == "brother" || v == "exact" => {
                    threads = v;
                    i += 1;
                }
                _ => return bad("--threads is brother or exact"),
            },
            "--crop" => crop = true,
            "-h" | "--help" => {
                println!("{EMB_HELP}");
                return 0;
            }
            v if src.is_none() && !v.starts_with('-') => src = Some(v.to_string()),
            v => return bad(&format!("unexpected argument {v}")),
        }
        i += 1;
    }
    let (Some(src), Some(out)) = (src, out) else { return bad("a picture and -o DESIGN are needed") };
    let ext = std::path::Path::new(&out).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !emb::FORMATS.iter().any(|(e, _)| *e == ext) {
        return bad(&format!("{out}: the name has to end in one of {}", emb::FORMATS.iter().map(|(e, _)| format!(".{e}")).collect::<Vec<_>>().join(" ")));
    }
    if let Some((a, b)) = size.to_lowercase().trim_end_matches("mm").split_once('x') {
        if a.trim().parse::<f32>().map(|v| v <= 0.0).unwrap_or(false) || b.trim().parse::<f32>().map(|v| v <= 0.0).unwrap_or(false) {
            return bad(&format!("--size {size}: both sides have to be more than zero"));
        }
    }
    let Some((hoop, hw, hh)) = emb::hoop_from(&size) else { return bad(&format!("no hoop holds {size}; the largest is {}", emb::HOOPS.last().map(|h| h.0).unwrap_or(""))) };
    if size.to_lowercase().ends_with("mm") {
        let _ = (hw, hh);
        eprintln!("bpss-paint: {size} fits the {} hoop; the design is made for that hoop", emb::HOOPS[hoop].0);
    }
    let mut doc = match app::DrawApp::load(std::path::Path::new(&src)) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("bpss-paint: can't open {src}: {e}");
            return 1;
        }
    };
    // an embroidery document is planned as it is; a picture is converted first
    let plan = if emb::settings(&doc).is_some() {
        match emb::make_plan(&doc) {
            Some(p) => p,
            None => {
                eprintln!("bpss-paint: there are no stitches in {src}");
                return 1;
            }
        }
    } else {
        match emb::design_from_picture(&mut doc, hoop, colours, &threads, crop) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("bpss-paint: {e}");
                return 1;
            }
        }
    };
    let stem: String = std::path::Path::new(&out).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Untitled".into());
    let bytes = match emb::write(&plan, &ext, &stem.chars().take(16).collect::<String>(), "20261106") {
        Ok(b) => b,
        Err(e) => {
            eprintln!("bpss-paint: {e}");
            return 1;
        }
    };
    if let Err(e) = bpss_kit::platform::atomic_write(std::path::Path::new(&out), &bytes) {
        eprintln!("bpss-paint: {e}");
        return 1;
    }
    let (x0, y0, x1, y1) = plan.bounds();
    let threads: Vec<String> = plan.blocks.iter().map(|b| if b.thread.name.is_empty() { format!("#{:02X}{:02X}{:02X}", b.thread.rgb[0], b.thread.rgb[1], b.thread.rgb[2]) } else { b.thread.name.clone() }).collect();
    println!(
        "{out}: {} stitches, {} colours ({}), {:.1} x {:.1} mm",
        plan.stitch_count(),
        plan.blocks.len(),
        threads.join(", "),
        x1 - x0,
        y1 - y0
    );
    0
}

fn bad(msg: &str) -> i32 {
    eprintln!("bpss-paint: {msg}\n\n{EMB_HELP}");
    2
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut file = None;
    let mut ui_test: Option<PathBuf> = None;
    let mut clip_dir: Option<PathBuf> = None;
    let mut headless = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--version" | "-v" => {
                println!("Paint {VERSION}");
                return;
            }
            "--help" | "-h" => {
                usage();
                return;
            }
            "--embroider" => std::process::exit(embroider(&args[i + 1..])),
            "--convert" => {
                let (Some(a), Some(b)) = (args.get(i + 1), args.get(i + 2)) else {
                    eprintln!("bpss-paint: --convert needs the picture to read and the file to write\n");
                    usage();
                    std::process::exit(2);
                };
                let r = app::DrawApp::load(std::path::Path::new(a)).and_then(|mut d| {
                    let f = bpss_paint_engine::files::Format::for_saving(b, &d)?;
                    let bytes = bpss_paint_engine::files::save(&mut d, f, [255, 255, 255]);
                    bpss_kit::platform::atomic_write(std::path::Path::new(b), &bytes)?;
                    Ok(d)
                });
                match r {
                    Ok(d) => {
                        // what the file couldn't keep, said on the side (D10-13, D10-19)
                        if !d.note.is_empty() {
                            if let Some(n) = app::note_words(&d.note) {
                                eprintln!("bpss-paint: {n}");
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("bpss-paint: {e}");
                        std::process::exit(1);
                    }
                }
                return;
            }
            "--write-icon" => {
                // Packaging: the app icon as a PNG of the given size.
                let (Some(out), Some(size)) = (args.get(i + 1), args.get(i + 2).and_then(|s| s.parse::<u32>().ok())) else { std::process::exit(2) };
                let pm = bpss_kit::icons::render_svg(icons::app_icon_svg(), size, size).expect("icon");
                std::fs::write(out, bpss_kit::gfx::encode_png(&pm)).expect("write icon");
                return;
            }
            "--write-icon-svg" => {
                let Some(out) = args.get(i + 1) else { std::process::exit(2) };
                std::fs::write(out, icons::app_icon_svg()).expect("write icon");
                return;
            }
            "--clip-relay" => {
                let Some(d) = args.get(i + 1) else { std::process::exit(2) };
                clip_dir = Some(PathBuf::from(d));
                i += 1;
            }
            "--ui-test" => {
                let next = args.get(i + 1).filter(|a| !a.starts_with("--"));
                ui_test = Some(next.map(PathBuf::from).unwrap_or_else(|| bpss_kit::platform::temp_dir().join("bpss-paint-ui")));
                if next.is_some() {
                    i += 1;
                }
            }
            "--headless" => headless = true,
            a if !a.starts_with('-') || a == "-" => file = Some(PathBuf::from(a)),
            a => {
                eprintln!("bpss-paint: there is no option {a}\n");
                usage();
                std::process::exit(2);
            }
        }
        i += 1;
    }
    if ui_test.is_none() {
        migrate::run(); // settings and file-type defaults made under the old name (1.16)
    }
    let (doc, path, err) = match &file {
        Some(p) => match app::DrawApp::load(p) {
            Ok(d) => (d, Some(p.clone()), None),
            Err(e) => (bpss_paint_engine::doc::Doc::new(1152, 648, [255, 255, 255, 255]), None, Some(e)),
        },
        None => (bpss_paint_engine::doc::Doc::new(1152, 648, [255, 255, 255, 255]), None, None),
    };
    let mut a = app::DrawApp::new(doc, path);
    if let Some(e) = err {
        a.dialog = Some(bpss_kit::ui::Dialog::new("info", "Can't open the file").note(&e).button("ok", "Close"));
    }
    if let Some(d) = ui_test {
        bpss_kit::platform::set_setting("BPSS_UI_DIR", &d);
        // tests never touch the user's settings
        if bpss_kit::platform::setting("BPSS_CONFIG_DIR").is_none() {
            bpss_kit::platform::set_setting("BPSS_CONFIG_DIR", &d.join("config"));
        }
        a.settings = settings::Settings::default();
        a.test = Some(uitest::UiTest::new(d));
    }
    if let Some(d) = clip_dir {
        a.clip = Some(clip::ClipRelay::new(d));
    }
    if a.test.is_none() && a.clip.is_none() && a.dialog.is_none() {
        a.show_notes();
        a.offer_recovery();
    }
    if headless {
        let mut frame = Vec::new();
        let code = bpss_kit::platform::run_headless(&mut a, 1280, 800, 1.0, 20_000, &mut frame).unwrap_or(3);
        std::process::exit(code);
    }
    let icon = bpss_kit::icons::render_svg(icons::app_icon_svg(), 64, 64).map(|pm| Image { w: 64, h: 64, rgba: bpss_kit::gfx::rgba_from_pixmap(&pm) });
    let code = run(a, WindowSpec { title: "BPSS Paint".into(), app_id: "org.bpss.Paint".into(), width: 1280, height: 800, icon });
    std::process::exit(code);
}
