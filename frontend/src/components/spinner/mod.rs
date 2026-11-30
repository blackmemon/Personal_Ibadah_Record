//! Loading indicator: an icon and the words "Loading…". The layout keeps its size.

use iced::widget::row;
use iced::Alignment;

use super::icon::icon_colored;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};

pub fn spinner<'a, M: 'a>(ctx: &Ctx, label: &str) -> Element<'a, M> {
    row![icon_colored(ctx, IconName::Spinner, color::EMERALD), styled(label.to_string(), TextStyle::Body, ctx.scale).color(color::TEXT_MUTED)]
        .spacing(Space::S.px(ctx.scale))
        .align_y(Alignment::Center)
        .into()
}
