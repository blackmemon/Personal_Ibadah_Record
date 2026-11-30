//! A month grid. Used for choosing a date and as the calendar of daily records.
//! Each day is a button, so the whole grid is reachable with the keyboard.

use chrono::{Datelike, NaiveDate};
use iced::widget::{column, row, Space as Gap};
use iced::{Alignment, Length};

use super::badge::Tone;
use super::button::Button;
use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};
use shared::modules::calendar::{month_grid, shift_month, weekday_labels, WeekStart, MONTH_NAMES};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatePicker {
    pub year: i32,
    pub month: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Pick(NaiveDate),
    Shift(i32),
    Today,
}

impl DatePicker {
    pub fn showing(date: NaiveDate) -> Self {
        Self { year: date.year(), month: date.month() }
    }

    /// Returns the picked date, if the event was a pick.
    pub fn update(&mut self, event: Event, today: NaiveDate) -> Option<NaiveDate> {
        match event {
            Event::Shift(d) => {
                let (y, m) = shift_month(self.year, self.month, d);
                self.year = y;
                self.month = m;
                None
            }
            Event::Today => {
                *self = Self::showing(today);
                Some(today)
            }
            Event::Pick(d) => {
                *self = Self::showing(d);
                Some(d)
            }
        }
    }
}

/// What a day cell shows under its number: short words and a tone (never colour alone).
pub struct DayMark {
    pub text: String,
    pub tone: Tone,
}

pub fn month_title(p: &DatePicker) -> String {
    format!("{} {}", MONTH_NAMES[(p.month as usize - 1).min(11)], p.year)
}

pub fn calendar<'a, M: Clone + 'static>(
    ctx: &Ctx,
    state: &DatePicker,
    week_start: WeekStart,
    selected: Option<NaiveDate>,
    mark: &dyn Fn(NaiveDate) -> Option<DayMark>,
    on_event: impl Fn(Event) -> M,
) -> Element<'a, M> {
    let scale = ctx.scale;
    let header = row![
        Button::icon_only(IconName::ChevronLeft).on_press(on_event(Event::Shift(-1))).view(ctx),
        Gap::new().width(Length::Fill),
        styled(month_title(state), TextStyle::H3, scale).color(color::TEXT),
        Gap::new().width(Length::Fill),
        Button::icon_only(IconName::ChevronRight).on_press(on_event(Event::Shift(1))).view(ctx),
    ]
    .align_y(Alignment::Center);
    let mut labels = row![].spacing(Space::XS.px(scale));
    for l in weekday_labels(week_start) {
        labels = labels.push(styled(l, TextStyle::Small, scale).color(color::TEXT_MUTED).width(Length::FillPortion(1)).align_x(Alignment::Center));
    }
    let cells = month_grid(state.year, state.month, week_start);
    let mut grid = column![].spacing(Space::XS.px(scale));
    for week in cells.chunks(7) {
        let mut r = row![].spacing(Space::XS.px(scale));
        for cell in week {
            let e: Element<'a, M> = match cell {
                None => Gap::new().width(Length::FillPortion(1)).into(),
                Some(d) => {
                    let m = mark(*d);
                    let label: &'static str = Box::leak(
                        match &m {
                            Some(m) => format!("{} · {}", d.day(), m.text),
                            None => d.day().to_string(),
                        }
                        .into_boxed_str(),
                    );
                    let b = if Some(*d) == selected { Button::primary(label) } else { Button::ghost(label) };
                    iced::widget::container(b.on_press(on_event(Event::Pick(*d))).full_width().view(ctx)).width(Length::FillPortion(1)).into()
                }
            };
            r = r.push(e);
        }
        grid = grid.push(r);
    }
    column![header, labels, grid].spacing(Space::S.px(scale)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn shifting_picking_and_today() {
        let mut p = DatePicker::showing(d(2026, 12, 15));
        assert_eq!(p.update(Event::Shift(1), d(2026, 11, 28)), None);
        assert_eq!((p.year, p.month), (2027, 1));
        assert_eq!(p.update(Event::Pick(d(2026, 3, 9)), d(2026, 11, 28)), Some(d(2026, 3, 9)));
        assert_eq!((p.year, p.month), (2026, 3));
        assert_eq!(p.update(Event::Today, d(2026, 11, 28)), Some(d(2026, 11, 28)));
        assert_eq!(month_title(&p), "November 2026");
    }
}
