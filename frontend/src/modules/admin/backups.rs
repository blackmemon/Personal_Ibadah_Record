//! Backups: list, make one now, download one, restore one (signs everyone out).

use iced::widget::{column, row};
use iced::{Alignment, Length, Task};
use shared::modules::backup::BackupInfo;
use shared::modules::users::Confirm;

use crate::components::alert::alert;
use crate::components::badge::Tone;
use crate::components::button::Button;
use crate::components::card::card;
use crate::components::dialog::dialog;
use crate::components::empty_state::empty_state;
use crate::components::section_header::section_header;
use crate::components::spinner::spinner;
use crate::components::{Ctx, Element};
use crate::layouts::overlay_host::{Overlay, Placement};
use crate::modules::{done, fail, Effect, Env};
use crate::services::api::{file_name, ApiResult, Failure};
use crate::services::browser;
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};

#[derive(Debug, Clone)]
pub enum Msg {
    Loaded(ApiResult<Vec<BackupInfo>>),
    Create,
    Created(ApiResult<BackupInfo>),
    Download(String),
    Downloaded(ApiResult<String>),
    AskRestore(String),
    CancelRestore,
    ConfirmRestore,
    Restored(ApiResult<BackupInfo>),
}

#[derive(Default)]
pub struct State {
    pub list: Option<Vec<BackupInfo>>,
    pub busy: bool,
    pub confirm: Option<String>,
}

pub fn size_text(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{} KB", (bytes / 1024).max(1))
    }
}

impl State {
    pub fn load(&mut self, env: &Env) -> Task<Msg> {
        let api = env.api.clone();
        Task::perform(async move { api.get::<Vec<BackupInfo>>("/backups").await }, Msg::Loaded)
    }

    pub fn update(&mut self, msg: Msg, env: &Env, fx: &mut Vec<Effect>) -> Task<Msg> {
        let api = env.api.clone();
        match msg {
            Msg::Loaded(Ok(l)) => self.list = Some(l),
            Msg::Loaded(Err(f)) => fail(&f, fx),
            Msg::Create => {
                self.busy = true;
                return Task::perform(async move { api.post_empty::<BackupInfo>("/backups").await }, Msg::Created);
            }
            Msg::Created(Ok(_)) => {
                self.busy = false;
                done("Backup created.", fx);
                return self.load(env);
            }
            Msg::Created(Err(f)) => {
                self.busy = false;
                fail(&f, fx);
            }
            Msg::Download(name) => {
                return Task::perform(
                    async move {
                        let raw = api.get_raw(&format!("/backups/{name}/download")).await?;
                        let n = file_name(&raw, &name);
                        browser::download(&n, "application/octet-stream", &raw.bytes).map_err(|m| Failure {
                            status: 0,
                            code: "download".into(),
                            message: m,
                            errors: vec![],
                            current_version: None,
                        })?;
                        Ok(n)
                    },
                    Msg::Downloaded,
                );
            }
            Msg::Downloaded(Ok(n)) => done(format!("Downloaded {n}."), fx),
            Msg::Downloaded(Err(f)) => fail(&f, fx),
            Msg::AskRestore(n) => self.confirm = Some(n),
            Msg::CancelRestore => self.confirm = None,
            Msg::ConfirmRestore => {
                let Some(name) = self.confirm.take() else { return Task::none() };
                self.busy = true;
                return Task::perform(
                    async move {
                        api.post::<_, BackupInfo>(&format!("/backups/{name}/restore"), &Confirm { confirm: true }, crate::services::api::Opts::default()).await
                    },
                    Msg::Restored,
                );
            }
            Msg::Restored(Ok(_)) => {
                self.busy = false;
                // everyone is signed out after a restore
                fx.push(Effect::SessionExpired);
            }
            Msg::Restored(Err(f)) => {
                self.busy = false;
                fail(&f, fx);
            }
        }
        Task::none()
    }

    pub fn view<'a>(&'a self, ctx: &Ctx) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let body: Element<'a, Msg> = match &self.list {
            None => spinner(ctx, "Loading backups…"),
            Some(l) if l.is_empty() => {
                empty_state(ctx, IconName::Backups, "No backups yet", "A backup is made automatically every day, or make one now.", None)
            }
            Some(l) => {
                let mut col = column![].spacing(Space::M.px(scale));
                for b in l {
                    let name: &'static str = Box::leak(b.name.clone().into_boxed_str());
                    col = col.push(
                        row![
                            column![
                                styled(crate::services::browser::format_local(&b.created_at), TextStyle::Label, scale).color(color::TEXT),
                                styled(format!("{} · {} · schema {}", b.name, size_text(b.size_bytes), b.schema_version), TextStyle::Small, scale)
                                    .color(color::TEXT_MUTED)
                            ]
                            .width(Length::Fill),
                            Button::secondary("Download").icon(IconName::Download).on_press(Msg::Download(b.name.clone())).view(ctx),
                            Button::secondary("Restore").icon(IconName::Reset).on_press(Msg::AskRestore(name.to_string())).view(ctx),
                        ]
                        .spacing(Space::S.px(scale))
                        .align_y(Alignment::Center),
                    );
                }
                col.into()
            }
        };
        column![
            section_header(
                ctx,
                "Backups",
                Some("Daily automatic backups are kept; the newest seven stay."),
                Some(Button::primary("Make a backup now").icon(IconName::Plus).loading(self.busy).on_press(Msg::Create).view(ctx))
            ),
            alert(ctx, Tone::Warning, "Backups are not encrypted. Keep downloaded copies somewhere safe."),
            card(ctx, body),
        ]
        .spacing(Space::L.px(scale))
        .into()
    }

    pub fn overlay<'a>(&'a self, ctx: &Ctx) -> Option<Overlay<'a, Msg>> {
        let name = self.confirm.clone()?;
        let ctx = *ctx;
        Some(Overlay::new(Placement::Center, Msg::CancelRestore, move || {
            dialog(
                &ctx,
                "Restore this backup?",
                styled(
                    format!("All current data is replaced by {name}. A safety backup of the current state is made first, and everyone is signed out."),
                    TextStyle::Body,
                    ctx.scale,
                )
                .color(color::TEXT),
                vec![Button::secondary("Cancel").on_press(Msg::CancelRestore).view(&ctx), Button::danger("Restore").on_press(Msg::ConfirmRestore).view(&ctx)],
            )
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_naturally() {
        assert_eq!(size_text(10), "1 KB");
        assert_eq!(size_text(204_800), "200 KB");
        assert_eq!(size_text(5_242_880), "5.0 MB");
    }
}
