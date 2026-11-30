//! A table with clear column headings, sortable columns, a row action button, and its own horizontal
//! scrolling so the page never scrolls sideways. Rows are made of cells the caller builds.

use iced::widget::{column, container, row, scrollable, Space as Gap};
use iced::{Alignment, Background, Length, Theme};

use super::button::Button;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::{pad_xy, Space};
use crate::theme::{styled, IconName, Size, TextStyle};
use shared::query::SortKey;

pub struct Column {
    pub label: String,
    /// Field id used for sorting; `None` means not sortable.
    pub sort_field: Option<String>,
    /// How much of a cell's width this column gets, relative to the others.
    pub portion: u16,
}

impl Column {
    pub fn new(label: impl Into<String>, sort_field: Option<&str>, portion: u16) -> Self {
        Self { label: label.into(), sort_field: sort_field.map(String::from), portion }
    }
}

pub struct Row<'a, M> {
    pub cells: Vec<Element<'a, M>>,
    /// Sent when the row's action button is pressed.
    pub action: Option<M>,
}

fn sort_icon(sort: &[SortKey], field: &str) -> Option<IconName> {
    sort.first().filter(|k| k.field == field).map(|k| if k.descending { IconName::ChevronDown } else { IconName::ChevronUp })
}

pub fn data_table<'a, M: Clone + 'static>(
    ctx: &Ctx,
    columns: &[Column],
    sort: &[SortKey],
    on_sort: impl Fn(String) -> M,
    rows: Vec<Row<'a, M>>,
    has_actions: bool,
) -> Element<'a, M> {
    let scale = ctx.scale;
    let cell_px = Size::TableCell.px(scale);
    let total_portion: u16 = columns.iter().map(|c| c.portion).sum::<u16>().max(1);
    let min_width = cell_px * total_portion as f32 + if has_actions { Size::Control.px(scale) } else { 0.0 };
    let action_width = Size::Control.px(scale) + Space::S.px(scale);

    let mut head = row![].spacing(Space::S.px(scale)).align_y(Alignment::Center);
    for c in columns {
        let cell: Element<'a, M> = match &c.sort_field {
            Some(f) => {
                let mut b = Button::ghost(Box::leak(c.label.clone().into_boxed_str())).on_press(on_sort(f.clone()));
                if let Some(i) = sort_icon(sort, f) {
                    b = b.icon(i);
                }
                b.view(ctx)
            }
            None => container(styled(c.label.clone(), TextStyle::Label, scale).color(color::TEXT_MUTED)).padding(pad_xy(Space::M, Space::S, scale)).into(),
        };
        head = head.push(container(cell).width(Length::FillPortion(c.portion)));
    }
    if has_actions {
        head = head.push(Gap::new().width(Length::Fixed(action_width)));
    }
    let header = container(head).style(|_: &Theme| iced::widget::container::Style { background: Some(Background::Color(color::CREAM)), ..Default::default() });

    let mut body = column![].spacing(Space::XS.px(scale));
    for r in rows {
        let mut line = row![].spacing(Space::S.px(scale)).align_y(Alignment::Center);
        for (cell, c) in r.cells.into_iter().zip(columns) {
            line = line.push(container(cell).padding(pad_xy(Space::M, Space::S, scale)).width(Length::FillPortion(c.portion)));
        }
        if has_actions {
            let action: Element<'a, M> = match r.action {
                Some(m) => Button::icon_only(IconName::More).on_press(m).view(ctx),
                None => Gap::new().into(),
            };
            line = line.push(container(action).width(Length::Fixed(action_width)));
        }
        body = body.push(container(line).style(|_: &Theme| iced::widget::container::Style {
            border: iced::Border { color: color::divider(), width: crate::theme::space::BORDER_WIDTH, radius: 0.0.into() },
            ..Default::default()
        }));
    }
    let table = column![header, body].width(Length::Fixed(min_width.max(ctx.width - Size::Sidebar.px(scale) - Space::XL.px(scale) * 2.0)));
    scrollable(table).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::default())).width(Length::Fill).into()
}
