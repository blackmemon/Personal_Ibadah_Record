//! Fonts, text sizes and text styles. Sizes are steps of the body size, multiplied by the user's text scale.
//! Look B fonts: Poppins (text) and Cinzel (headings), both SIL OFL, embedded (no external requests).

use iced::font::{Family, Weight};
use iced::widget::text::IntoFragment;
use iced::widget::Text;
use iced::Font;

pub const POPPINS_REGULAR: &[u8] = include_bytes!("fonts/Poppins-Regular.ttf");
pub const POPPINS_SEMIBOLD: &[u8] = include_bytes!("fonts/Poppins-SemiBold.ttf");
pub const POPPINS_BOLD: &[u8] = include_bytes!("fonts/Poppins-Bold.ttf");
pub const CINZEL: &[u8] = include_bytes!("fonts/Cinzel-Variable.ttf");

pub const FONT: Font = Font::with_name("Poppins");
pub const FONT_SEMIBOLD: Font = Font { family: Family::Name("Poppins"), weight: Weight::Semibold, ..Font::DEFAULT };
pub const FONT_BOLD: Font = Font { family: Family::Name("Poppins"), weight: Weight::Bold, ..Font::DEFAULT };
pub const HEADING: Font = Font { family: Family::Name("Cinzel"), weight: Weight::Bold, ..Font::DEFAULT };

/// The one literal text size of the frontend (logical pixels at text scale 1.0).
pub const BODY_PX: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextStyle {
    /// Hero heading.
    Display,
    H1,
    H2,
    H3,
    Body,
    /// Bold field label.
    Label,
    /// Help text and captions.
    Small,
    /// Big numbers on cards.
    Metric,
}

impl TextStyle {
    pub const fn step(self) -> f32 {
        match self {
            Self::Display => 2.5,
            Self::H1 => 1.875,
            Self::H2 => 1.375,
            Self::H3 => 1.125,
            Self::Body => 1.0,
            Self::Label => 0.875,
            Self::Small => 0.875,
            Self::Metric => 2.0,
        }
    }

    pub fn font(self) -> Font {
        match self {
            Self::Display | Self::H1 => HEADING,
            Self::H2 | Self::H3 | Self::Metric => FONT_BOLD,
            Self::Label => FONT_SEMIBOLD,
            Self::Body | Self::Small => FONT,
        }
    }

    pub fn size(self, scale: Scale) -> f32 {
        BODY_PX * self.step() * scale.0
    }
}

/// The user's text scale (1.0 by default; 1.25, 1.5 and 2.0 for accessibility).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale(pub f32);

impl Default for Scale {
    fn default() -> Self {
        Scale(1.0)
    }
}

/// Every component uses this instead of `text(..).size(..)`.
pub fn styled<'a>(content: impl IntoFragment<'a>, style: TextStyle, scale: Scale) -> Text<'a> {
    iced::widget::text(content).font(style.font()).size(style.size(scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_is_the_base_and_never_smaller() {
        assert_eq!(TextStyle::Body.size(Scale(1.0)), 16.0);
        for s in [TextStyle::Display, TextStyle::H1, TextStyle::H2, TextStyle::H3, TextStyle::Body, TextStyle::Metric] {
            assert!(s.size(Scale(1.0)) >= 16.0, "{s:?}");
        }
        assert!(TextStyle::Small.size(Scale(1.0)) >= 14.0);
    }

    #[test]
    fn scale_multiplies_every_style() {
        for s in [TextStyle::H1, TextStyle::Body, TextStyle::Small] {
            assert!((s.size(Scale(2.0)) - 2.0 * s.size(Scale(1.0))).abs() < 1e-4);
        }
    }

    #[test]
    fn fonts_are_embedded() {
        for bytes in [POPPINS_REGULAR, POPPINS_SEMIBOLD, POPPINS_BOLD, CINZEL] {
            assert!(bytes.len() > 10_000 && (bytes.starts_with(&[0, 1, 0, 0]) || bytes.starts_with(b"OTTO")));
        }
    }
}
