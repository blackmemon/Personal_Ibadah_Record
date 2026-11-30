//! A modal dialog panel: title, body and actions. Build it inside `layouts::overlay_host::modal`.

use iced::widget::{column, container, row, Space as Gap};
use iced::{Alignment, Length};

use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::{self, pad, Space};
use crate::theme::{styled, Size, TextStyle};

pub fn dialog<'a, M: 'a>(ctx: &Ctx, title: &str, body: impl Into<Element<'a, M>>, actions: Vec<Element<'a, M>>) -> Element<'a, M> {
    let scale = ctx.scale;
    let mut buttons = row![Gap::new().width(Length::Fill)].spacing(Space::S.px(scale)).align_y(Alignment::Center);
    for a in actions {
        buttons = buttons.push(a);
    }
    container(column![styled(title.to_string(), TextStyle::H2, scale).color(color::TEXT), body.into(), buttons].spacing(Space::M.px(scale)))
        .padding(pad(Space::L, scale))
        .width(Length::Fixed(Size::Dialog.px(scale)))
        .max_width(Size::Dialog.px(scale))
        .style(move |_: &iced::Theme| iced::widget::container::Style {
            background: Some(iced::Background::Color(color::WHITE)),
            border: iced::Border { color: color::divider(), width: space::BORDER_WIDTH, radius: space::radius_card(scale).into() },
            shadow: space::overlay_shadow(),
            text_color: Some(color::TEXT),
            ..Default::default()
        })
        .into()
}
