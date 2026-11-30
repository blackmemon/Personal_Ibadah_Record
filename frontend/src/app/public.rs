//! The public bundle: sign-in, first-run set-up, the second sign-in step and the legal pages.
//! After a successful sign-in the page is reloaded, so the server hands out the signed-in bundle.

use iced::widget::column;
use iced::{Subscription, Task};
use shared::auth::{CsrfToken, LoginOutcome, LoginRequest, MfaVerify, SetupRequest};
use shared::session::SessionInfo;

use super::focus::{self, FocusState, Outcome};
use super::{Input, TabProbe};
use crate::components::alert::alert;
use crate::components::badge::Tone;
use crate::components::button::Button;
use crate::components::card::card;
use crate::components::input::TextField;
use crate::components::label::field;
use crate::components::spinner::spinner;
use crate::components::{Ctx, Element};
use crate::layouts::public_layout::{footer_row, public_layout};
use crate::modules::legal::Page;
use crate::services::api::{Api, ApiResult, Failure, Opts};
use crate::services::browser;
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, Scale, TextStyle};

#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    Loading,
    SignIn,
    SetUp,
    SecondStep,
    Legal(Page),
}

#[derive(Debug, Clone)]
pub enum Message {
    Csrf(ApiResult<CsrfToken>),
    Username(String),
    Password(String),
    Confirm(String),
    Code(String),
    Submit,
    LoggedIn(ApiResult<LoginOutcome>),
    SetUpDone(ApiResult<LoginOutcome>),
    Verified(ApiResult<SessionInfo>),
    Show(Screen),
    Input(Input),
    Retry,
    Focused,
    Probe(&'static str, bool),
}

pub struct App {
    pub screen: Screen,
    pub api: Api,
    pub needs_setup: bool,
    pub username: String,
    pub password: String,
    pub confirm: String,
    pub code: String,
    pub busy: bool,
    pub failure: Option<Failure>,
    pub scale: Scale,
    pub width: f32,
    pub reduced_motion: bool,
    pub focus: FocusState,
    probe: Option<TabProbe>,
}

impl App {
    pub fn start() -> (App, Task<Message>) {
        let api = Api::new(browser::origin());
        let screen = Page::from_path(&browser::path()).map(Screen::Legal).unwrap_or(Screen::Loading);
        let app = App {
            screen,
            api: api.clone(),
            needs_setup: false,
            username: String::new(),
            password: String::new(),
            confirm: String::new(),
            code: String::new(),
            busy: false,
            failure: None,
            scale: Scale::default(),
            width: browser::window_width(),
            reduced_motion: browser::prefers_reduced_motion(),
            focus: FocusState::default(),
            probe: None,
        };
        let task = Task::perform(async move { api.get::<CsrfToken>("/auth/csrf").await }, Message::Csrf);
        (app, task)
    }

    fn ctx(&self) -> Ctx {
        Ctx::new(self.scale, self.reduced_motion, self.focus.current, self.width)
    }

