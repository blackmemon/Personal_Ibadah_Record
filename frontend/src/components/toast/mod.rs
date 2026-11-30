//! Temporary notices. Each one has an icon and words and a close button.

use iced::widget::{column, container, row, Space as Gap};
use iced::{Alignment, Length};

use super::badge::Tone;
use super::button::Button;
use super::icon::icon_colored;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::{self, pad, Space};
use crate::theme::{styled, IconName, TextStyle};

#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub tone: Tone,
    pub message: String,
}

pub fn toasts<'a, M: Clone + 'static>(ctx: &Ctx, items: &'a [Toast], on_close: impl Fn(u64) -> M) -> Element<'a, M> {
    let mut col = column![].spacing(Space::S.px(ctx.scale)).width(Length::Shrink);
    for t in items {
        let (bg, fg, outline) = super::badge::colors_of(t.tone);
        let icon = t.tone.default_icon().unwrap_or(IconName::Info);
        let r = row![
            icon_colored(ctx, icon, fg),
            styled(t.message.clone(), TextStyle::Body, ctx.scale).color(color::TEXT).width(Length::Fill),
            Gap::new().width(Space::S.px(ctx.scale)),
            Button::icon_only(IconName::Close).on_press(on_close(t.id)).view(ctx),
        ]
        .spacing(Space::S.px(ctx.scale))
        .align_y(Alignment::Center);
        let scale = ctx.scale;
        col = col.push(container(r).padding(pad(Space::M, scale)).style(move |_: &iced::Theme| iced::widget::container::Style {
            background: Some(iced::Background::Color(color::WHITE)),
            border: iced::Border { color: outline, width: space::FOCUS_WIDTH, radius: space::radius_field(scale).into() },
            shadow: space::overlay_shadow(),
            text_color: Some(bg).map(|_| color::TEXT),
            ..Default::default()
        }));
    }
    col.into()
}
