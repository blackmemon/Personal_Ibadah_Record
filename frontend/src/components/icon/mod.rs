//! A Lucide icon drawn with Iced's `svg` widget in the surface's text colour.
//! An icon next to a text label is decorative. An icon-only control must carry an accessible name and a
//! tooltip: use `button::Button::icon_only`, which does both.

use std::cell::RefCell;
use std::collections::HashMap;

use iced::widget::svg::{self, Handle, Svg};
use iced::{Color, Length};

use super::Ctx;
use crate::theme::{IconName, Size};

thread_local! {
    static HANDLES: RefCell<HashMap<IconName, Handle>> = RefCell::new(HashMap::new());
}

fn handle(name: IconName) -> Handle {
    HANDLES.with(|h| h.borrow_mut().entry(name).or_insert_with(|| Handle::from_memory(name.svg())).clone())
}

pub fn icon_sized<'a>(name: IconName, size: Size, color: Color, ctx: &Ctx) -> Svg<'a> {
    let px = size.px(ctx.scale);
    Svg::new(handle(name)).width(Length::Fixed(px)).height(Length::Fixed(px)).style(move |_, _| svg::Style { color: Some(color) })
}

/// Default size, coloured for the surface the icon sits on.
pub fn icon<'a>(ctx: &Ctx, name: IconName) -> Svg<'a> {
    icon_sized(name, Size::Icon, ctx.surface.text(), ctx)
}

pub fn icon_colored<'a>(ctx: &Ctx, name: IconName, color: Color) -> Svg<'a> {
    icon_sized(name, Size::Icon, color, ctx)
}

pub fn icon_small<'a>(ctx: &Ctx, name: IconName, color: Color) -> Svg<'a> {
    icon_sized(name, Size::IconSmall, color, ctx)
}
