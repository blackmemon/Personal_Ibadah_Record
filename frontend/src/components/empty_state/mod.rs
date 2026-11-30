//! A short message when there is no data, no result or an error.

use iced::widget::{column, container};
use iced::{Alignment, Length};

use super::icon::icon_sized;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::{pad, Space};
use crate::theme::{styled, IconName, Size, TextStyle};

pub fn empty_state<'a, M: 'a>(ctx: &Ctx, icon: IconName, title: &str, message: &str, action: Option<Element<'a, M>>) -> Element<'a, M> {
    let mut col = column![
        icon_sized(icon, Size::IconLarge, color::GOLD, ctx),
        styled(title.to_string(), TextStyle::H3, ctx.scale).color(color::TEXT),
        styled(message.to_string(), TextStyle::Body, ctx.scale).color(color::TEXT_MUTED),
    ]
    .spacing(Space::S.px(ctx.scale))
    .align_x(Alignment::Center);
    if let Some(a) = action {
        col = col.push(a);
    }
    container(col).padding(pad(Space::L, ctx.scale)).width(Length::Fill).center_x(Length::Fill).into()
}
