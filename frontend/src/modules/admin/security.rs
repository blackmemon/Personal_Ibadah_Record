//! The security facts of this installation. The 24-hour session limit and the keep-until-deleted
//! retention rule are fixed by design and are not editable here.

use iced::widget::column;
use iced::Task;
use shared::modules::settings::SecurityInfo;

use crate::components::alert::alert;
use crate::components::badge::Tone;
use crate::components::card::{card, kpi_card};
use crate::components::section_header::section_header;
use crate::components::spinner::spinner;
use crate::components::{Ctx, Element};
use crate::modules::{fail, Effect, Env};
use crate::services::api::ApiResult;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};

#[derive(Debug, Clone)]
pub enum Msg {
    Loaded(ApiResult<SecurityInfo>),
}

#[derive(Default)]
pub struct State {
    pub info: Option<SecurityInfo>,
}

pub fn duration_text(secs: u64) -> String {
    match secs {
        s if s % 3600 == 0 && s >= 3600 => format!("{} hours", s / 3600),
        s if s % 60 == 0 => format!("{} minutes", s / 60),
        s => format!("{s} seconds"),
    }
}

impl State {
    pub fn load(&mut self, env: &Env) -> Task<Msg> {
        let api = env.api.clone();
        Task::perform(async move { api.get::<SecurityInfo>("/security").await }, Msg::Loaded)
    }

    pub fn update(&mut self, msg: Msg, fx: &mut Vec<Effect>) {
        match msg {
            Msg::Loaded(Ok(i)) => self.info = Some(i),
            Msg::Loaded(Err(f)) => fail(&f, fx),
        }
    }

    pub fn view<'a>(&'a self, ctx: &Ctx) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let Some(i) = &self.info else { return spinner(ctx, "Loading…") };
        let facts = iced::widget::Row::with_children(vec![
            iced::widget::container(kpi_card(ctx, &duration_text(i.idle_timeout_secs), "Automatic sign-out when idle", Some(IconName::Lock)))
                .width(iced::Length::FillPortion(1))
                .into(),
            iced::widget::container(kpi_card(ctx, &duration_text(i.session_hard_limit_secs), "Longest a sign-in lasts (fixed)", Some(IconName::Shield)))
                .width(iced::Length::FillPortion(1))
                .into(),
            iced::widget::container(kpi_card(
                ctx,
                &format!("{} tries", i.max_login_failures),
                &format!("Then locked for {}", duration_text(i.lockout_secs)),
                Some(IconName::Key),
            ))
            .width(iced::Length::FillPortion(1))
            .into(),
        ])
        .spacing(Space::M.px(scale));
        column![
            section_header(ctx, "Security", Some("How sign-in and sessions are protected."), None),
            facts,
            alert(
                ctx,
                Tone::Info,
                "The 24-hour sign-in limit and the rule that records are kept until their owner deletes them are fixed. They cannot be changed here."
            ),
            card(
                ctx,
                column![styled("Data retention", TextStyle::H3, scale), styled(i.data_retention.clone(), TextStyle::Body, scale)].spacing(Space::S.px(scale))
            ),
        ]
        .spacing(Space::L.px(scale))
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_naturally() {
        assert_eq!(duration_text(1200), "20 minutes");
        assert_eq!(duration_text(86_400), "24 hours");
        assert_eq!(duration_text(45), "45 seconds");
    }
}
