//! The locked signed-in layout: sidebar on the left (a menu on small screens), top bar with the page
//! title and the user chip, and the content area that scrolls by itself. Every signed-in screen uses it.

use iced::widget::{column, container, row, scrollable};
use iced::{Alignment, Length};

use crate::components::card::page_style;
use crate::components::sidebar::{nav_list, sidebar, Entry};
use crate::components::top_bar::{top_bar, UserChip};
use crate::components::{Ctx, Element};
use crate::theme::space::{pad, Space};
use crate::theme::Size;

pub fn is_wide(ctx: &Ctx) -> bool {
    ctx.width >= Size::SidebarBreakpoint.px(ctx.scale)
}

pub struct Shell<'a, M> {
    pub title: &'a str,
    pub entries: Vec<Entry<M>>,
    pub sign_out: M,
    pub user: UserChip<M>,
    pub open_menu: M,
    pub content: Element<'a, M>,
}

pub fn shell<'a, M: Clone + 'static>(ctx: &Ctx, s: Shell<'a, M>) -> Element<'a, M> {
    let scale = ctx.scale;
    let wide = is_wide(ctx);
    let bar = top_bar(ctx, s.title, (!wide).then(|| s.open_menu.clone()), s.user);
    let body = scrollable(
        container(container(s.content).max_width(Size::Content.px(scale)).width(Length::Fill))
            .padding(pad(Space::L, scale))
            .width(Length::Fill)
            .center_x(Length::Fill),
    )
    .height(Length::Fill);
    let main = column![container(bar).padding(pad(Space::M, scale)), body].width(Length::Fill).height(Length::Fill);
    let page: Element<'a, M> =
        if wide { row![sidebar(ctx, s.entries, s.sign_out), main].height(Length::Fill).align_y(Alignment::Start).into() } else { main.into() };
    container(page).width(Length::Fill).height(Length::Fill).style(page_style()).into()
}

/// The navigation list shown as a drawer on small screens.
pub fn mobile_nav<'a, M: Clone + 'static>(ctx: &Ctx, entries: Vec<Entry<M>>, sign_out: M) -> Element<'a, M> {
    nav_list(ctx, entries, sign_out)
}
