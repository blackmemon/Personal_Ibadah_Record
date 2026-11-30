//! A single-line text field. It registers with the shared focus module so Tab reaches it.

mod style;

use iced::widget::{text_input, Id};
use iced::Length;

use super::{Ctx, Element};
use crate::app::focus;
use crate::theme::space::{pad_xy, Space};
use crate::theme::TextStyle;

pub struct TextField<'a, M> {
    id: &'static str,
    placeholder: &'a str,
    value: &'a str,
    on_input: Option<Box<dyn Fn(String) -> M + 'a>>,
    on_submit: Option<M>,
    secure: bool,
    error: bool,
    width: Length,
}

impl<'a, M: Clone + 'static> TextField<'a, M> {
    /// `id` must be unique on the screen (it is also the widget id used to give the field keyboard focus).
    pub fn new(id: &'static str, placeholder: &'a str, value: &'a str) -> Self {
        Self { id, placeholder, value, on_input: None, on_submit: None, secure: false, error: false, width: Length::Fill }
    }

    pub fn on_input(mut self, f: impl Fn(String) -> M + 'a) -> Self {
        self.on_input = Some(Box::new(f));
        self
    }

    pub fn on_submit(mut self, m: M) -> Self {
        self.on_submit = Some(m);
        self
    }

    pub fn secure(mut self) -> Self {
        self.secure = true;
        self
    }

    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    pub fn width(mut self, w: Length) -> Self {
        self.width = w;
        self
    }

    pub fn view(self, ctx: &Ctx) -> Element<'a, M> {
        let fid = focus::register_input(self.id);
        let mut t = text_input::TextInput::new(self.placeholder, self.value)
            .id(Id::new(self.id))
            .size(TextStyle::Body.size(ctx.scale))
            .font(TextStyle::Body.font())
            .padding(pad_xy(Space::M, Space::S, ctx.scale))
            .width(self.width)
            .style(style::style(ctx.scale, self.error, ctx.is_focused(fid)));
        if let Some(f) = self.on_input {
            t = t.on_input(f);
        }
        if let Some(m) = self.on_submit {
            t = t.on_submit(m);
        }
        if self.secure {
            t = t.secure(true);
        }
        t.into()
    }
}
