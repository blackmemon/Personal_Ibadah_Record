//! Import and export: strict CSV import with a preview and an all-or-nothing commit, downloads of
//! your data, and deleting all of your own records.

use iced::widget::{column, row};
use iced::{Alignment, Task};
use shared::modules::imports::{ImportMode, ImportPreview, ImportResult, PreviewStatus};
use shared::modules::users::Confirm;
use shared::query::QueryRequest;

use super::{done, fail, Effect, Env};
use crate::components::alert::alert;
use crate::components::badge::{badge, Tone};
use crate::components::button::Button;
use crate::components::card::card;
use crate::components::dialog::dialog;
use crate::components::label::field;
use crate::components::section_header::section_header;
use crate::components::select::select;
use crate::components::{Ctx, Element};
use crate::layouts::overlay_host::{Overlay, Placement};
use crate::services::api::{file_name, ApiResult, Failure};
use crate::services::browser;
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};
use crate::universal_query::export;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Prayers,
    Sadaqah,
}

impl Kind {
    fn module(self) -> &'static str {
        match self {
            Kind::Prayers => "prayers",
            Kind::Sadaqah => "sadaqah",
        }
    }
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", if *self == Kind::Prayers { "Daily records" } else { "Sadaqah plan" })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode(pub ImportMode);

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", if self.0 == ImportMode::Insert { "Add new rows only" } else { "Add and replace existing rows" })
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Kind(Kind),
    Mode(Mode),
    Choose,
    Picked(Result<Option<(String, Vec<u8>)>, String>),
    Preview(ApiResult<ImportPreview>),
    Commit,
    Committed(ApiResult<ImportResult>),
    Template,
    Export(Kind),
    Summary,
    Downloaded(ApiResult<String>),
    Queued(ApiResult<export::Outcome>),
    AskClear,
    CancelClear,
    ConfirmClear,
    Cleared(ApiResult<()>),
}

pub struct State {
    pub kind: Kind,
    pub mode: ImportMode,
    pub file: Option<(String, Vec<u8>)>,
    pub preview: Option<ImportPreview>,
    pub busy: bool,
    pub confirm_clear: bool,
    pub failure: Option<Failure>,
}

impl Default for State {
    fn default() -> Self {
        Self { kind: Kind::Prayers, mode: ImportMode::Insert, file: None, preview: None, busy: false, confirm_clear: false, failure: None }
    }
}

impl State {
    fn run_preview(&mut self, env: &Env) -> Task<Msg> {
        let Some((_, bytes)) = self.file.clone() else { return Task::none() };
        self.busy = true;
        let (api, module, mode) = (env.api.clone(), self.kind.module(), self.mode.as_str());
        Task::perform(
            async move { api.post_csv::<ImportPreview>(&format!("/imports/{module}"), bytes, &format!("dry_run=true&mode={mode}")).await },
            Msg::Preview,
        )
    }