    fn go(&mut self, screen: Screen) {
        if let Screen::Legal(p) = &screen {
            browser::push_path(p.path());
        } else if matches!(self.screen, Screen::Legal(_)) {
            browser::push_path("/");
        }
        self.failure = None;
        self.screen = screen;
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Csrf(Ok(t)) => {
                self.api = self.api.with_csrf(&t.csrf_token);
                self.needs_setup = t.needs_setup;
                if self.screen == Screen::Loading {
                    self.screen = if t.needs_setup { Screen::SetUp } else { Screen::SignIn };
                }
                self.focus_first_field()
            }
            Message::Csrf(Err(f)) => {
                self.failure = Some(f);
                if self.screen == Screen::Loading {
                    self.screen = Screen::SignIn;
                }
                Task::none()
            }
            Message::Username(t) => {
                self.username = t;
                Task::none()
            }
            Message::Password(t) => {
                self.password = t;
                Task::none()
            }
            Message::Confirm(t) => {
                self.confirm = t;
                Task::none()
            }
            Message::Code(t) => {
                self.code = t;
                Task::none()
            }
            Message::Submit => self.submit(),
            Message::LoggedIn(r) | Message::SetUpDone(r) => {
                self.busy = false;
                match r {
                    Ok(LoginOutcome::Done { .. }) => {
                        // a full page load: the server now sees the session and serves the app bundle
                        browser::navigate("/");
                        Task::none()
                    }
                    Ok(LoginOutcome::MfaRequired { csrf_token }) => {
                        self.api = self.api.with_csrf(&csrf_token);
                        self.password.clear();
                        self.screen = Screen::SecondStep;
                        self.focus_first_field()
                    }
                    Err(f) => {
                        self.failure = Some(f);
                        self.password.clear();
                        // a fresh form token for the next try
                        let api = self.api.clone();
                        Task::perform(async move { api.get::<CsrfToken>("/auth/csrf").await }, Message::Csrf)
                    }
                }
            }
            Message::Verified(r) => {
                self.busy = false;
                match r {
                    Ok(_) => browser::navigate("/"),
                    Err(f) => self.failure = Some(f),
                }
                Task::none()
            }
            Message::Show(s) => {
                self.go(s);
                Task::none()
            }
            Message::Focused => Task::none(),
            Message::Probe(w, b) => match self.probe.as_mut().and_then(|p| p.answer(w, b)) {
                Some((found, shift)) => {
                    self.probe = None;
                    if self.focus.current.is_none() {
                        self.focus.current = found;
                    }
                    self.key(focus::Key::Tab { shift })
                }
                None => Task::none(),
            },
            Message::Retry => {
                self.screen = Screen::Loading;
                self.failure = None;
                let api = self.api.clone();
                Task::perform(async move { api.get::<CsrfToken>("/auth/csrf").await }, Message::Csrf)
            }
            Message::Input(i) => self.input(i),
        }
    }

    /// Put the cursor in the first field of the form on screen (and give the canvas keyboard focus).
    fn focus_first_field(&mut self) -> Task<Message> {
        // the cursor is moved by an Iced operation, so whatever the focus module remembered is out of date
        self.focus.clear();
        let field = match self.screen {
            Screen::SignIn => Some("login-user"),
            Screen::SetUp => Some("setup-user"),
            Screen::SecondStep => Some("mfa-code"),
            _ => None,
        };
        let canvas = Task::perform(
            async {
                browser::sleep(300).await;
                browser::focus_canvas()
            },
            |_| Message::Focused,
        );
        match field {
            Some(id) => Task::batch([canvas, iced::widget::operation::focus(iced::widget::Id::new(id))]),
            None => canvas,
        }
    }

    fn submit(&mut self) -> Task<Message> {
        if self.busy {
            return Task::none();
        }
        let api = self.api.clone();
        self.failure = None;
        match self.screen {
            Screen::SignIn => {
                self.busy = true;
                let body = LoginRequest { username: self.username.clone(), password: self.password.clone() };
                Task::perform(async move { api.post::<_, LoginOutcome>("/auth/login", &body, Opts::default()).await }, Message::LoggedIn)
            }
            Screen::SetUp => {
                if self.password != self.confirm {
                    self.failure = Some(Failure {
                        status: 422,
                        code: "validation_failed".into(),
                        message: "The two passwords are not the same.".into(),
                        errors: vec![shared::errors::FieldError {
                            field: "confirm".into(),
                            code: "mismatch".into(),
                            message: "The two passwords are not the same.".into(),
                        }],
                        current_version: None,
                    });
                    return Task::none();
                }
                self.busy = true;
                let body = SetupRequest { username: self.username.clone(), password: self.password.clone() };
                Task::perform(async move { api.post::<_, LoginOutcome>("/auth/setup", &body, Opts::default()).await }, Message::SetUpDone)
            }
            Screen::SecondStep => {
                self.busy = true;
                let body = MfaVerify { code: self.code.clone() };
                Task::perform(async move { api.post::<_, SessionInfo>("/auth/mfa/verify", &body, Opts::default()).await }, Message::Verified)
            }
            _ => Task::none(),
        }
    }

    fn input(&mut self, i: Input) -> Task<Message> {
        match i {
            Input::Resized(w) => {
                self.width = w;
                Task::none()
            }
            Input::Clicked => {
                self.focus.clear();
                Task::none()
            }
            Input::Key(focus::Key::Tab { shift }) if self.focus.current.is_none() => match TabProbe::begin(shift) {
                Some((probe, widgets)) => {
                    self.probe = Some(probe);
                    Task::batch(widgets.into_iter().map(|w| iced::widget::operation::is_focused(iced::widget::Id::new(w)).map(move |b| Message::Probe(w, b))))
                }
                None => self.key(focus::Key::Tab { shift }),
            },
            Input::Key(k) => self.key(k),
        }
    }

