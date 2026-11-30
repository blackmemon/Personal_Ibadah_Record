//! Application entry points and application-level state: focus, the public bundle's app and the
//! signed-in bundle's app. Both bundles use the same components and theme.

pub mod focus;
pub mod public;
pub mod signed_in;

use iced::keyboard::{self, key::Named, Key as IcedKey};
use iced::Event;

use focus::Key;

/// Keys the shared focus module understands (Tab, Shift+Tab, Enter, Space, Escape).
pub fn key_from(key: &IcedKey, shift: bool) -> Option<Key> {
    match key {
        IcedKey::Named(Named::Tab) => Some(Key::Tab { shift }),
        IcedKey::Named(Named::Enter) => Some(Key::Enter),
        IcedKey::Named(Named::Space) => Some(Key::Space),
        IcedKey::Named(Named::Escape) => Some(Key::Escape),
        IcedKey::Named(Named::ArrowUp) => Some(Key::ArrowUp),
        IcedKey::Named(Named::ArrowDown) => Some(Key::ArrowDown),
        _ => None,
    }
}

/// A text field can have real keyboard focus (autofocus, a click) without the focus module knowing.
/// So the first Tab asks Iced which input is focused, and moves on from there.
#[derive(Debug, Clone)]
pub struct TabProbe {
    pending: usize,
    shift: bool,
    found: Option<focus::FocusId>,
}

impl TabProbe {
    /// `None` when there are no inputs (a plain Tab is enough).
    pub fn begin(shift: bool) -> Option<(TabProbe, Vec<&'static str>)> {
        let widgets: Vec<&'static str> = focus::inputs().into_iter().map(|(_, w)| w).collect();
        if widgets.is_empty() {
            None
        } else {
            Some((TabProbe { pending: widgets.len(), shift, found: None }, widgets))
        }
    }

    /// One answer; `Some((focused input, shift))` once every input answered.
    pub fn answer(&mut self, widget: &'static str, focused: bool) -> Option<(Option<focus::FocusId>, bool)> {
        if focused && self.found.is_none() {
            self.found = focus::id_of_input(widget);
        }
        self.pending = self.pending.saturating_sub(1);
        (self.pending == 0).then_some((self.found, self.shift))
    }
}

/// What the window tells the application: key presses, clicks and the new width.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Key(Key),
    Clicked,
    Resized(f32),
}

pub fn input_of(event: Event, status: iced::event::Status) -> Option<Input> {
    match event {
        Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
            let ours = key_from(&key, modifiers.shift())?;
            // A focused text field marks every key as handled, but never uses Tab or Escape: those are always ours.
            // Typing, Space and the field's own Enter stay with the field.
            if status == iced::event::Status::Captured && !matches!(ours, Key::Tab { .. } | Key::Escape) {
                return None;
            }
            Some(Input::Key(ours))
        }
        Event::Mouse(iced::mouse::Event::ButtonPressed(_)) => Some(Input::Clicked),
        Event::Window(iced::window::Event::Resized(size)) => Some(Input::Resized(size.width)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_tab_continues_from_the_input_iced_says_is_focused() {
        focus::begin_frame();
        focus::register_input("user");
        focus::register_input("password");
        focus::register_button::<u8>(None);
        let (mut probe, widgets) = TabProbe::begin(false).expect("two inputs");
        assert_eq!(widgets, vec!["user", "password"]);
        assert_eq!(probe.answer("user", true), None, "still waiting for the other input");
        let (found, shift) = probe.answer("password", false).expect("all answered");
        assert_eq!((found, shift), (Some(focus::FocusId(0)), false));
        let mut state = focus::FocusState { current: found };
        assert_eq!(state.handle(Key::Tab { shift: false }), focus::Outcome::Moved(focus::FocusId(1)), "from the username to the password");
        focus::begin_frame();
        focus::register_button::<u8>(None);
        assert!(TabProbe::begin(false).is_none(), "no inputs, no need to ask");
    }

    #[test]
    fn keys_map_to_the_focus_module() {
        assert_eq!(key_from(&IcedKey::Named(Named::Tab), true), Some(Key::Tab { shift: true }));
        assert_eq!(key_from(&IcedKey::Named(Named::Escape), false), Some(Key::Escape));
        assert_eq!(key_from(&IcedKey::Character("a".into()), false), None);
    }

    #[test]
    fn keys_used_by_a_text_field_are_ignored() {
        let press = |k: Named| {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: IcedKey::Named(k),
                modified_key: IcedKey::Named(k),
                physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::default(),
                text: None,
                repeat: false,
            })
        };
        assert_eq!(input_of(press(Named::Enter), iced::event::Status::Ignored), Some(Input::Key(Key::Enter)));
        assert_eq!(input_of(press(Named::Enter), iced::event::Status::Captured), None);
        assert_eq!(input_of(press(Named::Space), iced::event::Status::Captured), None);
        assert_eq!(input_of(press(Named::Tab), iced::event::Status::Captured), Some(Input::Key(Key::Tab { shift: false })), "a focused field never uses Tab");
        assert_eq!(input_of(press(Named::Escape), iced::event::Status::Captured), Some(Input::Key(Key::Escape)));
        assert_eq!(
            input_of(Event::Window(iced::window::Event::Resized(iced::Size::new(800.0, 600.0))), iced::event::Status::Ignored),
            Some(Input::Resized(800.0))
        );
    }
}
