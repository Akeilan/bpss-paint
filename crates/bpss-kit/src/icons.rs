//! SVG icons rendered and cached per size and colour. Icons use `currentColor` for strokes so
//! one file works in light and dark themes; `var(--accent)` picks up the app's accent.

use crate::gfx::{sk, Color, Rect};
use std::collections::HashMap;

pub struct Icons {
    sources: HashMap<String, String>,
    cache: HashMap<(String, u32, Color), Option<sk::Pixmap>>,
}

impl Icons {
    /// With the few icons the toolkit's own parts draw (the file pane's folders and Up button);
    /// an app may register its own under the same names.
    pub fn new() -> Icons {
        let mut i = Icons { sources: HashMap::new(), cache: HashMap::new() };
        for (name, body) in KIT_ICONS {
            i.add(name, &format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' width='24' height='24' fill='none' stroke='currentColor' stroke-width='1.7' stroke-linecap='square' stroke-linejoin='miter'>{body}</svg>"));
        }
        i
    }

    /// Register an icon's SVG source under a name.
    pub fn add(&mut self, name: &str, svg: &str) {
        self.sources.insert(name.to_string(), svg.to_string());
    }

    pub fn has(&self, name: &str) -> bool {
        self.sources.contains_key(name)
    }

    pub fn get(&mut self, name: &str, px: u32, color: Color, accent: Color) -> Option<&sk::Pixmap> {
        let key = (name.to_string(), px, color);
        if !self.cache.contains_key(&key) {
            let pm = self.sources.get(name).and_then(|src| {
                let src = src.replace("currentColor", &color.to_hex()).replace("var(--accent)", &accent.to_hex());
                render_svg(&src, px, px)
            });
            self.cache.insert(key.clone(), pm);
        }
        self.cache.get(&key).and_then(|x| x.as_ref())
    }

    pub fn draw(&mut self, pm: &mut sk::Pixmap, name: &str, r: Rect, color: Color, accent: Color) {
        let px = r.w.round().max(1.0) as u32;
        if let Some(img) = self.get(name, px, color, accent) {
            let img = img.clone();
            pm.draw_pixmap(r.x.round() as i32, r.y.round() as i32, img.as_ref(), &sk::PixmapPaint::default(), sk::Transform::identity(), None);
        }
    }
}

const KIT_ICONS: &[(&str, &str)] = &[
    ("folder", "<path d='M3 7a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z'/>"),
    ("arrow-up", "<path d='M12 19V5M6 11l6-6 6 6'/>"),
    ("file", "<path d='M6 3h8l4 4v14H6z'/><path d='M14 3v4h4'/>"),
    // the title bar's own buttons (chrome.rs): kept here, not in an app, so every app has them
    ("win-min", "<path d='M5 12h14'/>"),
    ("win-max", "<rect x='5' y='5' width='14' height='14'/>"),
    ("win-restore", "<rect x='5' y='8' width='11' height='11'/><path d='M8 8V5h11v11h-3'/>"),
    ("win-close", "<path d='M6 6l12 12M18 6L6 18'/>"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The title bar draws these whatever app it is in; a missing one leaves a blank button.
    #[test]
    fn title_bar_icons_are_built_in() {
        let mut i = Icons::new();
        for name in ["win-min", "win-max", "win-restore", "win-close"] {
            let px = i.get(name, 12, Color::hex(0x000000), Color::hex(0x000000)).expect(name);
            assert!(px.pixels().iter().any(|p| p.alpha() > 0), "{name} draws nothing");
        }
    }
}

impl Default for Icons {
    fn default() -> Self {
        Icons::new()
    }
}

/// Render an SVG document into a pixmap of the given size (aspect kept, centred).
pub fn render_svg(src: &str, w: u32, h: u32) -> Option<sk::Pixmap> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(src, &opt).ok()?;
    let size = tree.size();
    let s = (w as f32 / size.width()).min(h as f32 / size.height());
    let mut pm = sk::Pixmap::new(w.max(1), h.max(1))?;
    let tx = (w as f32 - size.width() * s) / 2.0;
    let ty = (h as f32 - size.height() * s) / 2.0;
    resvg::render(&tree, sk::Transform::from_row(s, 0.0, 0.0, s, tx, ty), &mut pm.as_mut());
    Some(pm)
}
