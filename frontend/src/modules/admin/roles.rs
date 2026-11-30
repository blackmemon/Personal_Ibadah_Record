//! Roles as cards: what each role may do and how many people hold it.

use iced::widget::{column, row};
use iced::{Length, Task};
use shared::modules::users::RoleCard;

use crate::components::badge::{badge_with, Tone};
use crate::components::card::card;
use crate::components::section_header::section_header;
use crate::components::spinner::spinner;
use crate::components::{Ctx, Element};
use crate::modules::{fail, Effect, Env};
use crate::services::api::ApiResult;
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, TextStyle};

#[derive(Debug, Clone)]
pub enum Msg {
    Loaded(ApiResult<Vec<RoleCard>>),
}

#[derive(Default)]
pub struct State {
    pub cards: Option<Vec<RoleCard>>,
}

pub fn permission_label(p: &str) -> &'static str {
    match p {
        "records.manage" => "Own records",
        "data.import_export" => "Import and export",
        "settings.manage" => "Own settings",
        "users.manage" => "Manage people",
        "audit.read" => "Audit and change logs",
        "backup.manage" => "Backups",
        _ => "Other",
    }
}

impl State {
    pub fn load(&mut self, env: &Env) -> Task<Msg> {
        let api = env.api.clone();
        Task::perform(async move { api.get::<Vec<RoleCard>>("/roles").await }, Msg::Loaded)
    }

    pub fn update(&mut self, msg: Msg, fx: &mut Vec<Effect>) {
        match msg {
            Msg::Loaded(Ok(c)) => self.cards = Some(c),
            Msg::Loaded(Err(f)) => fail(&f, fx),
        }
    }

    pub fn view<'a>(&'a self, ctx: &Ctx) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let Some(cards) = &self.cards else { return spinner(ctx, "Loading roles…") };
        let mut r = iced::widget::Row::new().spacing(Space::M.px(scale));
        for c in cards {
            let mut tags = iced::widget::Row::new().spacing(Space::S.px(scale));
            for p in &c.permissions {
                tags = tags.push(badge_with(ctx, permission_label(p), Tone::Info, None));
            }
            r = r.push(
                iced::widget::container(card(
                    ctx,
                    column![
                        row![
                            styled(c.role.label(), TextStyle::H2, scale).color(color::TEXT),
                            iced::widget::Space::new().width(Length::Fill),
                            styled(format!("{} people", c.user_count), TextStyle::Label, scale).color(color::EMERALD)
                        ],
                        styled(c.description.clone(), TextStyle::Body, scale).color(color::TEXT_MUTED),
                        tags.wrap(),
                    ]
                    .spacing(Space::M.px(scale)),
                ))
                .width(Length::FillPortion(1)),
            );
        }
        column![section_header(ctx, "Roles", Some("Roles are fixed. Change who has one on the People screen."), None), r].spacing(Space::L.px(scale)).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_permission_has_a_plain_label() {
        for p in shared::modules::users::perm::ALL {
            assert_ne!(permission_label(p), "Other", "{p}");
        }
    }
}
