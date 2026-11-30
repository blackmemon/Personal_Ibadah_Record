//! The signed-in navigation: logo tile, one item per application area (icon and short label),
//! the active item as a filled tile, a pending-work count where a queue has items, and Sign out at the bottom.

mod style;

use iced::widget::{column, container, row, scrollable, Space as Gap};
use iced::{Alignment, Length};

use super::badge;
use super::button::Button;
use super::icon::icon_colored;
use super::{Ctx, Element};
use crate::theme::color::{self, Surface};
use crate::theme::space::{pad, Space};
use crate::theme::{styled, IconName, Size, TextStyle};

pub struct NavItem<M> {
    pub label: &'static str,
    pub icon: IconName,
    pub active: bool,
    pub count: Option<u64>,
    pub message: M,
}

/// A section label in the navigation (for example "Administration").
pub enum Entry<M> {
    Item(NavItem<M>),
    Heading(&'static str),
}

fn logo<'a, M: 'a>(ctx: &Ctx) -> Element<'a, M> {
    row![
        container(icon_colored(ctx, IconName::Book, color::GOLD_SOFT)).padding(pad(Space::S, ctx.scale)),
        column![
            styled("Personal", TextStyle::Small, ctx.scale).color(color::TEXT_ON_DARK_MUTED),
            styled("Ibadah Record", TextStyle::H3, ctx.scale).color(color::TEXT_ON_DARK),
        ],
    ]
    .spacing(Space::S.px(ctx.scale))
    .align_y(Alignment::Center)
    .into()
}

/// The list of items (used in the sidebar and in the small-screen menu).
pub fn nav_list<'a, M: Clone + 'static>(ctx: &Ctx, entries: Vec<Entry<M>>, sign_out: M) -> Element<'a, M> {
    let dark = ctx.on(Surface::Dark);
    let mut items = column![].spacing(Space::XS.px(ctx.scale));
    for e in entries {
        match e {
            Entry::Heading(h) => {
                items = items.push(container(styled(h, TextStyle::Small, ctx.scale).color(color::TEXT_ON_DARK_MUTED)).padding(pad(Space::S, ctx.scale)));
            }
            Entry::Item(it) => {
                let b = if it.active { Button::tile(it.label) } else { Button::ghost(it.label) }.icon(it.icon).on_press(it.message).full_width().view(&dark);
                let mut r = row![b].align_y(Alignment::Center);
                if let Some(n) = it.count.filter(|n| *n > 0) {
                    r = r.push(badge::count(&dark, n));
                }
                items = items.push(r);
            }
        }
    }
    column![scrollable(items).height(Length::Fill), Button::ghost("Sign out").icon(IconName::SignOut).on_press(sign_out).full_width().view(&dark)]
        .spacing(Space::M.px(ctx.scale))
        .height(Length::Fill)
        .into()
}

pub fn sidebar<'a, M: Clone + 'static>(ctx: &Ctx, entries: Vec<Entry<M>>, sign_out: M) -> Element<'a, M> {
    let scale = ctx.scale;
    container(column![logo(ctx), nav_list(ctx, entries, sign_out)].spacing(Space::L.px(scale)))
        .padding(pad(Space::M, scale))
        .width(Length::Fixed(Size::Sidebar.px(scale)))
        .height(Length::Fill)
        .style(style::sidebar())
        .into()
}

pub fn logo_only<'a, M: 'a>(ctx: &Ctx) -> Element<'a, M> {
    let _ = Gap::new();
    logo(&ctx.on(Surface::Dark))
}
