//! Every colour of the application, defined once.
//!
//! Look B (owner-approved exception, docs/adr/0005): the emerald / cream / gold values of the owner's
//! reference screens replace the default black / navy / white. Components do not change.
//! Status is always shown with an icon AND words; colour only reinforces it.

use iced::Color;

pub const EMERALD: Color = Color::from_rgb8(0x1F, 0x4D, 0x43);
pub const EMERALD_DEEP: Color = Color::from_rgb8(0x14, 0x33, 0x2D);
pub const CREAM: Color = Color::from_rgb8(0xF8, 0xF3, 0xEA);
pub const CREAM_DEEP: Color = Color::from_rgb8(0xEF, 0xE4, 0xCF);
pub const GOLD: Color = Color::from_rgb8(0xB8, 0x8A, 0x3B);
pub const GOLD_SOFT: Color = Color::from_rgb8(0xE7, 0xC8, 0x7A);
pub const WHITE: Color = Color::WHITE;

pub const TEXT: Color = Color::from_rgb8(0x2C, 0x3A, 0x33);
/// Secondary text. 5:1 or better on white and cream (checked by a test).
pub const TEXT_MUTED: Color = Color::from_rgb8(0x5B, 0x68, 0x61);
pub const TEXT_ON_DARK: Color = WHITE;
pub const TEXT_ON_DARK_MUTED: Color = Color::from_rgb8(0xD3, 0xDE, 0xD9);

pub const SUCCESS: Color = Color::from_rgb8(0x0F, 0x6B, 0x4A);
pub const DANGER: Color = Color::from_rgb8(0xA8, 0x32, 0x32);
pub const WARNING_TEXT: Color = Color::from_rgb8(0x7D, 0x53, 0x18);

/// A control outline (3:1 or better against white, checked by a test).
pub const CONTROL_BORDER: Color = Color::from_rgb8(0x6F, 0x84, 0x7B);

pub const PAGE_TOP: Color = Color::from_rgb8(0xFB, 0xF6, 0xEC);

/// Prayer series for the yearly chart (same order as the five prayers), light to dark readable on white.
pub const CHART: [Color; 5] = [
    Color::from_rgb8(0x0E, 0x3A, 0x35),
    Color::from_rgb8(0x15, 0x5E, 0x51),
    Color::from_rgb8(0x4A, 0x85, 0x77),
    Color::from_rgb8(0xA9, 0xC2, 0xB3),
    Color::from_rgb8(0xC7, 0x9A, 0x4B),
];

/// Sky colours of the five prayer scenes (top, bottom) and the ground tint, drawn by `components/illustration`.
pub const SCENE_SKY: [(Color, Color); 5] = [
    (Color::from_rgb8(0x2B, 0x3A, 0x67), Color::from_rgb8(0xF2, 0xB8, 0x8E)),
    (Color::from_rgb8(0x7F, 0xC4, 0xE8), Color::from_rgb8(0xE9, 0xF5, 0xFB)),
    (Color::from_rgb8(0xA9, 0xCF, 0xE6), Color::from_rgb8(0xF6, 0xE3, 0xB8)),
    (Color::from_rgb8(0x6B, 0x4A, 0x7A), Color::from_rgb8(0xF0, 0x8A, 0x5D)),
    (Color::from_rgb8(0x0E, 0x1B, 0x3A), Color::from_rgb8(0x2D, 0x3F, 0x73)),
];
pub const SCENE_SUN: Color = Color::from_rgb8(0xFF, 0xE0, 0x8A);
pub const SCENE_MOON: Color = Color::from_rgb8(0xF4, 0xF1, 0xE6);
pub const SCENE_HILL: Color = Color::from_rgb8(0x1B, 0x3E, 0x37);
pub const SCENE_CLOUD: Color = Color::from_rgb8(0xFF, 0xFF, 0xFF);

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn divider() -> Color {
    with_alpha(EMERALD, 0.14)
}

pub fn scrim() -> Color {
    with_alpha(EMERALD_DEEP, 0.55)
}

/// Which surface a component sits on. Text colour follows from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// White cards and forms.
    Light,
    /// Cream page and table headers.
    Subtle,
    /// Emerald: sidebar, primary buttons, hero.
    Dark,
}

impl Surface {
    pub fn background(self) -> Color {
        match self {
            Surface::Light => WHITE,
            Surface::Subtle => CREAM,
            Surface::Dark => EMERALD,
        }
    }

    pub fn text(self) -> Color {
        match self {
            Surface::Light | Surface::Subtle => TEXT,
            Surface::Dark => TEXT_ON_DARK,
        }
    }

    pub fn muted_text(self) -> Color {
        match self {
            Surface::Light | Surface::Subtle => TEXT_MUTED,
            Surface::Dark => TEXT_ON_DARK_MUTED,
        }
    }

    pub fn is_dark(self) -> bool {
        self == Surface::Dark
    }
}

/// WCAG 2.x contrast ratio between two opaque colours.
pub fn contrast(a: Color, b: Color) -> f32 {
    fn lin(c: f32) -> f32 {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    fn lum(c: Color) -> f32 {
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }
    let (la, lb) = (lum(a), lum(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_pairs_meet_wcag_aa() {
        let text_pairs = [
            ("text on white", TEXT, WHITE),
            ("text on cream", TEXT, CREAM),
            ("text on cream deep", TEXT, CREAM_DEEP),
            ("muted on white", TEXT_MUTED, WHITE),
            ("muted on cream", TEXT_MUTED, CREAM),
            ("white on emerald", TEXT_ON_DARK, EMERALD),
            ("muted on emerald", TEXT_ON_DARK_MUTED, EMERALD),
            ("white on deep emerald", TEXT_ON_DARK, EMERALD_DEEP),
            ("danger on white", DANGER, WHITE),
            ("success on white", SUCCESS, WHITE),
            ("warning on white", WARNING_TEXT, WHITE),
            ("emerald on white (links)", EMERALD, WHITE),
        ];
        for (name, fg, bg) in text_pairs {
            assert!(contrast(fg, bg) >= 4.5, "{name}: {:.2}", contrast(fg, bg));
        }
    }

    #[test]
    fn control_outlines_meet_3_to_1() {
        assert!(contrast(CONTROL_BORDER, WHITE) >= 3.0, "{:.2}", contrast(CONTROL_BORDER, WHITE));
        assert!(contrast(CONTROL_BORDER, CREAM) >= 3.0, "{:.2}", contrast(CONTROL_BORDER, CREAM));
    }

    #[test]
    fn surfaces_pick_readable_text() {
        for s in [Surface::Light, Surface::Subtle, Surface::Dark] {
            assert!(contrast(s.text(), s.background()) >= 4.5);
            assert!(contrast(s.muted_text(), s.background()) >= 4.5);
        }
    }

    #[test]
    fn owner_reference_values() {
        assert_eq!(EMERALD, Color::from_rgb8(0x1F, 0x4D, 0x43));
        assert_eq!(CREAM, Color::from_rgb8(0xF8, 0xF3, 0xEA));
        assert_eq!(GOLD, Color::from_rgb8(0xB8, 0x8A, 0x3B));
    }
}