    pub fn update(&mut self, msg: Msg, env: &Env, fx: &mut Vec<Effect>) -> Task<Msg> {
        match msg {
            Msg::Kind(k) => {
                self.kind = k;
                self.file = None;
                self.preview = None;
                Task::none()
            }
            Msg::Mode(m) => {
                self.mode = m.0;
                self.run_preview(env)
            }
            Msg::Choose => Task::perform(browser::pick_csv(), Msg::Picked),
            Msg::Picked(Ok(Some(f))) => {
                self.file = Some(f);
                self.run_preview(env)
            }
            Msg::Picked(Ok(None)) => Task::none(),
            Msg::Picked(Err(m)) => {
                fx.push(Effect::Toast(Tone::Error, m));
                Task::none()
            }
            Msg::Preview(Ok(p)) => {
                self.busy = false;
                self.failure = None;
                self.preview = Some(p);
                Task::none()
            }
            Msg::Preview(Err(f)) => {
                self.busy = false;
                fail(&f, fx);
                self.failure = Some(f);
                Task::none()
            }
            Msg::Commit => {
                let Some((_, bytes)) = self.file.clone() else { return Task::none() };
                self.busy = true;
                let (api, module, mode) = (env.api.clone(), self.kind.module(), self.mode.as_str());
                Task::perform(async move { api.post_csv::<ImportResult>(&format!("/imports/{module}"), bytes, &format!("mode={mode}")).await }, Msg::Committed)
            }
            Msg::Committed(Ok(r)) => {
                self.busy = false;
                self.file = None;
                self.preview = None;
                done(format!("Imported: {} added, {} replaced.", r.inserted, r.replaced), fx);
                Task::none()
            }
            Msg::Committed(Err(f)) => {
                self.busy = false;
                fail(&f, fx);
                self.failure = Some(f);
                Task::none()
            }
            Msg::Template => {
                let (api, module) = (env.api.clone(), self.kind.module());
                Task::perform(
                    async move {
                        let raw = api.get_raw(&format!("/imports/{module}/template")).await?;
                        let name = file_name(&raw, "template.csv");
                        browser::download(&name, "text/csv", &raw.bytes).map_err(|m| Failure {
                            status: 0,
                            code: "download".into(),
                            message: m,
                            errors: vec![],
                            current_version: None,
                        })?;
                        Ok(name)
                    },
                    Msg::Downloaded,
                )
            }
            Msg::Export(k) => {
                let api = env.api.clone();
                Task::perform(export::request(api, k.module(), QueryRequest::default()), Msg::Queued)
            }
            Msg::Summary => {
                let api = env.api.clone();
                Task::perform(
                    async move {
                        let raw = api.get_raw("/reports/summary.csv").await?;
                        let name = file_name(&raw, "summary.csv");
                        browser::download(&name, "text/csv", &raw.bytes).map_err(|m| Failure {
                            status: 0,
                            code: "download".into(),
                            message: m,
                            errors: vec![],
                            current_version: None,
                        })?;
                        Ok(name)
                    },
                    Msg::Downloaded,
                )
            }
            Msg::Downloaded(Ok(n)) => {
                done(format!("Downloaded {n}."), fx);
                Task::none()
            }
            Msg::Downloaded(Err(f)) => {
                fail(&f, fx);
                Task::none()
            }
            Msg::Queued(Ok(export::Outcome::Downloaded(n))) => {
                done(format!("Downloaded {n}."), fx);
                Task::none()
            }
            Msg::Queued(Ok(export::Outcome::Queued(job))) => {
                fx.push(Effect::Toast(Tone::Info, "The export is large, so it runs in the background. It will download when ready.".into()));
                Task::perform(export::finish_job(env.api.clone(), job), Msg::Downloaded)
            }
            Msg::Queued(Err(f)) => {
                fail(&f, fx);
                Task::none()
            }
            Msg::AskClear => {
                self.confirm_clear = true;
                Task::none()
            }
            Msg::CancelClear => {
                self.confirm_clear = false;
                Task::none()
            }
            Msg::ConfirmClear => {
                self.confirm_clear = false;
                let api = env.api.clone();
                Task::perform(async move { api.post_unit("/me/data/clear", &Confirm { confirm: true }).await }, Msg::Cleared)
            }
            Msg::Cleared(Ok(())) => {
                done("All of your records were deleted.", fx);
                Task::none()
            }
            Msg::Cleared(Err(f)) => {
                fail(&f, fx);
                Task::none()
            }
        }
    }

