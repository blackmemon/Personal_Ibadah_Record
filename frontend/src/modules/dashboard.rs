//! The dashboard: overall completion, the five prayer cards with pace estimates, and the yearly trend.
//! Every number comes from registered backend metrics (`/query/prayers/metrics`).

use iced::widget::{column, container, row, Space as Gap};
use iced::{Alignment, Length, Task};
use shared::format::{parse_per_day, projection, Projection};
use shared::modules::calendar::MONTH_NAMES;
use shared::modules::dashboard::{metric, Overview, YearTrend};
use shared::modules::prayers::Prayer;
use shared::query::{FilterNode, MetricsResponse, Operator, Value};

use super::{fail, Effect, Env};
use crate::components::badge::{badge, Tone};
use crate::components::button::Button;
use crate::components::card::{card, hero, kpi_card};
use crate::components::chart::grouped_bars;
use crate::components::empty_state::empty_state;
use crate::components::illustration::picture;
use crate::components::input::TextField;
use crate::components::progress::progress_bar;
use crate::components::section_header::section_header;
use crate::components::select::select;
use crate::components::spinner::spinner;
use crate::components::{Ctx, Element};
use crate::navigation::Route;
use crate::services::api::{ApiResult, Failure};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, Size, TextStyle};
use crate::universal_query::metrics;

#[derive(Debug, Clone, PartialEq)]
pub struct YearChoice(pub Option<i32>);

impl std::fmt::Display for YearChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Some(y) => write!(f, "{y}"),
            None => write!(f, "All years"),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Loaded(ApiResult<MetricsResponse>),
    Overview(ApiResult<MetricsResponse>),
    Year(YearChoice),
    PerDay(usize, String),
    Add,
}

#[derive(Default)]
pub struct State {
    pub years: Vec<i32>,
    pub year: Option<i32>,
    pub overview: Option<Overview>,
    pub trend: Vec<YearTrend>,
    pub per_day: [String; 5],
    pub loading: bool,
    pub failure: Option<Failure>,
    initial: bool,
}

pub fn year_filter(year: Option<i32>) -> Option<FilterNode> {
    year.map(|y| {
        FilterNode::rule("date", Operator::DateRange, Value::Range(Box::new(Value::Text(format!("{y}-01-01"))), Box::new(Value::Text(format!("{y}-12-31")))))
    })
}

impl State {
    pub fn load(&mut self, env: &Env) -> Task<Msg> {
        if !self.initial {
            self.year = env.settings.default_view_year;
            self.initial = true;
        }
        self.loading = true;
        let (a, b) = (env.api.clone(), env.api.clone());
        let filter = year_filter(self.year);
        Task::batch([
            Task::perform(async move { metrics::fetch(a, "prayers", &[metric::YEARS, metric::YEARLY_TREND], None).await }, Msg::Loaded),
            Task::perform(async move { metrics::fetch(b, "prayers", &[metric::OVERVIEW], filter).await }, Msg::Overview),
        ])
    }

    pub fn update(&mut self, msg: Msg, env: &Env, fx: &mut Vec<Effect>) -> Task<Msg> {
        match msg {
            Msg::Loaded(Ok(m)) => {
                self.years = metrics::value(&m, metric::YEARS).unwrap_or_default();
                self.trend = metrics::value(&m, metric::YEARLY_TREND).unwrap_or_default();
                Task::none()
            }
            Msg::Overview(Ok(m)) => {
                self.loading = false;
                self.failure = None;
                self.overview = metrics::value(&m, metric::OVERVIEW);
                Task::none()
            }
            Msg::Loaded(Err(f)) | Msg::Overview(Err(f)) => {
                self.loading = false;
                fail(&f, fx);
                self.failure = Some(f);
                Task::none()
            }
            Msg::Year(YearChoice(y)) => {
                self.year = y;
                self.load(env)
            }
            Msg::PerDay(i, t) => {
                if let Some(slot) = self.per_day.get_mut(i) {
                    *slot = t;
                }
                Task::none()
            }
            Msg::Add => {
                fx.push(Effect::Navigate(Route::AddDay));
                Task::none()
            }
        }
    }

