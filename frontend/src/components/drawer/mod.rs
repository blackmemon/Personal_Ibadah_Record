//! A right-hand side panel with a title and a close control. Build it inside `layouts::overlay_host::drawer`.

use iced::widget::{column, container, row, scrollable, Space as Gap};
use iced::{Alignment, Length};

use super::button::Button;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::{self, pad, Space};
use crate::theme::{styled, IconName, Size, TextStyle};

pub fn drawer<'a, M: Clone + 'static>(ctx: &Ctx, title: &str, on_close: M, body: impl Into<Element<'a, M>>, footer: Option<Element<'a, M>>) -> Element<'a, M> {
    let scale = ctx.scale;
    let head = row![
        styled(title.to_string(), TextStyle::H2, scale).color(color::TEXT),
        Gap::new().width(Length::Fill),
        Button::icon_only(IconName::Close).on_press(on_close).view(ctx)
    ]
    .align_y(Alignment::Center);
    let mut col = column![head, scrollable(body.into()).height(Length::Fill)].spacing(Space::M.px(scale)).height(Length::Fill);
    if let Some(f) = footer {
        col = col.push(f);
    }
    container(col)
        .padding(pad(Space::L, scale))
        .width(Length::Fixed(Size::Drawer.px(scale)))
        .max_width(Size::Drawer.px(scale))
        .height(Length::Fill)
        .style(move |_: &iced::Theme| iced::widget::container::Style {
            background: Some(iced::Background::Color(color::WHITE)),
            border: iced::Border { color: color::divider(), width: space::BORDER_WIDTH, radius: 0.0.into() },
            shadow: space::overlay_shadow(),
            text_color: Some(color::TEXT),
            ..Default::default()
        })
        .into()
}
