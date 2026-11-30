//! The signed-in bundle: the locked page shell and every screen. Route state maps to the URL path.
//! The server is the authority for every permission; this file only decides what to show.

use iced::widget::column;
use iced::{Subscription, Task};
use shared::modules::settings::Settings;
use shared::session::SessionInfo;

use super::focus::{self, FocusId, FocusState, Outcome};
use super::{Input, TabProbe};
use crate::components::alert::alert;
use crate::components::badge::Tone;
use crate::components::button::Button;
use crate::components::empty_state::empty_state;
use crate::components::menu::{menu, MenuItem};
use crate::components::sidebar::{sidebar, Entry, NavItem};
use crate::components::spinner::spinner;
use crate::components::toast::{toasts, Toast};
use crate::components::top_bar::UserChip;
use crate::components::{Ctx, Element};
use crate::layouts::overlay_host::{host, Overlay, Placement};
use crate::layouts::shell::{shell, Shell};
use crate::modules::admin::{audit_log, backups, change_log, people, roles, security};
use crate::modules::{add_day, daily, dashboard, fail, profile, sadaqah, settings, transfer, Effect, Env};
use crate::navigation::Route;
use crate::services::api::{Api, ApiResult, Failure};
use crate::services::browser;
use crate::theme::space::{pad, Space};
use crate::theme::{styled, IconName, Scale, TextStyle};

pub const WARNING_SECS: i64 = 60;
const REFRESH_EVERY_MS: i64 = 5 * 60 * 1000;
const DEFAULT_TICK_MS: u32 = 5_000;
const COUNTDOWN_TICK_MS: u32 = 1_000;

#[derive(Debug, Clone)]
pub struct Boot {
    pub session: SessionInfo,
    pub settings: Settings,
}

