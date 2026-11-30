//! Text tabs with a clear active indicator and optional counts.

use iced::widget::{column, container, row, Space as Gap};
use iced::{Alignment, Background, Length, Theme};

use super::badge;
use super::button::Button;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::{Space, FOCUS_WIDTH};

pub struct Tab<M> {
    pub label: &'static str,
    pub count: Option<u64>,
    pub message: M,
}

pub fn tabs<'a, M: Clone + 'static>(ctx: &Ctx, items: Vec<Tab<M>>, active: usize) -> Element<'a, M> {
    let mut r = row![].spacing(Space::S.px(ctx.scale)).align_y(Alignment::Center);
    for (i, t) in items.into_iter().enumerate() {
        let b = if i == active { Button::secondary(t.label) } else { Button::ghost(t.label) }.on_press(t.message).view(ctx);
        let mut cell = row![b].spacing(Space::XS.px(ctx.scale)).align_y(Alignment::Center);
        if let Some(n) = t.count {
            cell = cell.push(badge::count(ctx, n));
        }
        r = r.push(cell);
    }
    let line = container(Gap::new().height(Length::Fixed(FOCUS_WIDTH)))
        .width(Length::Fill)
        .style(|_: &Theme| iced::widget::container::Style { background: Some(Background::Color(color::GOLD)), ..Default::default() });
    column![r, line].spacing(Space::XS.px(ctx.scale)).into()
}
