//! Charts drawn on an Iced canvas (no chart crate). Series are told apart by colour AND by a legend
//! with words and values.

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Text};
use iced::widget::{column, row};
use iced::{Alignment, Color, Length, Pixels, Point, Rectangle, Renderer, Size as Sz, Theme};

use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::type_scale::FONT;
use crate::theme::{styled, Size, TextStyle};

pub struct GroupedBars {
    pub groups: Vec<String>,
    /// `values[series][group]`.
    pub values: Vec<Vec<u32>>,
    pub colors: Vec<Color>,
    pub text_px: f32,
}

impl<M> canvas::Program<M> for GroupedBars {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let max = self.values.iter().flatten().copied().max().unwrap_or(0).max(1) as f32;
        let left = self.text_px * 3.0;
        let bottom = self.text_px * 2.0;
        let top = self.text_px;
        let (w, h) = (bounds.width - left - self.text_px, bounds.height - bottom - top);
        let label = |frame: &mut Frame, content: String, at: Point, align: iced::widget::text::Alignment| {
            frame.fill_text(Text {
                content,
                position: at,
                color: color::TEXT_MUTED,
                size: Pixels(self.text_px),
                font: FONT,
                align_x: align,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        };
        // grid lines and value labels
        for i in 0..=4 {
            let y = top + h - h * i as f32 / 4.0;
            frame.fill_rectangle(Point::new(left, y), Sz::new(w, 1.0), color::divider());
            label(
                &mut frame,
                format!("{}", (max * i as f32 / 4.0).round() as u32),
                Point::new(left - self.text_px * 0.5, y),
                iced::widget::text::Alignment::Right,
            );
        }
        let groups = self.groups.len().max(1) as f32;
        let series = self.values.len().max(1) as f32;
        let group_w = w / groups;
        let bar_w = (group_w * 0.8) / series;
        for (g, name) in self.groups.iter().enumerate() {
            let x0 = left + g as f32 * group_w + group_w * 0.1;
            for (s, vals) in self.values.iter().enumerate() {
                let v = vals.get(g).copied().unwrap_or(0) as f32;
                let bh = h * v / max;
                frame.fill(
                    &Path::rectangle(Point::new(x0 + s as f32 * bar_w, top + h - bh), Sz::new(bar_w * 0.9, bh)),
                    self.colors.get(s).copied().unwrap_or(color::EMERALD),
                );
            }
            label(
                &mut frame,
                name.clone(),
                Point::new(left + g as f32 * group_w + group_w / 2.0, top + h + self.text_px),
                iced::widget::text::Alignment::Center,
            );
        }
        vec![frame.into_geometry()]
    }
}

/// Grouped bars with a legend (a colour swatch, the series name and its total).
pub fn grouped_bars<'a, M: 'a>(ctx: &Ctx, groups: Vec<String>, series_names: Vec<String>, values: Vec<Vec<u32>>) -> Element<'a, M> {
    let scale = ctx.scale;
    let colors: Vec<Color> = color::CHART.to_vec();
    let mut legend = row![].spacing(Space::M.px(scale)).align_y(Alignment::Center);
    for (i, name) in series_names.iter().enumerate() {
        let total: u32 = values.get(i).map(|v| v.iter().sum()).unwrap_or(0);
        legend = legend.push(
            row![
                iced::widget::container(iced::widget::Space::new().width(Length::Fixed(Space::M.px(scale))).height(Length::Fixed(Space::M.px(scale)))).style({
                    let c = colors[i.min(colors.len() - 1)];
                    move |_: &Theme| iced::widget::container::Style { background: Some(iced::Background::Color(c)), ..Default::default() }
                }),
                styled(format!("{name} ({total})"), TextStyle::Small, scale).color(color::TEXT),
            ]
            .spacing(Space::XS.px(scale))
            .align_y(Alignment::Center),
        );
    }
    let chart = Canvas::new(GroupedBars { groups, values, colors, text_px: TextStyle::Small.size(scale) })
        .width(Length::Fill)
        .height(Length::Fixed(Size::Chart.px(scale)));
    column![chart, legend.wrap()].spacing(Space::M.px(scale)).into()
}