#[derive(Debug, Clone)]
pub enum Message {
    Booted(Result<Boot, Failure>),
    Retry,
    Focused,
    Probe(&'static str, bool),
    Input(Input),
    Tick,
    Go(Route),
    OpenUserMenu,
    OpenNav,
    CloseMenu,
    SignOut,
    SignedOut,
    StayIn,
    Refreshed(ApiResult<SessionInfo>),
    CloseToast(u64),
    ToastExpired(u64),
    Dashboard(dashboard::Msg),
    Daily(daily::Msg),
    AddDay(add_day::Msg),
    Sadaqah(sadaqah::Msg),
    Transfer(transfer::Msg),
    Settings(settings::Msg),
    Profile(profile::Msg),
    People(people::Msg),
    Roles(roles::Msg),
    Security(security::Msg),
    ChangeLog(change_log::Msg),
    AuditLog(audit_log::Msg),
    Backups(backups::Msg),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMenu {
    None,
    User,
    Nav,
}

pub enum Phase {
    Loading,
    Failed(Failure),
    Ready(Box<Ready>),
}

pub struct App {
    pub phase: Phase,
}

pub struct Ready {
    pub api: Api,
    pub session: SessionInfo,
    pub settings: Settings,
    pub route: Route,
    pub scale: Scale,
    pub width: f32,
    pub reduced_motion: bool,
    pub focus: FocusState,
    opener: Option<FocusId>,
    was_overlay: bool,
    probe: Option<TabProbe>,
    pub menu: AppMenu,
    pub toasts: Vec<Toast>,
    next_toast: u64,
    last_activity_ms: i64,
    last_touch_ms: i64,
    activity: bool,
    pub dashboard: dashboard::State,
    pub daily: daily::State,
    pub add_day: add_day::State,
    pub sadaqah: sadaqah::State,
    pub transfer: transfer::State,
    pub settings_screen: settings::State,
    pub profile: profile::State,
    pub people: people::State,
    pub roles: roles::State,
    pub security: security::State,
    pub change_log: change_log::State,
    pub audit_log: audit_log::State,
    pub backups: backups::State,
}

fn boot(api: Api) -> Task<Message> {
    Task::perform(
        async move {
            let session: SessionInfo = api.get("/session").await?;
            let api = api.with_csrf(&session.csrf_token);
            let settings: Settings = api.get("/settings").await?;
            Ok(Boot { session, settings })
        },
        Message::Booted,
    )
}

fn tick(delay_ms: u32) -> Task<Message> {
    Task::perform(browser::sleep(delay_ms), |_| Message::Tick)
}

fn poll_delay_ms(remaining_secs: i64) -> u32 {
    if remaining_secs <= WARNING_SECS {
        COUNTDOWN_TICK_MS
    } else {
        ((remaining_secs - WARNING_SECS) * 1_000).min(i64::from(DEFAULT_TICK_MS)) as u32
    }
}

impl App {
    pub fn start() -> (App, Task<Message>) {
        let api = Api::new(browser::origin());
        (
            App { phase: Phase::Loading },
            Task::batch([
                boot(api),
                tick(DEFAULT_TICK_MS),
                Task::perform(
                    async {
                        browser::sleep(500).await;
                        browser::focus_canvas()
                    },
                    |_| Message::Focused,
                ),
            ]),
        )
    }

    pub fn subscription(&self) -> Subscription<Message> {
        iced::event::listen_with(|e, s, _| super::input_of(e, s).map(Message::Input))
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match (&mut self.phase, message) {
            (_, Message::Booted(Ok(b))) => {
                let route = Route::from_path(&browser::path());
                let mut r = Ready::new(Api::new(browser::origin()).with_csrf(&b.session.csrf_token), b.session, b.settings, route);
                let task = r.enter();
                self.phase = Phase::Ready(Box::new(r));
                task
            }
            (_, Message::Booted(Err(f))) => {
                if f.is_session_expired() || f.is_mfa_required() {
                    // not signed in: a full page load shows the public bundle
                    browser::navigate("/");
                }
                self.phase = Phase::Failed(f);
                Task::none()
            }
            (Phase::Failed(_), Message::Retry) => {
                self.phase = Phase::Loading;
                boot(Api::new(browser::origin()))
            }
            (Phase::Loading, Message::Tick) => tick(DEFAULT_TICK_MS),
            (Phase::Ready(r), m) => r.update(m),
            _ => Task::none(),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        focus::begin_frame();
        match &self.phase {
            Phase::Loading => {
                let ctx = Ctx::new(Scale::default(), false, None, browser::window_width());
                iced::widget::container(spinner(&ctx, "Starting…")).padding(pad(Space::XL, ctx.scale)).into()
            }
            Phase::Failed(f) => {
                let ctx = Ctx::new(Scale::default(), false, None, browser::window_width());
                iced::widget::container(empty_state(
                    &ctx,
                    IconName::Error,
                    "The app could not start",
                    &f.message,
                    Some(Button::primary("Try again").on_press(Message::Retry).view(&ctx)),
                ))
                .padding(pad(Space::XL, ctx.scale))
                .into()
            }
            Phase::Ready(r) => r.view(),
        }
    }
}

impl Ready {
    pub fn new(api: Api, session: SessionInfo, settings: Settings, route: Route) -> Ready {
        let today = browser::today();
        let now = browser::now_millis();
        Ready {
            api,
            session,
            route,
            scale: Scale::default(),
            width: browser::window_width(),
            reduced_motion: browser::prefers_reduced_motion(),
            focus: FocusState::default(),
            opener: None,
            was_overlay: false,
            probe: None,
            menu: AppMenu::None,
            toasts: vec![],
            next_toast: 1,
            last_activity_ms: now,
            last_touch_ms: now,
            activity: false,
            dashboard: dashboard::State::default(),
            daily: daily::State::new(today),
            add_day: add_day::State::new(today),
            sadaqah: sadaqah::State::new(),
            transfer: transfer::State::default(),
            settings_screen: settings::State::new(&settings, 1.0),
            profile: profile::State::default(),
            people: people::State::default(),
            roles: roles::State::default(),
            security: security::State::default(),
            change_log: change_log::State::default(),
            audit_log: audit_log::State::default(),
            backups: backups::State::default(),
            settings,
        }
    }

    pub fn allowed(&self, route: Route) -> bool {
        route.permission().is_none_or(|p| self.session.can(p))
    }

    fn ctx(&self) -> Ctx {
        Ctx::new(self.scale, self.reduced_motion, self.focus.current, self.width)
    }

    /// What a screen may read; cloned so a screen can be updated while it is held.
    fn env_parts(&self) -> (Api, SessionInfo, Settings) {
        (self.api.clone(), self.session.clone(), self.settings.clone())
    }

    /// Load the data of the current screen.
    pub fn enter(&mut self) -> Task<Message> {
        if !self.allowed(self.route) {
            return Task::none();
        }
        browser::set_title(&format!("{} · Personal Ibadah Record", self.route.title()));
        let (api, session, settings) = self.env_parts();
        let env = Env { api: &api, session: &session, settings: &settings, today: browser::today() };
        match self.route {
            Route::Dashboard => self.dashboard.load(&env).map(Message::Dashboard),
            Route::Daily => self.daily.load(&env).map(Message::Daily),
            Route::AddDay => {
                let date = self.daily.selected;
                self.add_day.open(date, &env).map(Message::AddDay)
            }
            Route::Sadaqah => self.sadaqah.load(&env).map(Message::Sadaqah),
            Route::Transfer => Task::none(),
            Route::Settings => {
                self.settings_screen.reset(&settings);
                Task::none()
            }
            Route::Profile => self.profile.load(&env).map(Message::Profile),
            Route::People => self.people.load(&env).map(Message::People),
            Route::Roles => self.roles.load(&env).map(Message::Roles),
            Route::Security => self.security.load(&env).map(Message::Security),
            Route::ChangeLog => self.change_log.load(&env).map(Message::ChangeLog),
            Route::AuditLog => self.audit_log.load(&env).map(Message::AuditLog),
            Route::Backups => self.backups.load(&env).map(Message::Backups),
        }
    }

    fn navigate(&mut self, route: Route, push: bool) -> Task<Message> {
        self.menu = AppMenu::None;
        self.focus.clear();
        self.route = route;
        if push {
            browser::push_path(route.path());
        }
        let tasks = vec![self.enter()];
        Task::batch(tasks)
    }

    fn toast(&mut self, tone: Tone, message: String) -> Task<Message> {
        let id = self.next_toast;
        self.next_toast += 1;
        self.toasts.push(Toast { id, tone, message });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
        Task::perform(browser::sleep(if tone == Tone::Error { 9000 } else { 5000 }), move |_| Message::ToastExpired(id))
    }

    fn effects(&mut self, fx: Vec<Effect>) -> Task<Message> {
        let mut tasks = vec![];
        for e in fx {
            match e {
                Effect::Toast(t, m) => tasks.push(self.toast(t, m)),
                Effect::Navigate(r) => tasks.push(self.navigate(r, true)),
                Effect::EditDay(d) => {
                    self.menu = AppMenu::None;
                    self.route = Route::AddDay;
                    browser::push_path(Route::AddDay.path());
                    let (api, session, settings) = self.env_parts();
                    let env = Env { api: &api, session: &session, settings: &settings, today: browser::today() };
                    tasks.push(self.add_day.open(d, &env).map(Message::AddDay));
                }
                Effect::SettingsChanged(s) => {
                    self.settings = s;
                }
                Effect::TextScale(f) => self.scale = Scale(f),
                Effect::SessionExpired => browser::navigate("/"),
            }
        }
        Task::batch(tasks)
    }

    /// Escape and focus return: keep the focus where a person expects it when an overlay opens or closes.
    fn sync_overlay(&mut self) {
        let open = focus::has_overlay();
        if open && !self.was_overlay {
            self.opener = self.focus.enter_overlay();
        } else if !open && self.was_overlay {
            self.focus.current = self.opener.take();
        }
        self.was_overlay = open;
    }

    fn touch(&mut self) {
        self.last_activity_ms = browser::now_millis();
        self.activity = true;
    }

    fn idle_remaining_secs(&self) -> i64 {
        self.session.idle_timeout_secs as i64 - (browser::now_millis() - self.last_activity_ms) / 1000
    }

    fn next_tick_delay_ms(&self) -> u32 {
        let mut delay = poll_delay_ms(self.idle_remaining_secs());
        if self.activity {
            let until_refresh = REFRESH_EVERY_MS - (browser::now_millis() - self.last_touch_ms);
            if until_refresh > 0 {
                delay = delay.min(until_refresh.min(i64::from(delay)) as u32);
            }
        }
        delay
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        self.sync_overlay();
        let (api, session, settings) = self.env_parts();
        let env = Env { api: &api, session: &session, settings: &settings, today: browser::today() };
        let mut fx: Vec<Effect> = vec![];
        let task = match message {
            Message::Booted(_) | Message::Retry | Message::Focused => Task::none(),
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
            Message::Input(i) => return self.input(i),
            Message::Tick => {
                let mut tasks = vec![tick(self.next_tick_delay_ms())];
                let path = browser::path();
                let now_route = Route::from_path(&path);
                if now_route.path() != self.route.path() && path.trim_end_matches('/') != self.route.path() {
                    // Back or Forward
                    tasks.push(self.navigate(now_route, false));
                }
                if self.idle_remaining_secs() <= 0 {
                    browser::navigate("/");
                } else if self.activity && browser::now_millis() - self.last_touch_ms >= REFRESH_EVERY_MS {
                    self.last_touch_ms = browser::now_millis();
                    self.activity = false;
                    let a = self.api.clone();
                    tasks.push(Task::perform(async move { a.post_empty::<SessionInfo>("/session/refresh-activity").await }, Message::Refreshed));
                }
                Task::batch(tasks)
            }
            Message::Go(r) => return self.navigate(r, true),
            Message::OpenUserMenu => {
                self.menu = AppMenu::User;
                Task::none()
            }
            Message::OpenNav => {
                self.menu = AppMenu::Nav;
                Task::none()
            }
            Message::CloseMenu => {
                self.menu = AppMenu::None;
                Task::none()
            }
            Message::SignOut => {
                self.menu = AppMenu::None;
                let a = self.api.clone();
                Task::perform(
                    async move {
                        let _ = a.post_empty_unit("/auth/logout").await;
                    },
                    |_| Message::SignedOut,
                )
            }
            Message::SignedOut => {
                browser::navigate("/");
                Task::none()
            }
            Message::StayIn => {
                self.touch();
                self.last_touch_ms = browser::now_millis();
                let a = self.api.clone();
                Task::perform(async move { a.post_empty::<SessionInfo>("/session/refresh-activity").await }, Message::Refreshed)
            }
            Message::Refreshed(Ok(s)) => {
                self.session = s;
                Task::none()
            }
            Message::Refreshed(Err(f)) => {
                fail(&f, &mut fx);
                Task::none()
            }
            Message::CloseToast(id) | Message::ToastExpired(id) => {
                self.toasts.retain(|t| t.id != id);
                Task::none()
            }
            Message::Dashboard(m) => self.dashboard.update(m, &env, &mut fx).map(Message::Dashboard),
            Message::Daily(m) => self.daily.update(m, &env, &mut fx).map(Message::Daily),
            Message::AddDay(m) => self.add_day.update(m, &env, &mut fx).map(Message::AddDay),
            Message::Sadaqah(m) => self.sadaqah.update(m, &env, &mut fx).map(Message::Sadaqah),
            Message::Transfer(m) => self.transfer.update(m, &env, &mut fx).map(Message::Transfer),
            Message::Settings(m) => self.settings_screen.update(m, &env, &mut fx).map(Message::Settings),
            Message::Profile(m) => self.profile.update(m, &env, &mut fx).map(Message::Profile),
            Message::People(m) => self.people.update(m, &env, &mut fx).map(Message::People),
            Message::Roles(m) => {
                self.roles.update(m, &mut fx);
                Task::none()
            }
            Message::Security(m) => {
                self.security.update(m, &mut fx);
                Task::none()
            }
            Message::ChangeLog(m) => self.change_log.update(m, &env, &mut fx).map(Message::ChangeLog),
            Message::AuditLog(m) => self.audit_log.update(m, &env, &mut fx).map(Message::AuditLog),
            Message::Backups(m) => self.backups.update(m, &env, &mut fx).map(Message::Backups),
        };
        let more = self.effects(fx);
        Task::batch([task, more])
    }

    fn input(&mut self, i: Input) -> Task<Message> {
        match i {
            Input::Resized(w) => {
                self.width = w;
                Task::none()
            }
            Input::Clicked => {
                self.touch();
                self.focus.clear();
                Task::none()
            }
            Input::Key(k) => {
                self.touch();
                self.sync_overlay();
                if let (focus::Key::Tab { shift }, None) = (k, self.focus.current) {
                    if let Some((probe, widgets)) = TabProbe::begin(shift) {
                        self.probe = Some(probe);
                        return Task::batch(
                            widgets.into_iter().map(|w| iced::widget::operation::is_focused(iced::widget::Id::new(w)).map(move |b| Message::Probe(w, b))),
                        );
                    }
                }
                self.key(k)
            }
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
            Outcome::CloseOverlay => match focus::dismiss::<Message>() {
                Some(m) => self.update(m),
                None => Task::none(),
            },
            Outcome::Nothing => Task::none(),
        }
    }

    fn entries(&self) -> Vec<Entry<Message>> {
        let mut out = vec![];
        let mut admin_heading = false;
        for r in Route::ALL.into_iter().filter(|r| r.in_navigation() && self.allowed(*r)) {
            if r.is_admin() && !admin_heading {
                out.push(Entry::Heading("Administration"));
                admin_heading = true;
            }
            out.push(Entry::Item(NavItem { label: r.nav_label(), icon: r.icon(), active: self.route.nav_parent() == r, count: None, message: Message::Go(r) }));
        }
        out
    }

    fn content<'a>(&'a self, ctx: &Ctx) -> Element<'a, Message> {
        if !self.allowed(self.route) {
            return empty_state(
                ctx,
                IconName::Lock,
                "Not allowed",
                "Your account does not have access to this screen.",
                Some(Button::primary("Go to the dashboard").on_press(Message::Go(Route::Dashboard)).view(ctx)),
            );
        }
        let (api, session, settings) = self.env_parts();
        let _ = (&api, &session);
        let env = Env { api: &self.api, session: &self.session, settings: &self.settings, today: browser::today() };
        let _ = settings;
        match self.route {
            Route::Dashboard => self.dashboard.view(ctx, &env).map(Message::Dashboard),
            Route::Daily => self.daily.view(ctx, &env).map(Message::Daily),
            Route::AddDay => self.add_day.view(ctx, &env).map(Message::AddDay),
            Route::Sadaqah => self.sadaqah.view(ctx, &env).map(Message::Sadaqah),
            Route::Transfer => self.transfer.view(ctx, &env).map(Message::Transfer),
            Route::Settings => self.settings_screen.view(ctx, &env).map(Message::Settings),
            Route::Profile => self.profile.view(ctx, &env).map(Message::Profile),
            Route::People => self.people.view(ctx, &env).map(Message::People),
            Route::Roles => self.roles.view(ctx).map(Message::Roles),
            Route::Security => self.security.view(ctx).map(Message::Security),
            Route::ChangeLog => self.change_log.view(ctx).map(Message::ChangeLog),
            Route::AuditLog => self.audit_log.view(ctx).map(Message::AuditLog),
            Route::Backups => self.backups.view(ctx).map(Message::Backups),
        }
    }

    fn module_overlay<'a>(&'a self, ctx: &Ctx) -> Option<Overlay<'a, Message>> {
        if !self.allowed(self.route) {
            return None;
        }
        match self.route {
            Route::AddDay => self.add_day.overlay(ctx).map(|o| o.map(Message::AddDay)),
            Route::Daily => self.daily.overlay(ctx).map(|o| o.map(Message::Daily)),
            Route::Sadaqah => self.sadaqah.overlay(ctx).map(|o| o.map(Message::Sadaqah)),
            Route::Transfer => self.transfer.overlay(ctx).map(|o| o.map(Message::Transfer)),
            Route::People => self.people.overlay(ctx).map(|o| o.map(Message::People)),
            Route::Backups => self.backups.overlay(ctx).map(|o| o.map(Message::Backups)),
            _ => None,
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let ctx = self.ctx();
        let scale = ctx.scale;
        let remaining = self.idle_remaining_secs();
        let mut body = column![].spacing(Space::L.px(scale));
        if remaining <= WARNING_SECS && remaining > 0 {
            body = body.push(alert(&ctx, Tone::Warning, format!("You will be signed out in {remaining} seconds because of inactivity.")));
            body = body.push(Button::primary("Stay signed in").on_press(Message::StayIn).view(&ctx));
        }
        body = body.push(self.content(&ctx));
        let user = UserChip { initials: self.session.user.initials(), name: self.session.user.username.clone(), on_open: Message::OpenUserMenu };
        let page = shell(
            &ctx,
            Shell { title: self.route.title(), entries: self.entries(), sign_out: Message::SignOut, user, open_menu: Message::OpenNav, content: body.into() },
        );
        // toasts sit above the page
        let layered: Element<'_, Message> = if self.toasts.is_empty() {
            page
        } else {
            iced::widget::stack![
                page,
                iced::widget::container(toasts(&ctx, &self.toasts, Message::CloseToast))
                    .padding(pad(Space::M, scale))
                    .align_right(iced::Length::Fill)
                    .align_bottom(iced::Length::Fill)
            ]
            .into()
        };
        let overlay = match self.menu {
            AppMenu::User => Some(Overlay::new(Placement::TopRight, Message::CloseMenu, || {
                menu(
                    &ctx,
                    vec![
                        MenuItem::new("My profile", IconName::User, Message::Go(Route::Profile)),
                        MenuItem::new("Sign out", IconName::SignOut, Message::SignOut),
                    ],
                )
            })),
            AppMenu::Nav => Some(Overlay::new(Placement::Right, Message::CloseMenu, || sidebar(&ctx, self.entries(), Message::SignOut))),
            AppMenu::None => self.module_overlay(&ctx),
        };
        let _ = styled("", TextStyle::Body, scale);
        host(layered, overlay)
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
    use shared::modules::users::{permissions_for, Role};

