//! The field round the picture (Solarpunk Dream): grey, a picture, or glass. One setting for the
//! whole suite, in `<config>/bpss/look.json` (`{"backdrop": "grey" | "picture" | "glass",
//! "picture": "/path"}`), written by any app's Options; every app follows a change at once.
//! The GTK apps read it with backdrop.py. Glass needs the platform's see-through window
//! (`bpss_platform::glass_capable`); where there is none it shows the picture instead.

use std::path::PathBuf;
use std::time::SystemTime;

use crate::gfx::{self, sk, Color, Rect};

pub const GREY: Color = Color::hex(0xE6E6E6);
/// Glass: a light warm veil over the blurred desktop, as backdrop.py's TINT (0.96, 0.94, 0.86, 0.18).
pub const TINT: Color = Color::rgba(245, 240, 219, 46);
const DEFAULT_NAME: &str = "river.jpg";

#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    Grey,
    Picture,
    Glass,
}

#[derive(Default)]
pub struct Backdrop {
    stamp: Option<(Option<SystemTime>, SystemTime)>,
    mode: Option<Mode>,
    picture: Option<PathBuf>,
    source: Option<(PathBuf, sk::Pixmap)>,
    scaled: Option<(u32, u32, sk::Pixmap)>,
}

/// `<config>/bpss/look.json`, beside the apps' own settings folders (a test's own folder when
/// `BPSS_CONFIG_DIR` is set).
pub fn look_file() -> PathBuf {
    bpss_platform::config_dir("bpss").join("look.json")
}

/// The suite's own picture, from whichever BPSS app installed it.
pub fn default_picture() -> Option<PathBuf> {
    bpss_platform::suite_share_dirs().into_iter().map(|d| d.join("backdrops").join(DEFAULT_NAME)).find(|p| p.is_file())
}

impl Backdrop {
    pub fn new() -> Backdrop {
        Backdrop::default()
    }

    /// Re-read the setting when its file has changed: one stat at most every 300 ms.
    fn refresh(&mut self) {
        let now = SystemTime::now();
        if let Some((_, at)) = self.stamp {
            if now.duration_since(at).map(|d| d.as_millis() < 300).unwrap_or(false) {
                return;
            }
        }
        let path = look_file();
        let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let seen = self.stamp.map(|(m, _)| m);
        self.stamp = Some((mtime, now));
        if self.mode.is_some() && seen == Some(mtime) {
            return;
        }
        let (mode, picture) = read(&path);
        if self.picture != picture {
            self.scaled = None;
        }
        self.mode = Some(mode);
        self.picture = picture;
    }

    /// The mode to show: glass only where the window can be see-through.
    pub fn mode(&mut self) -> Mode {
        self.refresh();
        match self.mode.clone().unwrap_or(Mode::Picture) {
            Mode::Glass if !bpss_platform::glass_capable() => Mode::Picture,
            m => m,
        }
    }

    /// Whether the window should be see-through and blurred now (for `Host::set_blur`).
    pub fn wants_blur(&mut self) -> bool {
        self.mode() == Mode::Glass
    }

    /// Fill a field of `w` x `h` pixels (all of it; the picture stays put whatever is scrolled).
    pub fn paint(&mut self, pm: &mut sk::Pixmap, dark: bool, dark_grey: Color) {
        let grey = if dark { dark_grey } else { GREY };
        match self.mode() {
            Mode::Grey => return pm.fill(grey.to_sk()),
            Mode::Glass => return pm.fill(TINT.to_sk()),
            Mode::Picture => {}
        }
        let (w, h) = (pm.width(), pm.height());
        if !matches!(&self.scaled, Some((sw, sh, _)) if *sw == w && *sh == h) {
            self.scaled = self.scale(w, h).map(|p| (w, h, p));
        }
        match &self.scaled {
            Some((_, _, p)) => {
                pm.fill(grey.to_sk());
                gfx::blit_copy(pm, p, 0, 0);
            }
            None => pm.fill(grey.to_sk()),
        }
    }

    fn scale(&mut self, w: u32, h: u32) -> Option<sk::Pixmap> {
        let path = self.picture.clone().filter(|p| p.is_file()).or_else(default_picture)?;
        if !matches!(&self.source, Some((p, _)) if *p == path) {
            let img = gfx::decode_image(&std::fs::read(&path).ok()?)?;
            self.source = Some((path, img));
        }
        let src = &self.source.as_ref()?.1;
        let sc = (w as f32 / src.width() as f32).max(h as f32 / src.height() as f32);
        let (pw, ph) = (src.width() as f32 * sc, src.height() as f32 * sc);
        let mut out = sk::Pixmap::new(w, h)?;
        gfx::draw_image(&mut out, src, Rect::new((w as f32 - pw) / 2.0, (h as f32 - ph) / 2.0, pw, ph), 1.0,
                        sk::FilterQuality::Bilinear);
        Some(out)
    }
}

fn read(path: &PathBuf) -> (Mode, Option<PathBuf>) {
    let v: serde_json::Value = std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(serde_json::Value::Null);
    let mode = match v.get("backdrop").and_then(|m| m.as_str()) {
        Some("grey") => Mode::Grey,
        Some("glass") => Mode::Glass,
        _ => Mode::Picture,
    };
    let pic = v.get("picture").and_then(|p| p.as_str()).filter(|p| !p.is_empty()).map(PathBuf::from);
    (mode, pic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_setting() {
        let d = bpss_platform::temp_file("bpss-backdrop", "d");
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("look.json");
        std::fs::write(&f, br#"{"backdrop": "grey", "picture": ""}"#).unwrap();
        assert_eq!(read(&f), (Mode::Grey, None));
        std::fs::write(&f, br#"{"backdrop": "glass", "picture": "/x.png"}"#).unwrap();
        assert_eq!(read(&f), (Mode::Glass, Some(PathBuf::from("/x.png"))));
        std::fs::write(&f, b"{not json").unwrap();
        assert_eq!(read(&f).0, Mode::Picture);
        std::fs::remove_dir_all(&d).ok();
    }
}
