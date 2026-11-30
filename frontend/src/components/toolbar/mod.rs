//! A row of controls (search, filter, export, primary action) that wraps when space is short.

use iced::widget::Row;
use iced::Alignment;

use super::{Ctx, Element};
use crate::theme::space::Space;

pub fn toolbar<'a, M: 'a>(ctx: &Ctx, items: Vec<Element<'a, M>>) -> Element<'a, M> {
    Row::with_children(items).spacing(Space::S.px(ctx.scale)).align_y(Alignment::Center).wrap().into()
}