    fn session(role: Role) -> SessionInfo {
        serde_json::from_value(serde_json::json!({
            "user": {"id": 1, "username": "sara", "role": role.as_str(), "active": true, "mfa_enabled": false, "created_at": "t", "last_login_at": null, "row_version": 1},
            "csrf_token": "c",
            "permissions": permissions_for(role),
            "idle_timeout_secs": 1200, "idle_expires_at": "t", "hard_expires_at": "t"
        }))
        .unwrap()
    }

    fn ready(role: Role) -> Ready {
        Ready::new(Api::new("http://x".into()), session(role), Settings::default(), Route::Dashboard)
    }

    #[test]
    fn members_do_not_get_admin_entries_and_are_told_so_if_they_type_the_url() {
        let m = ready(Role::Member);
        assert!(!m.allowed(Route::People) && !m.allowed(Route::Backups) && m.allowed(Route::Settings));
        let labels: Vec<_> = m.entries().into_iter().filter_map(|e| if let Entry::Item(i) = e { Some(i.label) } else { None }).collect();
        assert!(!labels.contains(&"People") && labels.contains(&"Daily"));
        let a = ready(Role::Admin);
        assert!(a.allowed(Route::AuditLog));
        assert!(a.entries().iter().any(|e| matches!(e, Entry::Heading("Administration"))));
    }

