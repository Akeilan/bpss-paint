//! The window test's steps for backlog 10: each fix driven the way a person would meet it.

use crate::app::{BackPage, DrawApp, Res, Tool};
use crate::uitest::{check, click_on, ctrl, drag_on, ev, key, px, shot, Step};
use bpss_paint_engine::doc::Doc;
use bpss_kit::platform::{self as services, Button, Event, Host, Key, Mods};
use std::path::{Path, PathBuf};

/// A fresh white picture of this size, saved (nothing unsaved), no file.
fn fresh(app: &mut DrawApp, r: &mut Res, w: usize, h: usize) {
    app.doc = Doc::new(w, h, [255, 255, 255, 255]);
    app.doc.mark_all();
    app.path = None;
    app.c1 = [0, 0, 0, 255];
    app.c2 = [255, 255, 255, 255];
    app.saved_for_test();
    app.fit();
    shot(app, r);
}

/// Press Enter in the File page's name box after typing a name there.
fn save_as_typed(app: &mut DrawApp, h: &mut dyn Host, r: &mut Res, name: &str) {
    app.open_back(BackPage::SaveAs);
    shot(app, r);
    if let Some(b) = app.back.as_mut() {
        b.files.name.set(name);
        b.files.name.focused = true;
    }
    key(app, h, r, Key::Enter, Mods::NONE);
}

fn arrow_menu(app: &mut DrawApp, h: &mut dyn Host, r: &mut Res, id: &str) -> Result<Vec<String>, String> {
    app.ribbon.select_tab("home");
    shot(app, r);
    let a = app.ribbon.arrow_rect_of(id).ok_or(format!("no arrow under {id}"))?;
    ev(app, h, r, Event::MouseMove { x: a.cx(), y: a.cy() });
    ev(app, h, r, Event::MouseDown { x: a.cx(), y: a.cy(), button: Button::Left, clicks: 1 });
    ev(app, h, r, Event::MouseUp { x: a.cx(), y: a.cy(), button: Button::Left });
    shot(app, r);
    Ok(app.menu.as_ref().map(|m| m.items.iter().map(|i| i.id.clone()).collect()).unwrap_or_default())
}

