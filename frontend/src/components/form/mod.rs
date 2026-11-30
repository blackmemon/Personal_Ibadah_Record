//! A form card: a title, sections of fields in a responsive grid, and Cancel and Save actions.
//! Fields sit in two columns on wide screens and one column on narrow ones.

use iced::widget::{column, row, Row, Space as Gap};
use iced::{Alignment, Length};

use super::button::Button;
use super::card::card;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, Size, TextStyle};

pub fn form_card<'a, M: Clone + 'static>(ctx: &Ctx, title: &str, fields: Vec<Element<'a, M>>, actions: Vec<Element<'a, M>>) -> Element<'a, M> {
    let scale = ctx.scale;
    let mut buttons = Row::new().spacing(Space::S.px(scale)).align_y(Alignment::Center);
    buttons = buttons.push(Gap::new().width(Length::Fill));
    for a in actions {
        buttons = buttons.push(a);
    }
    card(ctx, column![styled(title.to_string(), TextStyle::H2, scale).color(color::TEXT), grid(ctx, fields), buttons].spacing(Space::L.px(scale)))
}

/// A responsive grid of fields: two columns when the window is wide, otherwise one.
pub fn grid<'a, M: 'a>(ctx: &Ctx, fields: Vec<Element<'a, M>>) -> Element<'a, M> {
    let scale = ctx.scale;
    let two = ctx.width >= Size::TwoColumnBreakpoint.px(scale);
    let mut col = column![].spacing(Space::M.px(scale));
    if two {
        let mut it = fields.into_iter();
        while let Some(a) = it.next() {
            let b: Element<'a, M> = it.next().unwrap_or_else(|| Gap::new().into());
            col = col.push(row![a, b].spacing(Space::M.px(scale)));
        }
    } else {
        for f in fields {
            col = col.push(f);
        }
    }
    col.into()
}

pub fn cancel_save<'a, M: Clone + 'static>(ctx: &Ctx, cancel: M, save: Option<M>, saving: bool) -> Vec<Element<'a, M>> {
    vec![Button::secondary("Cancel").on_press(cancel).view(ctx), Button::primary("Save").loading(saving).on_press_maybe(save).view(ctx)]
}
