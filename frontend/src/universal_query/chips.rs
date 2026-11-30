//! One chip per top-level rule, readable as a sentence and removable.

use iced::widget::row;
use iced::Alignment;
use shared::query::{describe, FieldSchema, FilterNode};

use super::filter_builder::Builder;
use super::state::Msg;
use crate::components::badge::{badge_with, Tone};
use crate::components::button::Button;
use crate::components::{Ctx, Element};
use crate::theme::space::Space;
use crate::theme::IconName;
use iced::widget::Row;

pub fn texts(builder: &Builder, fields: &[FieldSchema]) -> Vec<String> {
    match builder.to_filter(fields) {
        Ok(Some(FilterNode::Group(g))) => g.children.iter().map(|c| describe(c, fields)).collect(),
        _ => vec![],
    }
}

pub fn view<'a, M: Clone + 'static>(ctx: &Ctx, builder: &Builder, fields: &[FieldSchema], wrap: impl Fn(Msg) -> M + Copy + 'a) -> Option<Element<'a, M>> {
    let items = texts(builder, fields);
    if items.is_empty() {
        return None;
    }
    let mut r = Row::new().spacing(Space::S.px(ctx.scale)).align_y(Alignment::Center);
    for (i, t) in items.into_iter().enumerate() {
        r = r.push(
            row![badge_with(ctx, &t, Tone::Info, Some(IconName::Filter)), Button::icon_only(IconName::Close).on_press(wrap(Msg::RemoveChip(i))).view(ctx)]
                .spacing(Space::XS.px(ctx.scale))
                .align_y(Alignment::Center),
        );
    }
    Some(r.wrap().into())
}

#[cfg(test)]
mod tests {
    use super::super::filter_builder::Event;
    use super::*;
    use shared::query::{FieldKind, Operator};

    #[test]
    fn chips_read_like_sentences() {
        let fields = vec![FieldSchema {
            id: "fajr".into(),
            label: "Fajr".into(),
            kind: FieldKind::Boolean,
            searchable: false,
            filterable: true,
            sortable: true,
            operators: vec![Operator::Equals],
            options: None,
        }];
        let mut b = Builder::default();
        assert!(texts(&b, &fields).is_empty());
        b.apply(Event::AddRule(vec![]), &fields);
        assert_eq!(texts(&b, &fields), vec!["Fajr is yes".to_string()]);
    }
}
