//! Light and dark colours shared by every suite app; the app colour goes on the title bar.
//! The light ones are Solarpunk Dream: warm cream chrome, the title bar warming toward sunlight.

use crate::gfx::Color;

/// The suite's app colours. Title bars carry these; menu bars and ribbons don't.
pub mod app_colors {
    use crate::gfx::Color;
    pub const CHORD: Color = Color::hex(0xC2187A); // fuchsia
    pub const REEL: Color = Color::hex(0x1F3A6B); // navy blue
    pub const CORK: Color = Color::hex(0xF4E3A1); // pale yellow
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    /// The app colour (title bar).
    pub app: Color,
    pub app_text: Color,
    /// Highlights: selection, focus, checked buttons.
    pub accent: Color,
    pub window: Color,
    pub ribbon: Color,
    pub tabs: Color,
    pub panel: Color,
    pub canvas: Color,
    pub text: Color,
    pub muted: Color,
    pub border: Color,
    pub hover: Color,
    pub pressed: Color,
    pub checked: Color,
    pub popup: Color,
    pub field: Color,
    pub selection: Color,
    pub danger: Color,
}

impl Theme {
    /// Where the title bar ends: the app colour warmed toward sunlight (Solarpunk Dream), or the
    /// app colour itself in dark mode.
    /// The light ribbon's sun-wash (Solarpunk Dream): gold at the left, pale cream, then a pale
    /// wash of the app's colour at the right. None in dark mode (a flat ribbon).
    pub fn ribbon_wash(&self) -> Option<[(f32, Color); 3]> {
        (!self.dark).then(|| [(0.0, Color::hex(0xF6E3A8)), (0.55, Color::hex(0xEEF0CF)),
                              (1.0, self.app.mix(Color::WHITE, 0.84))])
    }

    pub fn app_end(&self) -> Color {
        if self.dark { self.app } else { self.app.mix(Color::hex(0xF2B950), 0.55) }
    }

    pub fn new(dark: bool, app: Color, accent: Color) -> Theme {
        if dark {
            Theme {
                dark,
                app,
                app_text: app.contrast_text(),
                accent,
                window: Color::hex(0x1F1F1F),
                ribbon: Color::hex(0x2B2B2B),
                tabs: Color::hex(0x262626),
                panel: Color::hex(0x252525),
                canvas: Color::hex(0x161616),
                text: Color::hex(0xEDEDED),
                muted: Color::hex(0xA8A8A8),
                border: Color::hex(0x3E3E3E),
                hover: Color::hex(0x3A3A3A),
                pressed: Color::hex(0x4A4A4A),
                checked: accent.with_alpha(90),
                popup: Color::hex(0x2D2D2D),
                field: Color::hex(0x1B1B1B),
                selection: accent.with_alpha(110),
                danger: Color::hex(0xE5534B),
            }
        } else {
            Theme {
                dark,
                app,
                app_text: app.contrast_text(),
                accent,
                window: Color::hex(0xF4EEDC),
                ribbon: Color::hex(0xF7F2E4),
                tabs: Color::hex(0xF4EEDC),
                panel: Color::hex(0xF9F5EA),
                canvas: Color::hex(0xE6E6E6),
                text: Color::hex(0x1E1E1E),
                muted: Color::hex(0x6B6149),
                border: Color::hex(0xDCD1AD),
                hover: Color::hex(0xEBE4CD),
                pressed: Color::hex(0xDDD3B4),
                checked: accent.with_alpha(70),
                popup: Color::WHITE,
                field: Color::WHITE,
                selection: accent.with_alpha(80),
                danger: Color::hex(0xC42B1C),
            }
        }
    }
}