    fn key(&mut self, k: focus::Key) -> Task<Message> {
        match self.focus.handle(k) {
            Outcome::Moved(id) => match focus::input_widget(id) {
                Some(w) => iced::widget::operation::focus(iced::widget::Id::new(w)),
                None => Task::none(),
            },
            Outcome::Activate(id) => match focus::activation::<Message>(id) {
                Some(m) => self.update(m),
                None => Task::none(),
            },
            Outcome::CloseOverlay | Outcome::Nothing => Task::none(),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        iced::event::listen_with(|e, s, _| super::input_of(e, s).map(Message::Input))
    }

    pub fn view(&self) -> Element<'_, Message> {
        focus::begin_frame();
        let ctx = self.ctx();
        let scale = ctx.scale;
        let body: Element<'_, Message> = match &self.screen {
            Screen::Loading => card(&ctx, spinner(&ctx, "Starting…")),
            Screen::SignIn => self.sign_in(&ctx),
            Screen::SetUp => self.set_up(&ctx),
            Screen::SecondStep => self.second_step(&ctx),
            Screen::Legal(p) => card(&ctx, {
                let mut col = column![styled(p.title(), TextStyle::H1, scale).color(color::TEXT)].spacing(Space::M.px(scale));
                for t in p.paragraphs() {
                    col = col.push(styled(*t, TextStyle::Body, scale).color(color::TEXT));
                }
                col.push(Button::secondary("Back").on_press(Message::Show(Screen::SignIn)).view(&ctx))
            }),
        };
        let mut links: Vec<Element<'_, Message>> = vec![];
        for p in Page::ALL {
            links.push(Button::link(p.title()).on_press(Message::Show(Screen::Legal(p))).view(&ctx));
        }
        public_layout(&ctx, body, footer_row(links, &ctx))
    }

    fn error_of(&self, name: &str) -> Option<String> {
        self.failure.as_ref().and_then(|f| f.field(name))
    }

    fn banner<'a>(&'a self, ctx: &Ctx) -> Option<Element<'a, Message>> {
        let f = self.failure.as_ref()?;
        f.errors.is_empty().then(|| alert(ctx, Tone::Error, f.message.clone()))
    }

    fn sign_in<'a>(&'a self, ctx: &Ctx) -> Element<'a, Message> {
        let scale = ctx.scale;
        let mut col = column![
            styled("Sign in", TextStyle::H1, scale).color(color::TEXT),
            field("Username", TextField::new("login-user", "", &self.username).on_input(Message::Username).on_submit(Message::Submit).view(ctx))
                .required()
                .view(ctx),
            field("Password", TextField::new("login-pw", "", &self.password).secure().on_input(Message::Password).on_submit(Message::Submit).view(ctx))
                .required()
                .view(ctx),
        ]
        .spacing(Space::M.px(scale));
        if let Some(b) = self.banner(ctx) {
            col = col.push(b);
        }
        col = col.push(Button::primary("Sign in").loading(self.busy).full_width().on_press(Message::Submit).view(ctx));
        if self.failure.as_ref().is_some_and(|f| f.code == "network") {
            col = col.push(Button::secondary("Try again").on_press(Message::Retry).view(ctx));
        }
        card(ctx, col)
    }

    fn set_up<'a>(&'a self, ctx: &Ctx) -> Element<'a, Message> {
        let scale = ctx.scale;
        let mut col = column![
            styled("Welcome", TextStyle::H1, scale).color(color::TEXT),
            styled("Create the first account. It becomes the administrator.", TextStyle::Body, scale).color(color::TEXT_MUTED),
            field("Username", TextField::new("setup-user", "", &self.username).on_input(Message::Username).view(ctx))
                .required()
                .help("Letters, numbers, dots, dashes and underscores.")
                .error(self.error_of("username"))
                .view(ctx),
            field("Password", TextField::new("setup-pw", "", &self.password).secure().on_input(Message::Password).view(ctx))
                .required()
                .help("At least 10 characters.")
                .error(self.error_of("password"))
                .view(ctx),
            field(
                "Confirm password",
                TextField::new("setup-confirm", "", &self.confirm).secure().on_input(Message::Confirm).on_submit(Message::Submit).view(ctx)
            )
            .required()
            .error(self.error_of("confirm"))
            .view(ctx),
        ]
        .spacing(Space::M.px(scale));
        if let Some(b) = self.banner(ctx) {
            col = col.push(b);
        }
        col = col.push(Button::primary("Create account").loading(self.busy).full_width().on_press(Message::Submit).view(ctx));
        card(ctx, col)
    }

    fn second_step<'a>(&'a self, ctx: &Ctx) -> Element<'a, Message> {
        let scale = ctx.scale;
        let mut col = column![
            styled("Second step", TextStyle::H1, scale).color(color::TEXT),
            styled("Enter the 6-digit code from your authenticator app, or one of your recovery codes.", TextStyle::Body, scale).color(color::TEXT_MUTED),
            field("Code", TextField::new("mfa-code", "123456", &self.code).on_input(Message::Code).on_submit(Message::Submit).view(ctx))
                .required()
                .error(self.error_of("code"))
                .view(ctx),
        ]
        .spacing(Space::M.px(scale));
        if let Some(b) = self.banner(ctx) {
            col = col.push(b);
        }
        col = col.push(Button::primary("Verify").loading(self.busy).full_width().on_press(Message::Submit).view(ctx));
        card(ctx, col)
    }
}

