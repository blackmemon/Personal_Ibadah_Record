//! Section title, optional supporting text and optional controls on the right.

use iced::widget::{column, row, Space as Gap};
use iced::{Alignment, Length};

use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, TextStyle};

pub fn section_header<'a, M: 'a>(ctx: &Ctx, title: &str, help: Option<&str>, controls: Option<Element<'a, M>>) -> Element<'a, M> {
    let mut left = column![styled(title.to_string(), TextStyle::H2, ctx.scale).color(color::TEXT)].spacing(Space::XS.px(ctx.scale));
    if let Some(h) = help {
        left = left.push(styled(h.to_string(), TextStyle::Small, ctx.scale).color(color::TEXT_MUTED));
    }
    let mut r = row![left, Gap::new().width(Length::Fill)].align_y(Alignment::Center);
    if let Some(c) = controls {
        r = r.push(c);
    }
    r.into()
}
