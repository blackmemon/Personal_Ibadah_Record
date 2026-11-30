//! My profile: who you are, two-step verification (authenticator app + recovery codes) and
//! changing your password.

use iced::widget::{column, row};
use iced::{Alignment, Task};
use shared::auth::{MeView, PasswordChange, RecoveryCodes, TotpConfirm, TotpDisable, TotpEnrolment};

use super::{done, fail, Effect, Env};
use crate::components::alert::alert;
use crate::components::avatar::avatar;
use crate::components::badge::{badge, Tone};
use crate::components::button::Button;
use crate::components::card::card;
use crate::components::input::TextField;
use crate::components::label::field;
use crate::components::section_header::section_header;
use crate::components::spinner::spinner;
use crate::components::{Ctx, Element};
use crate::services::api::{ApiResult, Failure};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, Size, TextStyle};

#[derive(Debug, Clone)]
pub enum Msg {
    Loaded(ApiResult<MeView>),
    CurrentPassword(String),
    NewPassword(String),
    ConfirmPassword(String),
    ChangePassword,
    PasswordChanged(ApiResult<()>),
    StartTotp,
    TotpStarted(ApiResult<TotpEnrolment>),
    Code(String),
    ConfirmTotp,
    TotpConfirmed(ApiResult<RecoveryCodes>),
    DisablePassword(String),
    DisableTotp,
    TotpDisabled(ApiResult<()>),
    NewCodes,
    CodesMade(ApiResult<RecoveryCodes>),
    DismissCodes,
}

#[derive(Default)]
pub struct State {
    pub me: Option<MeView>,
    pub current: String,
    pub new: String,
    pub confirm: String,
    pub password_failure: Option<Failure>,
    pub enrolment: Option<TotpEnrolment>,
    pub code: String,
    pub totp_failure: Option<Failure>,
    pub disable_password: String,
    pub codes: Option<Vec<String>>,
    pub busy: bool,
}

impl State {
    pub fn load(&mut self, env: &Env) -> Task<Msg> {
        let api = env.api.clone();
        Task::perform(async move { api.get::<MeView>("/me").await }, Msg::Loaded)
    }

    pub fn update(&mut self, msg: Msg, env: &Env, fx: &mut Vec<Effect>) -> Task<Msg> {
        let api = env.api.clone();
        match msg {
            Msg::Loaded(Ok(m)) => self.me = Some(m),
            Msg::Loaded(Err(f)) => fail(&f, fx),
            Msg::CurrentPassword(t) => self.current = t,
            Msg::NewPassword(t) => self.new = t,
            Msg::ConfirmPassword(t) => self.confirm = t,
            Msg::ChangePassword => {
                if self.new != self.confirm {
                    self.password_failure = Some(Failure {
                        status: 422,
                        code: "validation_failed".into(),
                        message: "The two new passwords are not the same.".into(),
                        errors: vec![shared::errors::FieldError {
                            field: "confirm".into(),
                            code: "mismatch".into(),
                            message: "The two new passwords are not the same.".into(),
                        }],
                        current_version: None,
                    });
                    return Task::none();
                }
                self.busy = true;
                self.password_failure = None;
                let body = PasswordChange { current_password: self.current.clone(), new_password: self.new.clone() };
                return Task::perform(async move { api.post_unit("/me/password", &body).await }, Msg::PasswordChanged);
            }
            Msg::PasswordChanged(Ok(())) => {
                self.busy = false;
                self.current.clear();
                self.new.clear();
                self.confirm.clear();
                done("Password changed. Your other devices were signed out.", fx);
            }
            Msg::PasswordChanged(Err(f)) => {
                self.busy = false;
                if f.is_session_expired() {
                    fx.push(Effect::SessionExpired);
                }
                self.password_failure = Some(f);
            }
            Msg::StartTotp => {
                self.busy = true;
                return Task::perform(async move { api.post_empty::<TotpEnrolment>("/me/mfa/totp").await }, Msg::TotpStarted);
            }
            Msg::TotpStarted(Ok(e)) => {
                self.busy = false;
                self.enrolment = Some(e);
            }
            Msg::TotpStarted(Err(f)) => {
                self.busy = false;
                fail(&f, fx);
            }
            Msg::Code(t) => self.code = t,
            Msg::ConfirmTotp => {
                self.busy = true;
                self.totp_failure = None;
                let body = TotpConfirm { code: self.code.clone() };
                return Task::perform(
                    async move { api.post::<_, RecoveryCodes>("/me/mfa/totp/confirm", &body, crate::services::api::Opts::default()).await },
                    Msg::TotpConfirmed,
                );
            }
            Msg::TotpConfirmed(Ok(c)) => {
                self.busy = false;
                self.enrolment = None;
                self.code.clear();
                self.codes = Some(c.codes);
                if let Some(m) = &mut self.me {
                    m.user.mfa_enabled = true;
                    m.unused_recovery_codes = 10;
                }
                done("Two-step verification is on.", fx);
            }
            Msg::TotpConfirmed(Err(f)) => {
                self.busy = false;
                self.totp_failure = Some(f);
            }
            Msg::DisablePassword(t) => self.disable_password = t,
            Msg::DisableTotp => {
                self.busy = true;
                self.totp_failure = None;
                let body = TotpDisable { current_password: self.disable_password.clone() };
                return Task::perform(async move { api.post_unit("/me/mfa/totp/disable", &body).await }, Msg::TotpDisabled);
            }
            Msg::TotpDisabled(Ok(())) => {
                self.busy = false;
                self.disable_password.clear();
                if let Some(m) = &mut self.me {
                    m.user.mfa_enabled = false;
                    m.unused_recovery_codes = 0;
                }
                done("Two-step verification is off.", fx);
            }
            Msg::TotpDisabled(Err(f)) => {
                self.busy = false;
                self.totp_failure = Some(f);
            }
            Msg::NewCodes => {
                self.busy = true;
                return Task::perform(async move { api.post_empty::<RecoveryCodes>("/me/recovery-codes").await }, Msg::CodesMade);
            }
            Msg::CodesMade(Ok(c)) => {
                self.busy = false;
                self.codes = Some(c.codes);
                if let Some(m) = &mut self.me {
                    m.unused_recovery_codes = 10;
                }
            }
            Msg::CodesMade(Err(f)) => {
                self.busy = false;
                fail(&f, fx);
            }
            Msg::DismissCodes => self.codes = None,
        }
        Task::none()
    }

