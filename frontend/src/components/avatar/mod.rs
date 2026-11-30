//! A person's initials in a round tile.

use iced::widget::{container, text};
use iced::{Alignment, Background, Border, Length, Theme};

use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::RADIUS_PILL;
use crate::theme::{Size, TextStyle};

pub fn avatar<'a, M: 'a>(ctx: &Ctx, initials: &str, size: Size) -> Element<'a, M> {
    let px = size.px(ctx.scale);
    container(text(initials.to_string()).font(TextStyle::Label.font()).size(TextStyle::Label.size(ctx.scale)).color(color::WHITE))
        .width(Length::Fixed(px))
        .height(Length::Fixed(px))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(|_: &Theme| iced::widget::container::Style {
            background: Some(Background::Color(color::EMERALD)),
            border: Border { radius: RADIUS_PILL.into(), ..Border::default() },
            ..Default::default()
        })
        .into()
}