pub fn run() -> iced::Result {
    let mut app = iced::application(App::start, App::update, App::view)
        .title(|_: &App| "Personal Ibadah Record".to_string())
        .subscription(App::subscription)
        .theme(|_: &App| crate::theme::iced_theme())
        .default_font(crate::theme::type_scale::FONT);
    for bytes in crate::theme::font_bytes() {
        app = app.font(bytes);
    }
    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        App::start().0
    }

    #[test]
    fn the_csrf_answer_decides_between_set_up_and_sign_in() {
        let mut a = app();
        let _ = a.update(Message::Csrf(Ok(CsrfToken { csrf_token: "t".into(), needs_setup: true })));
        assert_eq!(a.screen, Screen::SetUp);
        let mut b = app();
        let _ = b.update(Message::Csrf(Ok(CsrfToken { csrf_token: "t".into(), needs_setup: false })));
        assert_eq!(b.screen, Screen::SignIn);
    }

    #[test]
    fn mismatching_set_up_passwords_never_reach_the_server() {
        let mut a = app();
        a.screen = Screen::SetUp;
        a.password = "one long password".into();
        a.confirm = "another one".into();
        let _ = a.update(Message::Submit);
        assert!(!a.busy);
        assert_eq!(a.error_of("confirm").as_deref(), Some("The two passwords are not the same."));
    }

    #[test]
    fn a_wrong_password_clears_the_field_and_keeps_the_generic_message() {
        let mut a = app();
        a.screen = Screen::SignIn;
        a.password = "secret".into();
        a.busy = true;
        let f =
            Failure { status: 401, code: "bad_credentials".into(), message: "Incorrect username or password.".into(), errors: vec![], current_version: None };
        let _ = a.update(Message::LoggedIn(Err(f)));
        assert!(a.password.is_empty() && !a.busy);
        assert_eq!(a.failure.as_ref().unwrap().message, "Incorrect username or password.");
    }

    #[test]
    fn the_second_step_takes_the_pending_sessions_csrf_token() {
        let mut a = app();
        let _ = a.update(Message::LoggedIn(Ok(LoginOutcome::MfaRequired { csrf_token: "pending".into() })));
        assert_eq!(a.screen, Screen::SecondStep);
    }

    #[test]
    fn legal_pages_are_reachable_and_the_views_build() {
        let mut a = app();
        a.screen = Screen::SignIn;
        let _ = a.update(Message::Show(Screen::Legal(Page::Privacy)));
        assert_eq!(a.screen, Screen::Legal(Page::Privacy));
        for s in [Screen::Loading, Screen::SignIn, Screen::SetUp, Screen::SecondStep, Screen::Legal(Page::Cookies)] {
            a.screen = s;
            let _ = a.view();
        }
    }
}
