//! Cards: the plain card, the KPI card (value, label, optional icon) and the emerald hero panel.

mod style;

use iced::widget::{column, container, row, Space as Gap};
use iced::{Alignment, Length};

use super::icon::icon_colored;
use super::{Ctx, Element};
use crate::theme::color::{self, Surface};
use crate::theme::space::{pad, Space};
use crate::theme::{styled, IconName, TextStyle};

pub use style::page as page_style;

pub fn card<'a, M: 'a>(ctx: &Ctx, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content).padding(pad(Space::L, ctx.scale)).width(Length::Fill).style(style::card(ctx.scale, Surface::Light)).into()
}

/// Same card, with room for dense content (tables).
pub fn card_flush<'a, M: 'a>(ctx: &Ctx, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content).padding(pad(Space::S, ctx.scale)).width(Length::Fill).style(style::card(ctx.scale, Surface::Light)).into()
}

pub fn hero<'a, M: 'a>(ctx: &Ctx, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content).padding(pad(Space::L, ctx.scale)).width(Length::Fill).style(style::hero(ctx.scale)).into()
}

/// A sunken area inside a card (calendar cells, summary boxes).
pub fn inset<'a, M: 'a>(ctx: &Ctx, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content).padding(pad(Space::M, ctx.scale)).width(Length::Fill).style(style::sunken(ctx.scale)).into()
}

pub fn kpi_card<'a, M: 'a>(ctx: &Ctx, value: &str, label: &str, icon: Option<IconName>) -> Element<'a, M> {
    let mut head = row![].align_y(Alignment::Center);
    head = head.push(styled(label.to_string(), TextStyle::Label, ctx.scale).color(color::TEXT_MUTED));
    head = head.push(Gap::new().width(Length::Fill));
    if let Some(i) = icon {
        head = head.push(icon_colored(ctx, i, color::GOLD));
    }
    card(ctx, column![head, styled(value.to_string(), TextStyle::Metric, ctx.scale).color(color::EMERALD)].spacing(Space::S.px(ctx.scale)))
}
