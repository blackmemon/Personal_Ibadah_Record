//! The path to the current record. Earlier items are links; the last is plain text.

use iced::widget::row;
use iced::Alignment;

use super::button::Button;
use super::icon::icon_small;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};

pub fn breadcrumb<'a, M: Clone + 'static>(ctx: &Ctx, trail: Vec<(&'static str, M)>, current: &str) -> Element<'a, M> {
    let mut r = row![].spacing(Space::XS.px(ctx.scale)).align_y(Alignment::Center);
    for (label, msg) in trail {
        r = r.push(Button::link(label).on_press(msg).view(ctx));
        r = r.push(icon_small(ctx, IconName::ChevronRight, color::TEXT_MUTED));
    }
    r.push(styled(current.to_string(), TextStyle::Body, ctx.scale).color(color::TEXT)).into()
}