    pub fn view<'a>(&'a self, ctx: &Ctx, _env: &Env) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let mut import = column![
            styled("Import a CSV file", TextStyle::H3, scale).color(color::TEXT),
            styled("The file must use the exact columns of the template. If any row has a problem, nothing is imported.", TextStyle::Body, scale)
                .color(color::TEXT_MUTED),
            row![
                column![field("What to import", select(ctx, vec![Kind::Prayers, Kind::Sadaqah], Some(self.kind), Msg::Kind)).view(ctx)]
                    .width(iced::Length::FillPortion(1)),
                column![
                    field("Existing rows", select(ctx, vec![Mode(ImportMode::Insert), Mode(ImportMode::Replace)], Some(Mode(self.mode)), Msg::Mode)).view(ctx)
                ]
                .width(iced::Length::FillPortion(1)),
            ]
            .spacing(Space::M.px(scale)),
            row![
                Button::secondary("Download template").icon(IconName::Download).on_press(Msg::Template).view(ctx),
                Button::primary("Choose CSV file").icon(IconName::Upload).loading(self.busy).on_press(Msg::Choose).view(ctx)
            ]
            .spacing(Space::S.px(scale))
            .wrap(),
        ]
        .spacing(Space::M.px(scale));
        if let Some((name, _)) = &self.file {
            import = import.push(styled(format!("File: {name}"), TextStyle::Label, scale).color(color::TEXT));
        }
        if let Some(f) = &self.failure {
            import = import.push(alert(ctx, Tone::Error, f.message.clone()));
        }
        if let Some(p) = &self.preview {
            import = import.push(self.preview_view(ctx, p));
        }
        let exports = column![
            styled("Download your data", TextStyle::H3, scale).color(color::TEXT),
            styled("CSV files you can open in a spreadsheet or import again.", TextStyle::Body, scale).color(color::TEXT_MUTED),
            row![
                Button::secondary("Daily records").icon(IconName::Download).on_press(Msg::Export(Kind::Prayers)).view(ctx),
                Button::secondary("Sadaqah plan").icon(IconName::Download).on_press(Msg::Export(Kind::Sadaqah)).view(ctx),
                Button::secondary("Summary report").icon(IconName::Download).on_press(Msg::Summary).view(ctx),
            ]
            .spacing(Space::S.px(scale))
            .wrap(),
        ]
        .spacing(Space::M.px(scale));
        let danger = column![
            styled("Delete my records", TextStyle::H3, scale).color(color::DANGER),
            styled("Removes all of your daily records and sadaqah months. Your account and settings stay. Download a copy first.", TextStyle::Body, scale)
                .color(color::TEXT_MUTED),
            Button::danger("Delete all my records").icon(IconName::Trash).on_press(Msg::AskClear).view(ctx),
        ]
        .spacing(Space::M.px(scale));
        column![section_header(ctx, "Import and export", Some("Move your data in and out."), None), card(ctx, import), card(ctx, exports), card(ctx, danger)]
            .spacing(Space::L.px(scale))
            .into()
    }

    fn preview_view<'a>(&'a self, ctx: &Ctx, p: &'a ImportPreview) -> Element<'a, Msg> {
        let scale = ctx.scale;
        if let Some(e) = &p.file_error {
            return alert(ctx, Tone::Error, e.clone());
        }
        let mut col = column![row![
            badge(ctx, &format!("{} rows", p.total_rows), Tone::Neutral),
            badge(ctx, &format!("{} new", p.new_rows), Tone::Success),
            badge(ctx, &format!("{} to replace", p.replace_rows), Tone::Warning),
            badge(ctx, &format!("{} with problems", p.error_rows), if p.error_rows > 0 { Tone::Error } else { Tone::Neutral }),
        ]
        .spacing(Space::S.px(scale))]
        .spacing(Space::S.px(scale));
        for r in p.rows.iter().filter(|r| r.status == PreviewStatus::Error).take(10) {
            col = col.push(alert(ctx, Tone::Error, format!("Line {}: {}", r.line, r.message.clone().unwrap_or_default())));
        }
        col.push(
            row![Button::primary("Import now").icon(IconName::Check).loading(self.busy).on_press_if(p.can_commit, Msg::Commit).view(ctx)]
                .align_y(Alignment::Center),
        )
        .into()
    }

    pub fn overlay<'a>(&'a self, ctx: &Ctx) -> Option<Overlay<'a, Msg>> {
        if !self.confirm_clear {
            return None;
        }
        let ctx = *ctx;
        Some(Overlay::new(Placement::Center, Msg::CancelClear, move || {
            dialog(
                &ctx,
                "Delete all your records?",
                styled("Every daily record and sadaqah month of yours will be removed. This cannot be undone.", TextStyle::Body, ctx.scale).color(color::TEXT),
                vec![
                    Button::secondary("Keep them").on_press(Msg::CancelClear).view(&ctx),
                    Button::danger("Delete everything").on_press(Msg::ConfirmClear).view(&ctx),
                ],
            )
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_read_in_plain_words() {
        assert_eq!(Kind::Prayers.to_string(), "Daily records");
        assert_eq!(Mode(ImportMode::Replace).to_string(), "Add and replace existing rows");
        assert_eq!((Kind::Prayers.module(), Kind::Sadaqah.module()), ("prayers", "sadaqah"));
    }

    #[test]
    fn switching_what_to_import_forgets_the_old_file() {
        let api = crate::services::api::Api::new("http://x".into());
        let settings = shared::modules::settings::Settings::default();
        let session: shared::session::SessionInfo = serde_json::from_value(serde_json::json!({"user": {"id":1,"username":"a","role":"member","active":true,"mfa_enabled":false,"created_at":"t","last_login_at":null,"row_version":1},"csrf_token":"c","permissions":[],"idle_timeout_secs":1200,"idle_expires_at":"t","hard_expires_at":"t"})).unwrap();
        let env = Env { api: &api, session: &session, settings: &settings, today: chrono::NaiveDate::from_ymd_opt(2026, 11, 28).unwrap() };
        let mut s = State { file: Some(("a.csv".into(), vec![1])), ..State::default() };
        let mut fx = vec![];
        let _ = s.update(Msg::Kind(Kind::Sadaqah), &env, &mut fx);
        assert!(s.file.is_none() && s.preview.is_none());
        let _ = s.update(Msg::AskClear, &env, &mut fx);
        assert!(s.confirm_clear);
        let _ = s.update(Msg::CancelClear, &env, &mut fx);
        assert!(!s.confirm_clear);
    }
}
