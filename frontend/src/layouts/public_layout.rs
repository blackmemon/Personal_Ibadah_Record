//! The public layout (sign-in, set-up, legal pages): a centred narrow card on the page background,
//! with the legal links always visible.

use iced::widget::{column, container, scrollable};
use iced::{Alignment, Length};

use crate::components::card::page_style;
use crate::components::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::{pad, Space};
use crate::theme::{styled, Size, TextStyle};

pub fn public_layout<'a, M: Clone + 'static>(ctx: &Ctx, content: Element<'a, M>, footer: Element<'a, M>) -> Element<'a, M> {
    let scale = ctx.scale;
    let heading = column![
        styled("Personal Ibadah Record", TextStyle::Display, scale).color(color::EMERALD),
        styled("Salah and sadaqah tracker", TextStyle::Body, scale).color(color::TEXT_MUTED),
    ]
    .spacing(Space::XS.px(scale))
    .align_x(Alignment::Center);
    let col = column![heading, container(content).max_width(Size::FormNarrow.px(scale)).width(Length::Fill), footer]
        .spacing(Space::L.px(scale))
        .align_x(Alignment::Center);
    container(scrollable(container(col).padding(pad(Space::L, scale)).width(Length::Fill).center_x(Length::Fill)))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(page_style())
        .into()
}

pub fn footer_row<'a, M: 'a>(items: Vec<Element<'a, M>>, ctx: &Ctx) -> Element<'a, M> {
    iced::widget::Row::with_children(items).spacing(Space::M.px(ctx.scale)).align_y(Alignment::Center).wrap().into()
}
