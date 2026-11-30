//! A search box with a search icon. Debouncing and cancelling of outdated requests live in
//! `universal_query::search_bar`.

use iced::widget::row;
use iced::{Alignment, Length};

use super::icon::icon_colored;
use super::input::TextField;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::IconName;

pub fn search<'a, M: Clone + 'static>(ctx: &Ctx, id: &'static str, value: &'a str, on_input: impl Fn(String) -> M + 'a, on_submit: M) -> Element<'a, M> {
    row![
        icon_colored(ctx, IconName::Search, color::TEXT_MUTED),
        TextField::new(id, "Search", value).on_input(on_input).on_submit(on_submit).width(Length::Fill).view(ctx)
    ]
    .spacing(Space::S.px(ctx.scale))
    .align_y(Alignment::Center)
    .into()
}
