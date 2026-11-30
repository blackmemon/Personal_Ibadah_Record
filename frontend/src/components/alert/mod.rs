//! Inline callout and info banner: an icon plus words. Never colour alone.

use iced::widget::{container, row};
use iced::{Alignment, Background, Border, Length, Theme};

use super::badge::Tone;
use super::icon::icon_colored;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::{self, pad, Space};
use crate::theme::{styled, TextStyle};

pub fn alert<'a, M: 'a>(ctx: &Ctx, tone: Tone, message: impl Into<String>) -> Element<'a, M> {
    let (bg, fg, outline) = super::badge::colors_of(tone);
    let scale = ctx.scale;
    let mut r = row![].spacing(Space::S.px(scale)).align_y(Alignment::Center);
    if let Some(i) = tone.default_icon() {
        r = r.push(icon_colored(ctx, i, fg));
    }
    r = r.push(styled(message.into(), TextStyle::Body, scale).color(fg).width(Length::Fill));
    container(r)
        .padding(pad(Space::M, scale))
        .width(Length::Fill)
        .style(move |_: &Theme| iced::widget::container::Style {
            background: Some(Background::Color(bg)),
            border: Border { color: outline, width: space::BORDER_WIDTH, radius: space::radius_field(scale).into() },
            text_color: Some(color::TEXT),
            ..Default::default()
        })
        .into()
}
