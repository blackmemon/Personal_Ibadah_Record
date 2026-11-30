//! The one source of every colour, font, size, spacing, border, radius, shadow and icon.
//! Nothing outside this folder defines a colour or a literal size (`scripts/check_deps.sh` checks it).

pub mod color;
pub mod icons;
pub mod space;
pub mod state;
pub mod type_scale;

pub use color::Surface;
pub use icons::IconName;
pub use space::{Size, Space};
pub use type_scale::{styled, Scale, TextStyle};

/// The Iced theme built from the tokens.
pub fn iced_theme() -> iced::Theme {
    iced::Theme::custom(
        "ibadah".to_string(),
        iced::theme::Palette {
            background: color::CREAM,
            text: color::TEXT,
            primary: color::EMERALD,
            success: color::SUCCESS,
            warning: color::WARNING_TEXT,
            danger: color::DANGER,
        },
    )
}

/// Fonts to load at start.
pub fn font_bytes() -> [&'static [u8]; 4] {
    [type_scale::POPPINS_REGULAR, type_scale::POPPINS_SEMIBOLD, type_scale::POPPINS_BOLD, type_scale::CINZEL]
}
