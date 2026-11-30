//! A dropdown or row-action menu. Build it inside `layouts::overlay_host`, which traps focus
//! while it is open, closes it with Escape and returns focus to the opener.

mod style;

use iced::widget::{column, container};
use iced::Length;

use super::button::Button;
use super::{Ctx, Element};
use crate::theme::space::{pad, Space};
use crate::theme::IconName;

pub use style::panel as panel_style;

pub struct MenuItem<M> {
    pub label: String,
    pub icon: Option<IconName>,
    pub message: M,
    pub danger: bool,
}

impl<M> MenuItem<M> {
    pub fn new(label: impl Into<String>, icon: IconName, message: M) -> Self {
        Self { label: label.into(), icon: Some(icon), message, danger: false }
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

pub fn menu<'a, M: Clone + 'static>(ctx: &Ctx, items: Vec<MenuItem<M>>) -> Element<'a, M> {
    let mut col = column![].spacing(Space::XS.px(ctx.scale));
    for it in items {
        let label: &'static str = Box::leak(it.label.into_boxed_str());
        let mut b = if it.danger { Button::danger(label) } else { Button::ghost(label) };
        if let Some(i) = it.icon {
            b = b.icon(i);
        }
        col = col.push(b.on_press(it.message).full_width().view(ctx));
    }
    container(col).padding(pad(Space::S, ctx.scale)).width(Length::Shrink).style(style::panel(ctx.scale)).into()
}
