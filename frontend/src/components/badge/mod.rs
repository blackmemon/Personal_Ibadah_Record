//! Pill-shaped status chips. Meaning is always carried by words (and an icon), never by colour alone.

mod style;

use iced::widget::{container, row};
use iced::Alignment;

use super::icon::icon_small;
use super::{Ctx, Element};
use crate::theme::space::{pad_xy, Space};
use crate::theme::{styled, IconName, TextStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Success,
    Warning,
    Error,
    Info,
}

impl Tone {
    pub fn default_icon(self) -> Option<IconName> {
        match self {
            Tone::Neutral => None,
            Tone::Success => Some(IconName::Check),
            Tone::Warning => Some(IconName::Warning),
            Tone::Error => Some(IconName::Error),
            Tone::Info => Some(IconName::Info),
        }
    }
}

pub fn badge<'a, M: 'a>(ctx: &Ctx, text: &str, tone: Tone) -> Element<'a, M> {
    badge_with(ctx, text, tone, tone.default_icon())
}

pub fn badge_with<'a, M: 'a>(ctx: &Ctx, text: &str, tone: Tone, icon: Option<IconName>) -> Element<'a, M> {
    let (_, fg, _) = style::colors(tone);
    let mut r = row![].spacing(Space::XS.px(ctx.scale)).align_y(Alignment::Center);
    if let Some(i) = icon {
        r = r.push(icon_small(ctx, i, fg));
    }
    r = r.push(styled(text.to_string(), TextStyle::Small, ctx.scale).color(fg));
    container(r).padding(pad_xy(Space::S, Space::XS, ctx.scale)).style(style::style(tone)).into()
}

/// A count pill such as the number next to a tab.
pub fn count<'a, M: 'a>(ctx: &Ctx, n: u64) -> Element<'a, M> {
    badge_with(ctx, &n.to_string(), Tone::Neutral, None)
}

/// (background, text, outline) of a tone, for components that draw their own frame.
pub fn colors_of(tone: Tone) -> (iced::Color, iced::Color, iced::Color) {
    style::colors(tone)
}
