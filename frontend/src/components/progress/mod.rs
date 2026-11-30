//! A progress bar with its percentage in words.

use iced::widget::{container, row, Space as Gap};
use iced::{Background, Border, Length, Theme};

use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::{Space, RADIUS_PILL};

/// `percent` is 0 to 100.
pub fn progress_bar<'a, M: 'a>(ctx: &Ctx, percent: f64, fill: iced::Color) -> Element<'a, M> {
    let p = percent.clamp(0.0, 100.0);
    let height = Space::S.px(ctx.scale);
    let portion = |v: f64| (v * 10.0).round() as u16;
    let done = portion(p);
    let rest = portion(100.0 - p);
    let track = |_: &Theme| iced::widget::container::Style {
        background: Some(Background::Color(color::with_alpha(color::EMERALD, 0.12))),
        border: Border { radius: RADIUS_PILL.into(), ..Border::default() },
        ..Default::default()
    };
    let bar =
        container(Gap::new().height(Length::Fixed(height))).width(Length::FillPortion(done.max(1))).style(move |_: &Theme| iced::widget::container::Style {
            background: Some(Background::Color(fill)),
            border: Border { radius: RADIUS_PILL.into(), ..Border::default() },
            ..Default::default()
        });
    let inner: Element<'a, M> = if done == 0 {
        Gap::new().height(Length::Fixed(height)).width(Length::Fill).into()
    } else if rest == 0 {
        bar.width(Length::Fill).into()
    } else {
        row![bar, Gap::new().width(Length::FillPortion(rest))].into()
    };
    container(inner).width(Length::Fill).style(track).into()
}
