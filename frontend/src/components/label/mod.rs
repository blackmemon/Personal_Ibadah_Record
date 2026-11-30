//! A field with its label above, a required marker, help text and an error message below.
//! "Required" is an asterisk plus the words "(required)" for screen readers, never colour alone.

use iced::widget::{column, row};
use iced::Alignment;

use super::icon::icon_small;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};

pub struct Field<'a, M> {
    label: &'a str,
    required: bool,
    help: Option<&'a str>,
    error: Option<String>,
    control: Element<'a, M>,
}

pub fn field<'a, M: 'a>(label: &'a str, control: impl Into<Element<'a, M>>) -> Field<'a, M> {
    Field { label, required: false, help: None, error: None, control: control.into() }
}

impl<'a, M: 'a> Field<'a, M> {
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn help(mut self, help: &'a str) -> Self {
        self.help = Some(help);
        self
    }

    pub fn error(mut self, error: Option<String>) -> Self {
        self.error = error;
        self
    }

    pub fn view(self, ctx: &Ctx) -> Element<'a, M> {
        let mut head = row![styled(self.label, TextStyle::Label, ctx.scale).color(ctx.surface.text())].spacing(Space::XS.px(ctx.scale));
        if self.required {
            head = head.push(styled("* (required)", TextStyle::Small, ctx.scale).color(color::TEXT_MUTED));
        }
        let mut col = column![head, self.control].spacing(Space::XS.px(ctx.scale));
        if let Some(h) = self.help {
            col = col.push(styled(h, TextStyle::Small, ctx.scale).color(color::TEXT_MUTED));
        }
        if let Some(e) = self.error {
            col = col.push(
                row![icon_small(ctx, IconName::Error, color::DANGER), styled(e, TextStyle::Small, ctx.scale).color(color::DANGER)]
                    .spacing(Space::XS.px(ctx.scale))
                    .align_y(Alignment::Center),
            );
        }
        col.into()
    }
}
