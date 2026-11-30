//! The five prayer pictures (dawn, noon, afternoon, sunset, night) drawn on a canvas from theme colours.

use iced::mouse;
use iced::widget::canvas::{self, gradient, Canvas, Frame, Geometry, Path, Text};
use iced::{Color, Length, Pixels, Point, Rectangle, Renderer, Size as Sz, Theme};

use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::type_scale::FONT_BOLD;
use crate::theme::Size;
use shared::modules::prayers::Prayer;

pub struct Picture {
    pub prayer: Prayer,
}

pub fn sky(prayer: Prayer) -> (Color, Color) {
    color::SCENE_SKY[prayer.index()]
}

impl<M> canvas::Program<M> for Picture {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        // laid out on a 260 x 180 grid and scaled to fit
        let s = (bounds.width / 260.0).min(bounds.height / 180.0);
        let ox = (bounds.width - 260.0 * s) / 2.0;
        let oy = (bounds.height - 180.0 * s) / 2.0;
        let p = |x: f32, y: f32| Point::new(ox + x * s, oy + y * s);
        let (top, bottom) = sky(self.prayer);
        let g = gradient::Linear::new(Point::new(0.0, 0.0), Point::new(0.0, bounds.height)).add_stop(0.0, top).add_stop(1.0, bottom);
        frame.fill(
            &Path::rounded_rectangle(Point::ORIGIN, bounds.size(), (22.0 * s).into()),
            canvas::Fill { style: canvas::Style::Gradient(canvas::Gradient::Linear(g)), ..canvas::Fill::default() },
        );
        let circle = |frame: &mut Frame, x: f32, y: f32, r: f32, c: Color| frame.fill(&Path::circle(p(x, y), r * s), c);
        let label = |frame: &mut Frame, text: &str, at: Point, size: f32, c: Color| {
            frame.fill_text(Text {
                content: text.to_string(),
                position: at,
                color: c,
                size: Pixels(size),
                font: FONT_BOLD,
                align_x: iced::widget::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        };
        let horizon = |frame: &mut Frame, y: f32| {
            frame.fill_rectangle(Point::new(0.0, oy + y * s), Sz::new(bounds.width, bounds.height - oy - y * s), color::with_alpha(color::SCENE_HILL, 0.55))
        };
        let on_dark = color::WHITE;
        match self.prayer {
            Prayer::Fajr => {
                horizon(&mut frame, 128.0);
                circle(&mut frame, 130.0, 128.0, 38.0, color::with_alpha(color::SCENE_SUN, 0.28));
                circle(&mut frame, 130.0, 128.0, 28.0, color::with_alpha(color::SCENE_SUN, 0.95));
            }
            Prayer::Dhuhr => {
                circle(&mut frame, 130.0, 86.0, 30.0, color::SCENE_SUN);
                circle(&mut frame, 130.0, 86.0, 20.0, color::with_alpha(color::WHITE, 0.45));
                horizon(&mut frame, 150.0);
            }
            Prayer::Asr => {
                horizon(&mut frame, 132.0);
                circle(&mut frame, 130.0, 106.0, 26.0, color::with_alpha(color::SCENE_SUN, 0.95));
                circle(&mut frame, 84.0, 74.0, 12.0, color::with_alpha(color::SCENE_CLOUD, 0.8));
                circle(&mut frame, 98.0, 78.0, 10.0, color::with_alpha(color::SCENE_CLOUD, 0.8));
            }
            Prayer::Maghrib => {
                horizon(&mut frame, 128.0);
                circle(&mut frame, 110.0, 128.0, 26.0, color::GOLD_SOFT);
                circle(&mut frame, 152.0, 100.0, 12.0, color::with_alpha(color::SCENE_CLOUD, 0.8));
            }
            Prayer::Isha => {
                for (x, y, r, a) in
                    [(44.0, 70.0, 1.6, 0.95), (204.0, 56.0, 2.0, 0.8), (70.0, 122.0, 1.2, 0.7), (188.0, 132.0, 1.6, 0.7), (126.0, 54.0, 1.1, 1.0)]
                {
                    circle(&mut frame, x, y, r, color::with_alpha(color::SCENE_CLOUD, a));
                }
                circle(&mut frame, 124.0, 116.0, 22.0, color::SCENE_MOON);
                circle(&mut frame, 134.0, 110.0, 18.0, color::SCENE_SKY[4].1);
                horizon(&mut frame, 150.0);
            }
        }
        let name = self.prayer.name().to_uppercase();
        label(&mut frame, &name, p(130.0, 40.0), 18.0 * s, on_dark);
        label(&mut frame, self.prayer.time_of_day(), p(130.0, 160.0), 13.0 * s, on_dark);
        vec![frame.into_geometry()]
    }
}

pub fn picture<'a, M: 'a>(ctx: &Ctx, prayer: Prayer) -> Element<'a, M> {
    Canvas::new(Picture { prayer }).width(Length::Fill).height(Length::Fixed(Size::Scene.px(ctx.scale) * 1.2)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_prayer_has_its_own_sky() {
        let tops: Vec<_> = Prayer::ALL.iter().map(|p| sky(*p).0).collect();
        for (i, a) in tops.iter().enumerate() {
            for b in tops.iter().skip(i + 1) {
                assert_ne!(a, b);
            }
        }
    }
}
