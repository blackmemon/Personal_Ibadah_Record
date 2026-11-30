//! Spacing, radii, borders, shadows, icon and layout sizes. All are steps of the body size
//! (like `rem`), multiplied by the text scale, so nothing in the interface is a fixed pixel size.

use iced::{Border, Padding, Shadow};

use super::color;
use super::type_scale::{Scale, BODY_PX};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    XS,
    S,
    M,
    L,
    XL,
}

impl Space {
    pub fn px(self, scale: Scale) -> f32 {
        let step = match self {
            Space::XS => 0.25,
            Space::S => 0.5,
            Space::M => 1.0,
            Space::L => 1.5,
            Space::XL => 2.5,
        };
        BODY_PX * step * scale.0
    }
}

/// Named layout sizes (steps of the body size). Layout uses `Length::Fill` wherever it can.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Icon,
    IconSmall,
    IconLarge,
    /// Minimum height of any pointer target.
    Control,
    Avatar,
    AvatarLarge,
    Sidebar,
    SidebarCollapsed,
    Drawer,
    Dialog,
    /// Widest the page content grows.
    Content,
    /// Narrow forms (sign-in, profile).
    FormNarrow,
    /// Smallest width of a card in a wrapping grid.
    CardMin,
    Chart,
    ChartSmall,
    Scene,
    TableCell,
    TableCellWide,
    /// Narrowest viewport (in steps) that still gets the sidebar next to the content.
    SidebarBreakpoint,
    /// Narrowest viewport that gets two columns in forms.
    TwoColumnBreakpoint,
    /// Calendar day cell.
    DayCell,
}

impl Size {
    pub fn step(self) -> f32 {
        match self {
            Size::Icon => 1.25,
            Size::IconSmall => 1.0,
            Size::IconLarge => 1.75,
            Size::Control => 2.75,
            Size::Avatar => 2.25,
            Size::AvatarLarge => 4.0,
            Size::Sidebar => 15.0,
            Size::SidebarCollapsed => 4.5,
            Size::Drawer => 26.0,
            Size::Dialog => 28.0,
            Size::Content => 75.0,
            Size::FormNarrow => 30.0,
            Size::CardMin => 14.0,
            Size::Chart => 20.0,
            Size::ChartSmall => 12.0,
            Size::Scene => 9.0,
            Size::TableCell => 5.0,
            Size::TableCellWide => 14.0,
            Size::SidebarBreakpoint => 56.0,
            Size::TwoColumnBreakpoint => 40.0,
            Size::DayCell => 3.25,
        }
    }

    pub fn px(self, scale: Scale) -> f32 {
        BODY_PX * self.step() * scale.0
    }
}

pub const RADIUS_PILL: f32 = 999.0;
pub const BORDER_WIDTH: f32 = 1.0;
pub const FOCUS_WIDTH: f32 = 2.0;

pub fn radius_field(s: Scale) -> f32 {
    BODY_PX * 0.75 * s.0
}

pub fn radius_card(s: Scale) -> f32 {
    BODY_PX * 1.5 * s.0
}

pub fn pad(space: Space, scale: Scale) -> Padding {
    Padding::new(space.px(scale))
}

pub fn pad_xy(x: Space, y: Space, scale: Scale) -> Padding {
    Padding { top: y.px(scale), bottom: y.px(scale), left: x.px(scale), right: x.px(scale) }
}

pub fn card_border(s: Scale) -> Border {
    Border { color: color::divider(), width: BORDER_WIDTH, radius: radius_card(s).into() }
}

pub fn control_border(s: Scale, focused: bool) -> Border {
    Border {
        color: if focused { color::EMERALD } else { color::CONTROL_BORDER },
        width: if focused { FOCUS_WIDTH } else { BORDER_WIDTH },
        radius: radius_field(s).into(),
    }
}

/// Cards use a border and no shadow: the software renderer draws blurred shadows with visible artefacts
/// (grey cards and stray rectangles were seen in a real browser), so depth comes from the border and the page tint.
pub fn card_shadow() -> Shadow {
    Shadow::default()
}

pub fn overlay_shadow() -> Shadow {
    Shadow::default()
}

/// A slightly stronger outline for floating panels, which have no shadow.
pub fn overlay_border(s: Scale) -> Border {
    Border { color: color::CONTROL_BORDER, width: FOCUS_WIDTH, radius: radius_card(s).into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_steps_follow_the_table() {
        let s = Scale(1.0);
        assert_eq!([Space::XS, Space::S, Space::M, Space::L, Space::XL].map(|x| x.px(s)), [4.0, 8.0, 16.0, 24.0, 40.0]);
        assert_eq!(Space::M.px(Scale(1.5)), 24.0);
    }

    #[test]
    fn pointer_targets_are_at_least_44px_at_default_scale() {
        assert!(Size::Control.px(Scale(1.0)) >= 44.0);
        assert!(Size::Avatar.px(Scale(1.0)) >= 24.0);
    }

    #[test]
    fn sizes_scale_with_the_text_scale() {
        for s in [Size::Sidebar, Size::Drawer, Size::Control, Size::Content] {
            assert!((s.px(Scale(2.0)) - 2.0 * s.px(Scale(1.0))).abs() < 1e-3);
        }
    }

    #[test]
    fn focus_ring_is_two_pixels_and_emerald() {
        let b = control_border(Scale(1.0), true);
        assert_eq!((b.width, b.color), (2.0, color::EMERALD));
        assert_eq!(control_border(Scale(1.0), false).color, color::CONTROL_BORDER);
    }
}