    pub fn view<'a>(&'a self, ctx: &Ctx, _env: &Env) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let Some(me) = &self.me else { return spinner(ctx, "Loading your profile…") };
        let identity = card(
            ctx,
            row![
                avatar(ctx, &me.user.initials(), Size::AvatarLarge),
                column![
                    styled(me.user.username.clone(), TextStyle::H2, scale).color(color::TEXT),
                    row![
                        badge(ctx, me.user.role.label(), Tone::Info),
                        badge(
                            ctx,
                            if me.user.mfa_enabled { "Two-step on" } else { "Two-step off" },
                            if me.user.mfa_enabled { Tone::Success } else { Tone::Warning }
                        )
                    ]
                    .spacing(Space::S.px(scale)),
                ]
                .spacing(Space::S.px(scale)),
            ]
            .spacing(Space::M.px(scale))
            .align_y(Alignment::Center),
        );

        let mut two = column![styled("Two-step verification", TextStyle::H3, scale).color(color::TEXT)].spacing(Space::M.px(scale));
        if let Some(codes) = &self.codes {
            let mut list =
                column![alert(ctx, Tone::Warning, "Save these recovery codes now. Each works once, and they are not shown again.")].spacing(Space::S.px(scale));
            for c in codes {
                list = list.push(styled(c.clone(), TextStyle::H3, scale).color(color::EMERALD));
            }
            list = list.push(Button::primary("I have saved them").on_press(Msg::DismissCodes).view(ctx));
            two = two.push(list);
        } else if me.user.mfa_enabled {
            two = two.push(styled(format!("On. {} unused recovery codes left.", me.unused_recovery_codes), TextStyle::Body, scale).color(color::TEXT));
            two = two.push(Button::secondary("Make new recovery codes").icon(IconName::Refresh).loading(self.busy).on_press(Msg::NewCodes).view(ctx));
            two = two.push(
                field(
                    "Password to turn it off",
                    TextField::new("mfa-off-pw", "Current password", &self.disable_password).secure().on_input(Msg::DisablePassword).view(ctx),
                )
                .error(self.totp_failure.as_ref().and_then(|f| f.field("current_password")))
                .view(ctx),
            );
            two = two.push(Button::danger("Turn off two-step verification").on_press_if(!self.disable_password.is_empty(), Msg::DisableTotp).view(ctx));
        } else if let Some(e) = &self.enrolment {
            two = two.push(styled("1. In an authenticator app, add an account by entering this key by hand:", TextStyle::Body, scale).color(color::TEXT));
            two = two.push(styled(e.secret.clone(), TextStyle::H3, scale).color(color::EMERALD));
            two = two
                .push(styled(format!("Or open this link on the device that has the app: {}", e.otpauth_url), TextStyle::Small, scale).color(color::TEXT_MUTED));
            two = two.push(
                field(
                    "2. The 6-digit code the app shows",
                    TextField::new("mfa-code", "123456", &self.code).on_input(Msg::Code).on_submit(Msg::ConfirmTotp).view(ctx),
                )
                .error(self.totp_failure.as_ref().map(|f| f.field("code").unwrap_or_else(|| f.message.clone())))
                .view(ctx),
            );
            two = two.push(Button::primary("Turn on").loading(self.busy).on_press(Msg::ConfirmTotp).view(ctx));
        } else {
            two = two.push(styled("Adds a second step when you sign in: a code from an authenticator app.", TextStyle::Body, scale).color(color::TEXT_MUTED));
            two = two.push(Button::primary("Set up two-step verification").icon(IconName::Shield).loading(self.busy).on_press(Msg::StartTotp).view(ctx));
        }

        let err = |n: &str| self.password_failure.as_ref().and_then(|f| f.field(n));
        let pw = column![
            styled("Change password", TextStyle::H3, scale).color(color::TEXT),
            field("Current password", TextField::new("pw-current", "", &self.current).secure().on_input(Msg::CurrentPassword).view(ctx))
                .required()
                .error(err("current_password"))
                .view(ctx),
            field("New password", TextField::new("pw-new", "", &self.new).secure().on_input(Msg::NewPassword).view(ctx))
                .required()
                .help("At least 10 characters.")
                .error(err("password").or_else(|| err("new_password")))
                .view(ctx),
            field(
                "Confirm new password",
                TextField::new("pw-confirm", "", &self.confirm).secure().on_input(Msg::ConfirmPassword).on_submit(Msg::ChangePassword).view(ctx)
            )
            .required()
            .error(err("confirm"))
            .view(ctx),
            Button::primary("Save password").icon(IconName::Key).loading(self.busy).on_press(Msg::ChangePassword).view(ctx),
        ]
        .spacing(Space::M.px(scale));
        column![section_header(ctx, "My profile", None, None), identity, card(ctx, two), card(ctx, pw)].spacing(Space::L.px(scale)).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_parts() -> (crate::services::api::Api, shared::modules::settings::Settings, shared::session::SessionInfo) {
        let s = serde_json::from_value(serde_json::json!({"user": {"id":1,"username":"a","role":"member","active":true,"mfa_enabled":false,"created_at":"t","last_login_at":null,"row_version":1},"csrf_token":"c","permissions":[],"idle_timeout_secs":1200,"idle_expires_at":"t","hard_expires_at":"t"})).unwrap();
        (crate::services::api::Api::new("http://x".into()), Default::default(), s)
    }

    #[test]
    fn a_mismatching_confirmation_is_caught_before_asking_the_server() {
        let (api, settings, session) = env_parts();
        let env = Env { api: &api, session: &session, settings: &settings, today: chrono::NaiveDate::from_ymd_opt(2026, 11, 28).unwrap() };
        let mut s = State { new: "abcdefghijk".into(), confirm: "different".into(), ..State::default() };
        let mut fx = vec![];
        let _ = s.update(Msg::ChangePassword, &env, &mut fx);
        assert!(!s.busy);
        assert_eq!(s.password_failure.unwrap().field("confirm").as_deref(), Some("The two new passwords are not the same."));
    }

    #[test]
    fn recovery_codes_are_shown_once_and_forgotten() {
        let (api, settings, session) = env_parts();
        let env = Env { api: &api, session: &session, settings: &settings, today: chrono::NaiveDate::from_ymd_opt(2026, 11, 28).unwrap() };
        let mut s = State::default();
        let mut fx = vec![];
        let _ = s.update(Msg::TotpConfirmed(Ok(RecoveryCodes { codes: vec!["aaaa-bbbb".into()] })), &env, &mut fx);
        assert_eq!(s.codes.as_ref().map(|c| c.len()), Some(1));
        let _ = s.update(Msg::DismissCodes, &env, &mut fx);
        assert!(s.codes.is_none());
    }
}