pub fn add(steps: &mut Vec<(String, Step)>, dir: &Path) {
    macro_rules! step {
        ($name:expr, $f:expr) => {
            steps.push(($name.to_string(), Box::new($f)));
        };
    }
    let d = dir.to_path_buf();

    step!("D10-01 the arrows under Select, Brushes and Paste open their menus", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 400, 300);
        let m = arrow_menu(app, h, r, "tool.select")?;
        check(m.iter().any(|i| i == "tool.freeselect") && m.iter().any(|i| i == "tool.wand") && m.iter().any(|i| i == "select-invert"), &format!("Select's menu: {m:?}"))?;
        let ir = app.menu.as_ref().and_then(|mm| mm.item_rect("tool.wand")).ok_or("no Magic wand row")?;
        ev(app, h, r, Event::MouseMove { x: ir.cx(), y: ir.cy() });
        ev(app, h, r, Event::MouseDown { x: ir.cx(), y: ir.cy(), button: Button::Left, clicks: 1 });
        ev(app, h, r, Event::MouseUp { x: ir.cx(), y: ir.cy(), button: Button::Left });
        check(app.tool == Tool::Wand, &format!("picking Magic wand left the tool at {:?}", app.tool))?;
        let m = arrow_menu(app, h, r, "tool.brush")?;
        check(m.iter().filter(|i| i.starts_with("brush:")).count() == 5 && m.iter().any(|i| i == "stabilizer"), &format!("Brushes' menu: {m:?}"))?;
        key(app, h, r, Key::Escape, Mods::NONE);
        let m = arrow_menu(app, h, r, "paste")?;
        check(m.iter().any(|i| i == "paste-layer") && m.iter().any(|i| i == "paste-file"), &format!("Paste's menu: {m:?}"))?;
        key(app, h, r, Key::Escape, Mods::NONE);
        app.menu = None;
        Ok(())
    });

    let d2 = d.clone();
    step!("D10-02 a picture with frames saves as an animation", move |app: &mut DrawApp, _h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 40, 30);
        let mut doc = Doc::empty(40, 30);
        for (i, c) in [[255u8, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]].iter().enumerate() {
            let mut p = vec![0u8; 40 * 30 * 4];
            for q in p.chunks_exact_mut(4) {
                q.copy_from_slice(c);
            }
            doc.push_layer(&format!("Frame {}", i + 1), p, 1.0, true, 0);
            doc.layers.last_mut().unwrap().delay_ms = 150;
        }
        doc.solo = true;
        app.doc = doc;
        let p = d2.join("b10-anim.gif");
        let _ = std::fs::remove_file(&p);
        check(app.save_to(&p), "it didn't save")?;
        check(app.flash_text().contains("animation of 3 frames"), &format!("said {:?}", app.flash_text()))?;
        let back = bpss_paint_engine::gif::decode_frames(&std::fs::read(&p).map_err(|e| e.to_string())?)?;
        check(back.frames.len() == 3 && back.frames.iter().all(|f| f.1 == 150), &format!("{} frames", back.frames.len()))?;
        let w = d2.join("b10-anim.webp");
        check(app.save_to(&w), "WebP didn't save")?;
        let wb = bpss_paint_engine::webp::decode_frames(&std::fs::read(&w).map_err(|e| e.to_string())?)?;
        check(wb.frames.len() == 3, &format!("WebP has {} frames", wb.frames.len()))
    });

    let d3 = d.clone();
    step!("D10-03 Save As asks before replacing another file", move |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 50, 50);
        app.path = Some(d3.join("b10-mine.png"));
        let other = d3.join("b10-other.png");
        std::fs::write(&other, b"keep me").map_err(|e| e.to_string())?;
        save_as_typed(app, h, r, "b10-other.png");
        check(app.dialog.as_ref().map(|x| x.id == "replace").unwrap_or(false), "no Replace? question")?;
        shot(app, r);
        // Cancel: nothing written, still on the File page
        let cancel = app.dialog.as_ref().and_then(|x| x.button_rect("cancel")).ok_or("no Cancel")?;
        ev(app, h, r, Event::MouseDown { x: cancel.cx(), y: cancel.cy(), button: Button::Left, clicks: 1 });
        ev(app, h, r, Event::MouseUp { x: cancel.cx(), y: cancel.cy(), button: Button::Left });
        check(std::fs::read(&other).map_err(|e| e.to_string())? == b"keep me", "it wrote after Cancel")?;
        check(app.back.is_some(), "Cancel left the File page")?;
        // Replace: written
        if let Some(b) = app.back.as_mut() {
            b.files.name.set("b10-other.png");
            b.files.name.focused = true;
        }
        key(app, h, r, Key::Enter, Mods::NONE);
        key(app, h, r, Key::Enter, Mods::NONE);
        let now = std::fs::read(&other).map_err(|e| e.to_string())?;
        check(now.starts_with(b"\x89PNG"), "Replace didn't write the picture")?;
        check(app.back.is_none() && app.path.as_deref() == Some(other.as_path()), &format!("not saved as the new name: back {} path {:?} dialog {:?}", app.back.is_some(), app.path, app.dialog.as_ref().map(|x| x.id.clone())))?;
        // its own file again: no question
        save_as_typed(app, h, r, "b10-other.png");
        check(app.dialog.is_none() && app.back.is_none(), "it asked about the picture's own file")
    });

    step!("D10-04 a size that won't fit is refused in words", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 1000, 600);
        services::set_setting("BPSS_PAINT_MEMORY", Path::new("200000000"));
        app.command("resize", h);
        app.dialog.as_mut().ok_or("no Resize box")?.set_text_for_test("w", "30000");
        key(app, h, r, Key::Enter, Mods::NONE);
        shot(app, r);
        let note = app.dialog.as_ref().map(|x| x.note_text()).unwrap_or_default();
        check(note.contains("memory") && note.contains("30000 × 18000"), &format!("said {note:?}"))?;
        check(app.doc.w == 1000 && !app.dirty(), "the picture changed")?;
        key(app, h, r, Key::Escape, Mods::NONE);
        app.dialog = None;
        services::set_setting("BPSS_PAINT_MEMORY", Path::new(""));
        app.command("skew", h);
        let dd = app.dialog.as_mut().ok_or("no Skew box")?;
        dd.set_text_for_test("x", "89");
        dd.set_text_for_test("y", "89");
        key(app, h, r, Key::Enter, Mods::NONE);
        let note = app.dialog.as_ref().map(|x| x.note_text()).unwrap_or_default();
        check(note.contains("32768"), &format!("an 89° skew said {note:?}"))?;
        app.dialog = None;
        check(app.doc.w == 1000, "the skew went through")?;
        // an ordinary skew still works
        app.command("skew", h);
        app.dialog.as_mut().ok_or("no Skew box")?.set_text_for_test("x", "10");
        key(app, h, r, Key::Enter, Mods::NONE);
        check(app.dialog.is_none() && app.doc.w > 1000, "a 10° skew was refused")?;
        Ok(())
    });

    step!("D10-04 a recovery copy is written and offered back", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 200, 100);
        app.set_tool(Tool::Pencil);
        drag_on(app, h, r, (20.0, 20.0), (150.0, 80.0), Button::Left);
        check(app.dirty(), "drawing didn't count as a change")?;
        app.recovery_now();
        let dir = services::config_dir("bpss-paint").join("recovery");
        let mine = dir.join(format!("{}.ora", services::process_id()));
        check(mine.is_file(), &format!("no copy at {}", mine.display()))?;
        // as if a Draw that is gone had left it
        let gone = dir.join("999999999.ora");
        std::fs::copy(&mine, &gone).map_err(|e| e.to_string())?;
        std::fs::write(gone.with_extension("txt"), "/srv/someone/Pictures/cat.png").map_err(|e| e.to_string())?;
        // saving clears this Draw's own copy
        let p = services::temp_dir().join(format!("bpss-b10-rec-{}.png", services::process_id()));
        check(app.save_to(&p), "didn't save")?;
        check(!mine.exists(), "the copy stayed after saving")?;
        fresh(app, r, 10, 10);
        app.offer_recovery();
        let note = app.dialog.as_ref().map(|x| x.note_text()).unwrap_or_default();
        check(note.contains("cat.png"), &format!("offer said {note:?}"))?;
        shot(app, r);
        key(app, h, r, Key::Enter, Mods::NONE);
        check(app.doc.w == 200 && app.dirty(), "the copy didn't open as unsaved work")?;
        check(app.doc_name() == "cat.png (recovered)", &format!("named {:?}", app.doc_name()))?;
        // SR-62: the copy stays until the recovered picture is saved
        check(gone.exists(), "the copy was thrown away as soon as it was opened")?;
        let p2 = services::temp_dir().join(format!("bpss-b10-rec2-{}.png", services::process_id()));
        check(app.save_to(&p2), "didn't save the recovered picture")?;
        check(!gone.exists(), "the old copy is still offered after saving")?;
        check(!gone.with_extension("txt").exists(), "the old copy's name stayed after saving")?;
        app.saved_for_test();
        h.redraw();
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&p2);
        Ok(())
    });

    step!("D10-05 the selection is the size dragged, and outside it starts a new one", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 600, 400);
        app.set_tool(Tool::Select);
        drag_on(app, h, r, (100.0, 100.0), (300.0, 200.0), Button::Left);
        check(app.doc.sel_bounds() == Some((100, 100, 300, 200)), &format!("bounds {:?}", app.doc.sel_bounds()))?;
        check(app.selection_text() == "Selection 200 × 100 px", &format!("status {:?}", app.selection_text()))?;
        // with the old reading, (320, 220) counted as inside and this moved the selection
        drag_on(app, h, r, (320.0, 220.0), (380.0, 260.0), Button::Left);
        check(app.doc.float.is_none(), "dragging outside moved the selection")?;
        check(app.doc.sel_bounds() == Some((320, 220, 380, 260)), &format!("new bounds {:?}", app.doc.sel_bounds()))?;
        app.command("select-none", h);
        Ok(())
    });

    step!("D10-06 after text, the picture layer is still the one drawn on", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 400, 300);
        app.set_tool(Tool::Text);
        click_on(app, h, r, 50.0, 50.0, Button::Left);
        app.dialog.as_mut().ok_or("no Text box")?.set_text_for_test("text", "Hello");
        key(app, h, r, Key::Enter, Mods::NONE);
        check(app.doc.layers.len() == 2 && !app.doc.layers[1].text.is_empty(), "no text layer")?;
        check(app.doc.active == 0, &format!("active layer {}", app.doc.active))?;
        // selecting and deleting now acts on the picture
        app.set_tool(Tool::Select);
        drag_on(app, h, r, (200.0, 150.0), (300.0, 250.0), Button::Left);
        key(app, h, r, Key::Delete, Mods::NONE);
        check(app.doc.layers[0].px[(200 * 400 + 250) * 4 + 3] == 255 && app.doc.history().0.last().copied() == Some("Delete"), "Delete didn't act on the picture")?;
        // the text is still editable with the Text tool
        app.set_tool(Tool::Text);
        click_on(app, h, r, 55.0, 55.0, Button::Left);
        let t = app.dialog.as_ref().map(|x| x.value("text")).unwrap_or_default();
        check(t == "Hello", &format!("the Text tool reopened {t:?}"))?;
        key(app, h, r, Key::Escape, Mods::NONE);
        app.dialog = None;
        Ok(())
    });

    let d7 = d.clone();
    step!("D10-07 Save As takes .tif and .jpeg, and refuses what it can't write", move |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 30, 30);
        app.path = Some(d7.join("b10-types.png"));
        let pdf = d7.join("b10-types.pdf");
        let _ = std::fs::remove_file(&pdf);
        save_as_typed(app, h, r, "b10-types.pdf");
        let err = app.back.as_ref().map(|b| b.files.error.clone()).unwrap_or_default();
        check(err.contains(".pdf") && !pdf.exists(), &format!("error {err:?}"))?;
        shot(app, r);
        key(app, h, r, Key::Escape, Mods::NONE);
        for (name, magic) in [("b10-types.tif", &b"II*\0"[..]), ("b10-types.jpeg", &[0xFF, 0xD8][..])] {
            let p = d7.join(name);
            let _ = std::fs::remove_file(&p);
            save_as_typed(app, h, r, name);
            let got = std::fs::read(&p).map_err(|e| format!("{name}: {e}"))?;
            check(got.starts_with(magic), &format!("{name} isn't that kind of file"))?;
        }
        Ok(())
    });

    step!("D10-08 a click with Select clears; a click away from a menu only closes it", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 400, 300);
        app.set_tool(Tool::Select);
        drag_on(app, h, r, (50.0, 50.0), (150.0, 150.0), Button::Left);
        check(app.doc.sel_bounds().is_some(), "nothing selected")?;
        click_on(app, h, r, 250.0, 250.0, Button::Left);
        check(app.doc.sel_bounds().is_none() && app.doc.float.is_none(), "a click made a selection")?;
        check(!bpss_kit::ui::CommandState::enabled(&app.state(), "crop"), "Crop is on with nothing selected")?;
        app.set_tool(Tool::Pencil);
        let before = app.doc.changes;
        app.ribbon.select_tab("home");
        shot(app, r);
        let rr = app.ribbon.rect_of("rotate").ok_or("no Rotate")?;
        ev(app, h, r, Event::MouseDown { x: rr.cx(), y: rr.cy(), button: Button::Left, clicks: 1 });
        ev(app, h, r, Event::MouseUp { x: rr.cx(), y: rr.cy(), button: Button::Left });
        check(app.menu.is_some(), "Rotate's menu didn't open")?;
        click_on(app, h, r, 200.0, 150.0, Button::Left);
        check(app.menu.is_none(), "the menu stayed open")?;
        check(app.doc.changes == before, "the click drew on the picture")
    });

    let d13 = d.clone();
    step!("D10-13 a flat save says the layers are joined; an icon says it is square", move |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 60, 20);
        app.command("layer.add", h);
        check(app.save_to(&d13.join("b10-flat.png")), "didn't save")?;
        check(app.flash_text().contains("joined into one picture"), &format!("said {:?}", app.flash_text()))?;
        check(app.save_to(&d13.join("b10-flat.ora")), "ORA didn't save")?;
        check(!app.flash_text().contains("joined"), "ORA said joined")?;
        app.command("layer.flatten", h);
        check(app.save_to(&d13.join("b10-icon.ico")), "ICO didn't save")?;
        check(app.flash_text().contains("square"), &format!("icon said {:?}", app.flash_text()))
    });

    step!("D10-14 erasing a picture with no see-through pixels leaves colour 2", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 300, 200);
        // a black box on the white picture
        for y in 20..180 {
            for x in 20..280 {
                let o = (y * 300 + x) * 4;
                app.doc.layers[0].px[o..o + 3].copy_from_slice(&[0, 0, 0]);
            }
        }
        app.doc.mark_all();
        check(px(app, 150, 100)[0] < 50, "no black box to erase")?;
        app.set_tool(Tool::Eraser);
        drag_on(app, h, r, (100.0, 100.0), (200.0, 100.0), Button::Left);
        let p = px(app, 150, 100);
        check(p == [255, 255, 255, 255], &format!("erased to {p:?}"))?;
        // moving a part leaves colour 2 too
        app.set_tool(Tool::Select);
        drag_on(app, h, r, (30.0, 30.0), (60.0, 60.0), Button::Left);
        drag_on(app, h, r, (45.0, 45.0), (245.0, 45.0), Button::Left);
        key(app, h, r, Key::Escape, Mods::NONE);
        let p = px(app, 45, 45);
        check(p == [255, 255, 255, 255], &format!("the hole is {p:?}"))?;
        app.saved_for_test();
        Ok(())
    });

    step!("D10-15 scroll bars, and a whole view stays whole", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 800, 600);
        check(app.at_fit, "a new picture isn't shown whole")?;
        check(app.hbar.is_none() && app.vbar.is_none(), "bars on a picture that fits")?;
        app.command("zoom.100", h);
        app.set_zoom(4.0, None);
        shot(app, r);
        let (_, thumb) = app.hbar.ok_or("no horizontal bar at 400 %")?;
        check(app.vbar.is_some(), "no vertical bar at 400 %")?;
        let before = app.scroll.0;
        ev(app, h, r, Event::MouseMove { x: thumb.cx(), y: thumb.cy() });
        ev(app, h, r, Event::MouseDown { x: thumb.cx(), y: thumb.cy(), button: Button::Left, clicks: 1 });
        ev(app, h, r, Event::MouseMove { x: thumb.cx() + 120.0, y: thumb.cy() });
        ev(app, h, r, Event::MouseUp { x: thumb.cx() + 120.0, y: thumb.cy(), button: Button::Left });
        check(app.scroll.0 > before + 10.0, &format!("dragging the bar scrolled {before} → {}", app.scroll.0))?;
        check(app.doc.changes == 0 || !app.dirty(), "dragging the bar drew")?;
        key(app, h, r, Key::Char('0'), ctrl());
        shot(app, r);
        check(app.at_fit && app.hbar.is_none(), "Fit to window left bars")?;
        // a pane opening keeps the whole picture in view
        app.command("pane.layers", h);
        shot(app, r);
        check(app.doc.w as f32 * app.zoom <= app.canvas.w + 0.5, "the Layers pane covers the picture")?;
        app.command("pane.layers", h);
        // undoing a crop shows the whole picture again
        app.set_tool(Tool::Select);
        drag_on(app, h, r, (100.0, 100.0), (200.0, 160.0), Button::Left);
        app.command("crop", h);
        check(app.doc.w == 100, &format!("crop gave {}", app.doc.w))?;
        app.command("undo", h);
        shot(app, r);
        check(app.doc.w == 800 && app.doc.w as f32 * app.zoom <= app.canvas.w + 0.5, "after undoing the crop the picture is off-screen")?;
        app.saved_for_test();
        Ok(())
    });

    step!("D10-16 the file page takes a typed path and shows its icons", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 20, 20);
        check(r.icons.has("folder") && r.icons.has("arrow-up") && r.icons.has("scanner"), "icons missing")?;
        app.open_back(BackPage::Open);
        shot(app, r);
        key(app, h, r, Key::Char('l'), ctrl());
        check(app.back.as_ref().map(|b| b.files.editing_path()).unwrap_or(false), "Ctrl+L didn't open the path bar")?;
        // select what is there and type over it
        key(app, h, r, Key::Char('a'), ctrl());
        ev(app, h, r, Event::Text("~".into()));
        key(app, h, r, Key::Enter, Mods::NONE);
        let home = services::home_dir();
        check(app.back.as_ref().map(|b| b.files.dir == home).unwrap_or(false), &format!("went to {:?}", app.back.as_ref().map(|b| b.files.dir.clone())))?;
        // Escape while typing the path doesn't leave the page
        key(app, h, r, Key::Char('l'), ctrl());
        key(app, h, r, Key::Escape, Mods::NONE);
        check(app.back.is_some(), "Escape in the path bar closed the page")?;
        key(app, h, r, Key::Escape, Mods::NONE);
        check(app.back.is_none(), "Escape didn't close the page")
    });

    step!("D10-17 the desktop background is a file that stays", |app: &mut DrawApp, _h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 30, 30);
        let p = app.file_for_background()?;
        let dir = services::config_dir("bpss-paint").join("backgrounds");
        check(p.starts_with(&dir) && p.is_file(), &format!("background at {}", p.display()))?;
        check(!p.starts_with(services::temp_dir()) || dir.starts_with(services::temp_dir()), "the background is in the temporary folder")
    });

    step!("D10-19 a damaged file and a file of pages are explained", |_app: &mut DrawApp, _h: &mut dyn Host, _r: &mut Res| {
        let w = crate::app::note_words("damaged,pages:3").unwrap_or_default();
        check(w.contains("damaged") && w.contains("3 pages"), &format!("{w:?}"))?;
        check(crate::app::note_words("").is_none(), "words for nothing")
    });

    step!("D10-21 a bad value keeps the box open with what was typed", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 300, 200);
        for (cmd, field) in [("resize", "w"), ("canvas-size", "h"), ("rotate.angle", "deg"), ("adj.blur", "a")] {
            app.command(cmd, h);
            app.dialog.as_mut().ok_or(format!("no {cmd} box"))?.set_text_for_test(field, "abc");
            key(app, h, r, Key::Enter, Mods::NONE);
            let dd = app.dialog.as_ref().ok_or(format!("{cmd}: the box closed"))?;
            check(dd.value(field) == "abc" && !dd.value("error").is_empty(), &format!("{cmd}: {:?} {:?}", dd.value(field), dd.value("error")))?;
            shot(app, r);
            app.dialog = None;
        }
        app.command("resize", h);
        app.dialog.as_mut().ok_or("no Resize box")?.set_text_for_test("w", "");
        key(app, h, r, Key::Enter, Mods::NONE);
        app.dialog = None;
        check(!app.dirty() && app.doc.w == 300, "a blank width changed the picture")
    });

    step!("D10-22 every layer action has a name in History", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 50, 50);
        for c in ["layer.add", "layer.dup", "layer.down", "layer.up", "layer.merge", "layer.add", "layer.delete", "layer.add", "layer.flatten"] {
            app.command(c, h);
        }
        let done: Vec<String> = app.doc.history().0.iter().map(|s| s.to_string()).collect();
        check(done.len() >= 9, &format!("{} steps", done.len()))?;
        check(done.iter().all(|l| !l.is_empty()), &format!("unnamed steps: {done:?}"))?;
        app.command("properties", h);
        let note = app.dialog.as_ref().map(|x| x.note_text()).unwrap_or_default();
        check(note.contains(&format!("{} undo steps", done.len())), &format!("Properties said {note:?}"))?;
        app.dialog = None;
        Ok(())
    });

    step!("D10-23 gridlines at every zoom", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        check(crate::app::grid_step(8.0) == 1.0 && crate::app::grid_step(1.0) == 20.0 && crate::app::grid_step(0.1) == 200.0, "steps")?;
        fresh(app, r, 400, 300);
        app.gridlines = true;
        app.command("zoom.100", h);
        let pm = shot(app, r);
        // a line every 20 pixels: column 20 of the picture is grey, column 10 white
        let (x20, _) = app.to_screen((20.0, 0.0));
        let (x10, _) = app.to_screen((10.0, 0.0));
        let y = app.to_screen((0.0, 15.0)).1.round() as u32;
        let g = (-1..=1).map(|dx| pm.pixel((x20.round() as i32 + dx) as u32, y).map(|p| p.red()).unwrap_or(255)).min().unwrap_or(255);
        let wv = pm.pixel(x10.round() as u32, y).map(|p| p.red()).unwrap_or(0);
        let dir = PathBuf::from(services::setting("BPSS_UI_DIR").unwrap_or_else(|| "/tmp".into()));
        let _ = std::fs::write(dir.join("ui-b10-grid.png"), bpss_kit::gfx::encode_png(&pm));
        app.gridlines = false;
        check(g < 245 && wv > 250, &format!("grid {g} plain {wv} at {x20},{x10},{y} zoom {}", app.zoom))
    });

    let d24 = d.clone();
    step!("D10-24 Print offers Save as PDF, printer or not", move |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 100, 80);
        app.command("print", h);
        let dd = app.dialog.as_mut().ok_or("Print didn't open")?;
        let n = (0..50).take_while(|i| {
            dd.set_choice("printer", *i);
            dd.choice_index("printer") == *i
        }).count();
        dd.set_choice("printer", n - 1);
        check(dd.value("printer") == "Save as PDF", &format!("last choice {:?}", dd.value("printer")))?;
        key(app, h, r, Key::Enter, Mods::NONE);
        check(app.back.as_ref().map(|b| b.page == BackPage::SavePdf).unwrap_or(false), "no Save as PDF page")?;
        let p = d24.join("b10-print.pdf");
        let _ = std::fs::remove_file(&p);
        if let Some(b) = app.back.as_mut() {
            b.files.name.set(&p.to_string_lossy());
            b.files.name.focused = true;
        }
        key(app, h, r, Key::Enter, Mods::NONE);
        let got = std::fs::read(&p).map_err(|e| e.to_string())?;
        check(got.starts_with(b"%PDF-"), "not a PDF")
    });

    step!("D10-25 Convert to shapes hides the picture it came from", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        app.doc = crate::emb::new_doc(0);
        app.doc.mark_all();
        app.saved_for_test();
        app.fit();
        let (w, hh) = (120usize, 80usize);
        let mut p = vec![255u8; w * hh * 4];
        for y in 20..60 {
            for x in 30..90 {
                p[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[200, 20, 20, 255]);
            }
        }
        crate::emb::place_picture(&mut app.doc, w, hh, p, "Pic").ok_or("didn't place")?;
        let pic = app.doc.active;
        let params = serde_json::json!({"colours": 0, "background": "remove", "crop": false, "smoothing": 1, "edge_radius": 2, "min_area": 1.5});
        crate::emb::convert_layer(&mut app.doc, &params)?;
        shot(app, r);
        check(!app.doc.layers[pic].visible, "the picture still shows over the stitches")?;
        app.command("undo", h);
        check(app.doc.layers[pic].visible, "undo didn't bring the picture back")?;
        app.saved_for_test();
        Ok(())
    });

    step!("D10-26 zoomed far out, a thin line stays a line", |app: &mut DrawApp, h: &mut dyn Host, r: &mut Res| {
        fresh(app, r, 4000, 3000);
        app.set_tool(Tool::Line);
        drag_on(app, h, r, (100.0, 1500.0), (3900.0, 1500.0), Button::Left);
        key(app, h, r, Key::Enter, Mods::NONE);
        app.set_zoom(0.06, Some((app.canvas.cx(), app.canvas.cy())));
        app.scroll = (0.0, 1500.0 - app.canvas.h / 2.0 / app.zoom);
        let pm = shot(app, r);
        check(app.mip.is_some(), "no shrunken copy at 6 %")?;
        let mut gaps = 0;
        for i in 0..20 {
            let x = 300.0 + i as f32 * 180.0;
            let (sx, sy) = app.to_screen((x, 1500.0));
            let dark = (-3..=3).map(|dy| pm.pixel(sx as u32, (sy as i32 + dy) as u32).map(|p| p.red()).unwrap_or(255)).min().unwrap_or(255);
            if dark > 225 {
                gaps += 1;
            }
        }
        check(gaps == 0, &format!("{gaps} of 20 places along the line show nothing"))?;
        app.saved_for_test();
        Ok(())
    });

    let _ = PathBuf::new();
}
