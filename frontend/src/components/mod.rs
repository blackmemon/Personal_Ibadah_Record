//! Every shared UI component, one folder each (`mod.rs` + `style.rs`). Views depend on components,
//! never the other way round. Components never call the backend and never decide permissions.
//! Catalogue: `components/README.md`.

pub mod alert;
pub mod avatar;
pub mod badge;
pub mod breadcrumb;
pub mod button;
pub mod card;
pub mod chart;
pub mod checkbox;
pub mod data_table;
pub mod date_picker;
pub mod dialog;
pub mod drawer;
pub mod empty_state;
pub mod form;
pub mod icon;
pub mod illustration;
pub mod input;
pub mod label;
pub mod menu;
pub mod pagination;
pub mod progress;
pub mod search;
pub mod section_header;
pub mod select;
pub mod separator;
pub mod sidebar;
pub mod spinner;
pub mod switch;
pub mod tabs;
pub mod toast;
pub mod toolbar;
pub mod top_bar;

use crate::app::focus::FocusId;
use crate::theme::{Scale, Surface};

/// Render context passed to every component view.
#[derive(Debug, Clone, Copy)]
pub struct Ctx {
    /// The user's text scale.
    pub scale: Scale,
    /// The surface the component sits on.
    pub surface: Surface,
    /// From the operating system preference; animations are skipped when true.
    pub reduced_motion: bool,
    pub focused: Option<FocusId>,
    /// Width of the window in logical pixels (kept up to date from resize events).
    pub width: f32,
}

impl Ctx {
    pub fn new(scale: Scale, reduced_motion: bool, focused: Option<FocusId>, width: f32) -> Self {
        Self { scale, surface: Surface::Light, reduced_motion, focused, width }
    }

    pub fn is_focused(&self, id: FocusId) -> bool {
        self.focused == Some(id)
    }

    pub fn on(self, surface: Surface) -> Self {
        Self { surface, ..self }
    }
}

pub type Element<'a, M> = iced::Element<'a, M>;
