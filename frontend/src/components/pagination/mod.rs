//! Page buttons and "Showing x-y of z".

use iced::Alignment;

use super::button::Button;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};

pub fn range_text(page: u32, size: u32, total: u64) -> String {
    if total == 0 {
        return "No results".to_string();
    }
    let first = (page as u64 - 1) * size as u64 + 1;
    let last = (page as u64 * size as u64).min(total);
    format!("Showing {first}–{last} of {total}")
}

pub fn pages(total: u64, size: u32) -> u32 {
    (total.div_ceil(size.max(1) as u64)).max(1) as u32
}

pub fn pagination<'a, M: Clone + 'static>(ctx: &Ctx, page: u32, size: u32, total: u64, on_page: impl Fn(u32) -> M) -> Element<'a, M> {
    let last = pages(total, size);
    iced::widget::Row::with_children(vec![
        styled(range_text(page, size, total), TextStyle::Small, ctx.scale).color(color::TEXT_MUTED).into(),
        Button::secondary("Previous").icon(IconName::ChevronLeft).on_press_if(page > 1, on_page(page.saturating_sub(1).max(1))).view(ctx),
        styled(format!("Page {page} of {last}"), TextStyle::Small, ctx.scale).color(color::TEXT).into(),
        Button::secondary("Next").icon(IconName::ChevronRight).on_press_if(page < last, on_page(page + 1)).view(ctx),
    ])
    .spacing(Space::M.px(ctx.scale))
    .align_y(Alignment::Center)
    .wrap()
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_and_page_count() {
        assert_eq!(range_text(1, 25, 133), "Showing 1–25 of 133");
        assert_eq!(range_text(6, 25, 133), "Showing 126–133 of 133");
        assert_eq!(range_text(1, 25, 0), "No results");
        assert_eq!((pages(0, 25), pages(25, 25), pages(26, 25), pages(133, 25)), (1, 1, 2, 6));
    }
}
