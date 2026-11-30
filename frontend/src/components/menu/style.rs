use iced::widget::container::Style;
use iced::{Background, Border, Theme};

use crate::theme::color;
use crate::theme::space::{self, BORDER_WIDTH};
use crate::theme::Scale;

/// Floating panel (menus, tooltips, popovers).
pub fn panel(scale: Scale) -> impl Fn(&Theme) -> Style {
    move |_| Style {
        text_color: Some(color::TEXT),
        background: Some(Background::Color(color::WHITE)),
        border: Border { color: color::divider(), width: BORDER_WIDTH, radius: space::radius_field(scale).into() },
        shadow: space::overlay_shadow(),
        ..Style::default()
    }
}
