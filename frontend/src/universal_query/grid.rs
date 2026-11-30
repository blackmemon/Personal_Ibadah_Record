//! The query grid: sortable table, totals row computed by the backend over the WHOLE filtered result,
//! and pagination. Rows are never searched, sorted or totalled in the browser.

use iced::widget::{column, container, row, Space as Gap};
use iced::Length;
use serde_json::{Map, Value as Json};
use shared::query::{FieldKind, FieldSchema};

use super::state::{Msg, QueryPanel};
use crate::components::badge::{badge, Tone};
use crate::components::data_table::{data_table, Column, Row};
use crate::components::empty_state::empty_state;
use crate::components::pagination::pagination;
use crate::components::spinner::spinner;
use crate::components::{Ctx, Element};
use crate::services::browser;
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};
use shared::format::group_thousands;

pub fn last_page(total: u64, size: u32) -> u32 {
    crate::components::pagination::pages(total, size)
}

/// How one cell looks when the module has no special renderer.
pub fn default_cell<'a, M: 'a>(ctx: &Ctx, field: &FieldSchema, value: &Json) -> Element<'a, M> {
    match (field.kind, value) {
        (_, Json::Null) => styled("—", TextStyle::Body, ctx.scale).color(color::TEXT_MUTED).into(),
        (FieldKind::Boolean, Json::Bool(b)) => {
            if *b {
                badge(ctx, "Yes", Tone::Success)
            } else {
                badge(ctx, "No", Tone::Neutral)
            }
        }
        (FieldKind::Money, Json::Number(n)) => styled(group_thousands(n.as_i64().unwrap_or(0)), TextStyle::Body, ctx.scale).into(),
        (FieldKind::Date, Json::String(s)) => {
            styled(chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map(browser::short_date).unwrap_or_else(|_| s.clone()), TextStyle::Body, ctx.scale).into()
        }
        (FieldKind::Timestamp, Json::String(s)) => styled(browser::format_local(s), TextStyle::Body, ctx.scale).into(),
        (FieldKind::Enumeration, Json::String(s)) => {
            let label = field.options.as_ref().and_then(|o| o.iter().find(|(v, _)| v == s).map(|(_, l)| l.clone())).unwrap_or_else(|| s.clone());
            badge(ctx, &label, Tone::Info)
        }
        (_, Json::String(s)) => styled(s.clone(), TextStyle::Body, ctx.scale).into(),
        (_, Json::Number(n)) => styled(n.to_string(), TextStyle::Body, ctx.scale).into(),
        (_, Json::Bool(b)) => styled(b.to_string(), TextStyle::Body, ctx.scale).into(),
        (_, other) => styled(other.to_string(), TextStyle::Body, ctx.scale).into(),
    }
}

pub type CellFn<'f, 'a, M> = &'f dyn Fn(&Ctx, &FieldSchema, &Map<String, Json>) -> Option<Element<'a, M>>;

/// `columns`: field ids to show, in order. `cell` may override how a cell looks (return `None` for the default).
/// `row_action` gives the message for a row's action button.
#[allow(clippy::type_complexity)]
pub fn grid<'a, M: Clone + 'static>(
    ctx: &Ctx,
    panel: &'a QueryPanel,
    columns: &[&str],
    wrap: impl Fn(Msg) -> M + Copy + 'static,
    cell: CellFn<'_, 'a, M>,
    row_action: Option<&dyn Fn(&Map<String, Json>) -> M>,
) -> Element<'a, M> {
    let scale = ctx.scale;
    let Some(resp) = &panel.response else {
        return if panel.loading {
            spinner(ctx, "Loading…")
        } else {
            empty_state(ctx, IconName::Info, "Nothing to show yet", "The list could not be loaded.", None)
        };
    };
    let fields: Vec<&FieldSchema> = columns.iter().filter_map(|id| panel.fields().iter().find(|f| f.id == *id)).collect();
    if resp.rows.is_empty() {
        let filtered = !panel.search.trim().is_empty() || panel.filter.is_some();
        return empty_state(
            ctx,
            IconName::Search,
            if filtered { "No results" } else { "Nothing here yet" },
            if filtered { "Nothing matches the search or filters. Clear them to see everything." } else { "Nothing has been added yet." },
            None,
        );
    }
    let cols: Vec<Column> = fields
        .iter()
        .map(|f| Column::new(f.label.clone(), f.sortable.then_some(f.id.as_str()), if matches!(f.kind, FieldKind::Text) { 3 } else { 2 }))
        .collect();
    let rows: Vec<Row<'a, M>> = resp
        .rows
        .iter()
        .map(|r| Row {
            cells: fields.iter().map(|f| cell(ctx, f, r).unwrap_or_else(|| default_cell(ctx, f, r.get(&f.id).unwrap_or(&Json::Null)))).collect(),
            action: row_action.map(|a| a(r)),
        })
        .collect();
    let table = data_table(ctx, &cols, &panel.sort, move |f| wrap(Msg::Sort(f)), rows, row_action.is_some());
    let mut col = column![table].spacing(Space::M.px(scale));
    if let Some(t) = &resp.totals {
        let matching = t.get("rows").and_then(Json::as_u64).unwrap_or(0);
        let mut line = row![styled(format!("Total (all {matching} matching rows)"), TextStyle::Label, scale).color(color::TEXT)].spacing(Space::L.px(scale));
        for f in fields.iter().filter(|f| t.contains_key(&f.id)) {
            if let Some(n) = t.get(&f.id).and_then(Json::as_i64) {
                line = line.push(styled(format!("{}: {}", f.label, group_thousands(n)), TextStyle::Body, scale).color(color::EMERALD));
            }
        }
        col = col.push(container(line.wrap()).width(Length::Fill));
    }
    col = col.push(pagination(ctx, panel.page, panel.page_size, panel.total(), move |p| wrap(Msg::Page(p))));
    if panel.loading {
        col = col.push(row![spinner(ctx, "Updating…"), Gap::new().width(Length::Fill)]);
    }
    col.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_page_is_at_least_one() {
        assert_eq!((last_page(0, 25), last_page(26, 25)), (1, 2));
    }
}