    #[test]
    fn every_screen_builds_for_both_roles() {
        for role in [Role::Member, Role::Admin] {
            let mut r = ready(role);
            for route in Route::ALL {
                r.route = route;
                focus::begin_frame();
                let _ = r.view();
            }
        }
    }

    #[test]
    fn opening_the_add_day_url_loads_the_stored_day_before_the_form_is_used() {
        let mut r = ready(Role::Member);
        r.route = Route::AddDay;
        let _ = r.enter();
        assert!(r.add_day.loading, "a direct visit to /daily/new must look up the day first");
        r.add_day.loading = false;
        let _ = r.navigate(Route::Daily, false);
        let _ = r.navigate(Route::AddDay, false);
        assert!(r.add_day.loading, "and so does the menu route");
    }

    #[test]
    fn navigation_closes_menus_and_clears_keyboard_focus() {
        let mut r = ready(Role::Admin);
        r.menu = AppMenu::User;
        r.focus.current = Some(FocusId(3));
        let _ = r.navigate(Route::Sadaqah, false);
        assert_eq!((r.route, r.menu, r.focus.current), (Route::Sadaqah, AppMenu::None, None));
    }

    #[test]
    fn effects_change_the_settings_text_size_and_show_notices() {
        let mut r = ready(Role::Member);
        let new = Settings { currency_symbol: "PKR".into(), ..Settings::default() };
        let _ = r.effects(vec![Effect::SettingsChanged(new.clone()), Effect::TextScale(1.5), Effect::Toast(Tone::Success, "Saved".into())]);
        assert_eq!((r.settings.currency_symbol.as_str(), r.scale, r.toasts.len()), ("PKR", Scale(1.5), 1));
        let _ = r.update(Message::CloseToast(r.toasts[0].id));
        assert!(r.toasts.is_empty());
    }

    #[test]
    fn at_most_four_notices_stay_on_screen() {
        let mut r = ready(Role::Member);
        for i in 0..6 {
            let _ = r.toast(Tone::Info, format!("n{i}"));
        }
        assert_eq!((r.toasts.len(), r.toasts[0].message.as_str()), (4, "n2"));
    }

    #[test]
    fn the_idle_warning_counts_down_from_the_session_setting() {
        let r = ready(Role::Member);
        assert!(r.idle_remaining_secs() > 1190 && r.idle_remaining_secs() <= 1200);
    }

    #[test]
    fn polling_slows_down_until_the_idle_warning_then_keeps_its_countdown_fresh() {
        assert_eq!(poll_delay_ms(1200), DEFAULT_TICK_MS);
        assert_eq!(poll_delay_ms(WARNING_SECS + 2), 2_000);
        assert_eq!(poll_delay_ms(WARNING_SECS), COUNTDOWN_TICK_MS);
    }
}
