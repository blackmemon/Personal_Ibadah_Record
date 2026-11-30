use iced::widget::{container, Space as Gap};
use iced::{Background, Length, Theme};

use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::BORDER_WIDTH;

pub fn separator<'a, M: 'a>(_ctx: &Ctx) -> Element<'a, M> {
    container(Gap::new())
        .width(Length::Fill)
        .height(Length::Fixed(BORDER_WIDTH))
        .style(|_: &Theme| iced::widget::container::Style { background: Some(Background::Color(color::divider())), ..Default::default() })
        .into()
}