    pub fn view<'a>(&'a self, ctx: &Ctx, _env: &Env) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let Some(o) = &self.overview else {
            return if self.loading {
                spinner(ctx, "Loading your dashboard…")
            } else {
                empty_state(ctx, IconName::Info, "The dashboard could not be loaded", "Try again in a moment.", None)
            };
        };
        let mut options = vec![YearChoice(None)];
        options.extend(self.years.iter().rev().map(|y| YearChoice(Some(*y))));
        let picker = select(ctx, options, Some(YearChoice(self.year)), Msg::Year);
        let head = section_header(
            ctx,
            "Your salah record",
            Some("Numbers for the selected year. Days after today are not counted."),
            Some(container(picker).width(Length::Fixed(Size::CardMin.px(scale))).into()),
        );

        if o.tracked_days == 0 {
            let add = Button::primary("Add your first day").icon(IconName::Plus).on_press(Msg::Add).view(ctx);
            return column![head, empty_state(ctx, IconName::Calendar, "No days recorded yet", "Record a day to see your completion here.", Some(add))]
                .spacing(Space::L.px(scale))
                .into();
        }

        let strongest = o.strongest.map(|(p, pct)| format!("Strongest: {} ({:.0}%)", p.name(), pct)).unwrap_or_default();
        let big = format!("{:.1}%", o.logged_percent);
        let hero_card = hero(
            ctx,
            column![
                styled("Overall completion", TextStyle::Label, scale).color(color::TEXT_ON_DARK_MUTED),
                styled(big, TextStyle::Display, scale).color(color::TEXT_ON_DARK),
                styled(format!("{} of {} prayers logged over {} days", o.total_logged, o.total_possible, o.tracked_days), TextStyle::Body, scale)
                    .color(color::TEXT_ON_DARK),
                styled(strongest, TextStyle::Small, scale).color(color::GOLD_SOFT),
            ]
            .spacing(Space::S.px(scale)),
        );
        let kpis = iced::widget::Row::with_children(vec![
            container(kpi_card(ctx, &o.tracked_days.to_string(), "Days tracked", Some(IconName::Calendar))).width(Length::FillPortion(1)).into(),
            container(kpi_card(ctx, &o.total_logged.to_string(), "Prayers logged", Some(IconName::Check))).width(Length::FillPortion(1)).into(),
            container(kpi_card(ctx, &o.total_remaining.to_string(), "Prayers remaining", Some(IconName::Info))).width(Length::FillPortion(1)).into(),
            container(kpi_card(ctx, &o.missing_days.to_string(), "Days without a record", Some(IconName::Warning))).width(Length::FillPortion(1)).into(),
        ])
        .spacing(Space::M.px(scale));

        let mut cards = iced::widget::Row::new().spacing(Space::M.px(scale));
        for (i, stat) in o.per_prayer.iter().enumerate() {
            cards = cards.push(self.prayer_card(ctx, i, stat.prayer, stat.completed, stat.remaining, stat.percent));
        }

        let chart: Element<'a, Msg> = if self.trend.is_empty() {
            empty_state(ctx, IconName::Info, "No trend yet", "The yearly trend appears once days are recorded.", None)
        } else {
            let groups = self.trend.iter().map(|t| t.year.to_string()).collect();
            let names = Prayer::ALL.iter().map(|p| p.name().to_string()).collect();
            let values = (0..5).map(|i| self.trend.iter().map(|t| t.counts[i]).collect()).collect();
            grouped_bars(ctx, groups, names, values)
        };
        let dates = match (o.earliest, o.latest) {
            (Some(a), Some(b)) => format!("From {} {} to {} {}", MONTH_NAMES[a.month0_()], a.format("%Y"), MONTH_NAMES[b.month0_()], b.format("%Y")),
            _ => String::new(),
        };
        column![
            head,
            hero_card,
            kpis,
            iced::widget::scrollable(cards).direction(iced::widget::scrollable::Direction::Horizontal(iced::widget::scrollable::Scrollbar::default())),
            card(
                ctx,
                column![
                    section_header(ctx, "Yearly trend", Some("Completed days per prayer, per year."), None),
                    chart,
                    styled(dates, TextStyle::Small, scale).color(color::TEXT_MUTED)
                ]
                .spacing(Space::M.px(scale))
            ),
        ]
        .spacing(Space::L.px(scale))
        .into()
    }

    fn prayer_card<'a>(&'a self, ctx: &Ctx, i: usize, prayer: Prayer, completed: u32, remaining: u32, percent: f64) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let per_day = parse_per_day(&self.per_day[i]);
        let estimate = match projection(remaining, per_day) {
            Projection::NoEstimate => "Enter a daily pace to see an estimate".to_string(),
            p => p.label(),
        };
        let id: &'static str = ["pace-fajr", "pace-dhuhr", "pace-asr", "pace-maghrib", "pace-isha"][i];
        container(card(
            ctx,
            column![
                picture(ctx, prayer),
                row![
                    styled(prayer.name(), TextStyle::H3, scale).color(color::TEXT),
                    Gap::new().width(Length::Fill),
                    badge(
                        ctx,
                        &format!("{percent:.0}%"),
                        if percent >= 80.0 {
                            Tone::Success
                        } else if percent >= 50.0 {
                            Tone::Warning
                        } else {
                            Tone::Neutral
                        }
                    )
                ]
                .align_y(Alignment::Center),
                styled(prayer.subtitle(), TextStyle::Small, scale).color(color::TEXT_MUTED),
                progress_bar(ctx, percent, color::EMERALD),
                styled(format!("{completed} completed · {remaining} remaining"), TextStyle::Body, scale).color(color::TEXT),
                TextField::new(id, "Prayers per day", &self.per_day[i]).on_input(move |t| Msg::PerDay(i, t)).view(ctx),
                styled(estimate, TextStyle::Small, scale).color(color::EMERALD),
            ]
            .spacing(Space::S.px(scale)),
        ))
        .width(Length::Fixed(Size::CardMin.px(scale) * 1.4))
        .into()
    }
}

trait Month0 {
    fn month0_(&self) -> usize;
}

impl Month0 for chrono::NaiveDate {
    fn month0_(&self) -> usize {
        use chrono::Datelike;
        self.month0() as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_filter_covers_the_whole_year() {
        assert!(year_filter(None).is_none());
        match year_filter(Some(2026)) {
            Some(FilterNode::Rule(r)) => {
                assert_eq!(r.value, Value::Range(Box::new(Value::Text("2026-01-01".into())), Box::new(Value::Text("2026-12-31".into()))))
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn year_choices_read_in_words() {
        assert_eq!(YearChoice(None).to_string(), "All years");
        assert_eq!(YearChoice(Some(2026)).to_string(), "2026");
    }
}
