//! Primary, secondary, danger, ghost and link buttons, with an optional icon, a loading state and an
//! icon-only form that always carries an accessible name and a tooltip.

mod style;

use iced::widget::{button, container, row, tooltip};
use iced::{Alignment, Length};

use super::icon::icon_colored;
use super::{Ctx, Element};
use crate::app::focus;
use crate::theme::color;
use crate::theme::space::{pad_xy, Space as Sp};
use crate::theme::{styled, IconName, TextStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Primary,
    Secondary,
    Danger,
    Ghost,
    Link,
    /// A filled, rounded tile (the active navigation item).
    Tile,
}

pub struct Button<'a, M> {
    label: &'a str,
    variant: Variant,
    icon: Option<IconName>,
    on_press: Option<M>,
    loading: bool,
    fill: bool,
    icon_only: bool,
}

impl<'a, M: Clone + 'static> Button<'a, M> {
    fn new(label: &'a str, variant: Variant) -> Self {
        Self { label, variant, icon: None, on_press: None, loading: false, fill: false, icon_only: false }
    }

    pub fn primary(label: &'a str) -> Self {
        Self::new(label, Variant::Primary)
    }

    pub fn secondary(label: &'a str) -> Self {
        Self::new(label, Variant::Secondary)
    }

    pub fn danger(label: &'a str) -> Self {
        Self::new(label, Variant::Danger)
    }

    pub fn ghost(label: &'a str) -> Self {
        Self::new(label, Variant::Ghost)
    }

    pub fn tile(label: &'a str) -> Self {
        Self::new(label, Variant::Tile)
    }

    pub fn link(label: &'a str) -> Self {
        Self::new(label, Variant::Link)
    }

    /// An icon without visible text. The icon's name is the accessible name and the tooltip.
    pub fn icon_only(name: IconName) -> Self {
        let mut b = Self::new(name.name(), Variant::Ghost);
        b.icon = Some(name);
        b.icon_only = true;
        b
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn on_press(mut self, message: M) -> Self {
        self.on_press = Some(message);
        self
    }

    /// `None` shows the button disabled.
    pub fn on_press_maybe(mut self, message: Option<M>) -> Self {
        self.on_press = message;
        self
    }

    /// Presses only when `enabled`; otherwise the button is shown disabled.
    pub fn on_press_if(mut self, enabled: bool, message: M) -> Self {
        self.on_press = enabled.then_some(message);
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.fill = true;
        self
    }

    pub fn view(self, ctx: &Ctx) -> Element<'a, M> {
        let message = if self.loading { None } else { self.on_press.clone() };
        let id = focus::register_button(message.as_ref());
        let focused = ctx.is_focused(id);
        let surface = ctx.surface;
        let text_color = match self.variant {
            Variant::Primary | Variant::Danger => color::WHITE,
            Variant::Link => {
                if surface.is_dark() {
                    color::GOLD_SOFT
                } else {
                    color::EMERALD
                }
            }
            _ => surface.text(),
        };
        let mut content = row![].spacing(Sp::S.px(ctx.scale)).align_y(Alignment::Center);
        let icon_name = if self.loading { Some(IconName::Spinner) } else { self.icon };
        if let Some(i) = icon_name {
            content = content.push(icon_colored(ctx, i, text_color));
        }
        if !self.icon_only {
            let label = if self.loading { "Working…" } else { self.label };
            let style = if self.variant == Variant::Link { TextStyle::Body } else { TextStyle::Label };
            content = content.push(styled(label, style, ctx.scale).color(text_color));
        }
        let mut b = button(content).padding(pad_xy(if self.icon_only { Sp::S } else { Sp::M }, Sp::S, ctx.scale)).style(style::style(
            self.variant,
            surface,
            ctx.scale,
            focused,
        ));
        if self.fill {
            b = b.width(Length::Fill);
        }
        if let Some(m) = message {
            b = b.on_press(m);
        }
        let b: Element<'a, M> = b.into();
        if self.icon_only {
            let tip = container(styled(self.label, TextStyle::Small, ctx.scale).color(color::TEXT))
                .padding(pad_xy(Sp::S, Sp::XS, ctx.scale))
                .style(crate::components::menu::panel_style(ctx.scale));
            return tooltip(b, tip, tooltip::Position::Bottom).gap(Sp::XS.px(ctx.scale)).into();
        }
        b
    }
}
