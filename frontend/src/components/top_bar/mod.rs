//! Page title on the left; menu button (small screens), notification slot and the user chip on the right.

use iced::widget::{container, row, Space as Gap};
use iced::{Alignment, Length};

use super::avatar::avatar;
use super::button::Button;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::{pad_xy, Space};
use crate::theme::{styled, IconName, Size, TextStyle};

pub struct UserChip<M> {
    pub initials: String,
    pub name: String,
    pub on_open: M,
}

pub fn top_bar<'a, M: Clone + 'static>(ctx: &Ctx, title: &str, menu_button: Option<M>, user: UserChip<M>) -> Element<'a, M> {
    let scale = ctx.scale;
    let mut r = row![].spacing(Space::M.px(scale)).align_y(Alignment::Center);
    if let Some(m) = menu_button {
        r = r.push(Button::icon_only(IconName::Menu).on_press(m).view(ctx));
    }
    r = r.push(styled(title.to_string(), TextStyle::H1, scale).color(color::TEXT));
    r = r.push(Gap::new().width(Length::Fill));
    let chip = row![
        avatar(ctx, &user.initials, Size::Avatar),
        styled(user.name, TextStyle::Label, scale).color(color::TEXT),
        super::icon::icon_colored(ctx, IconName::ChevronDown, color::TEXT_MUTED),
    ]
    .spacing(Space::S.px(scale))
    .align_y(Alignment::Center);
    // the chip is one button so the whole thing is keyboard reachable
    let id = crate::app::focus::register_button(Some(&user.on_open));
    let focused = ctx.is_focused(id);
    let chip_button = iced::widget::button(chip).padding(pad_xy(Space::S, Space::XS, scale)).on_press(user.on_open).style(move |_, status| {
        let mut s = iced::widget::button::Style { text_color: color::TEXT, ..Default::default() };
        if matches!(status, iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed) {
            s.background = Some(iced::Background::Color(color::CREAM_DEEP));
        }
        s.border = iced::Border {
            color: if focused { color::EMERALD } else { iced::Color::TRANSPARENT },
            width: if focused { crate::theme::space::FOCUS_WIDTH } else { 0.0 },
            radius: crate::theme::space::radius_field(scale).into(),
        };
        s
    });
    r = r.push(chip_button);
    container(r).width(Length::Fill).into()
}
