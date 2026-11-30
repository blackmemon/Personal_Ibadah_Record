//! The one shared keyboard-focus module.
//!
//! Iced 0.14 gives keyboard focus only to text inputs, so every shared component registers itself here
//! while the screen's `view` runs. The registry keeps the ordered list of focusable controls of the
//! current frame; Tab and Shift+Tab move through it, Enter and Space activate the focused control,
//! and overlays (dialog, drawer, menu) trap focus while they are open.
//!
//! The registry is per thread. WebAssembly in the browser has one UI thread, so it is effectively global.
//! Screens never build their own focus handling.

use std::any::Any;
use std::cell::RefCell;

/// Position of a focusable control in the current frame (stable while the screen's structure is).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FocusId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Tab { shift: bool },
    Enter,
    Space,
    Escape,
    ArrowUp,
    ArrowDown,
}

enum Kind {
    Button(Option<Box<dyn Any>>),
    /// A text input; the string is the widget id used to give it real keyboard focus.
    Input(&'static str),
}

struct Entry {
    kind: Kind,
    trap: Option<u32>,
}

#[derive(Default)]
struct Registry {
    entries: Vec<Entry>,
    /// The innermost open trap (overlay) of this frame, if any.
    current_trap: Option<u32>,
    next_trap: u32,
    /// What Escape sends for the overlay that is open.
    dismiss: Option<Box<dyn Any>>,
}

thread_local! {
    static REGISTRY: RefCell<Registry> = RefCell::new(Registry::default());
}

/// Called once at the top of every `view`.
pub fn begin_frame() {
    REGISTRY.with(|r| *r.borrow_mut() = Registry::default());
}

/// Register a button. `on_press` is kept so Enter and Space can activate it without any screen code.
pub fn register_button<M: Clone + 'static>(on_press: Option<&M>) -> FocusId {
    REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        let trap = r.current_trap;
        r.entries.push(Entry { kind: Kind::Button(on_press.map(|m| Box::new(m.clone()) as Box<dyn Any>)), trap });
        FocusId(r.entries.len() as u32 - 1)
    })
}

pub fn register_input(widget_id: &'static str) -> FocusId {
    REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        let trap = r.current_trap;
        r.entries.push(Entry { kind: Kind::Input(widget_id), trap });
        FocusId(r.entries.len() as u32 - 1)
    })
}

/// Everything registered until `end_trap` belongs to an overlay that keeps the focus inside.
pub fn begin_trap() {
    REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        r.next_trap += 1;
        r.current_trap = Some(r.next_trap);
    });
}

pub fn end_trap() {
    REGISTRY.with(|r| r.borrow_mut().current_trap = None);
}

/// The overlay host tells the registry what closing the overlay means.
pub fn register_dismiss<M: Clone + 'static>(message: &M) {
    REGISTRY.with(|r| r.borrow_mut().dismiss = Some(Box::new(message.clone())));
}

pub fn dismiss<M: Clone + 'static>() -> Option<M> {
    REGISTRY.with(|r| r.borrow().dismiss.as_ref().and_then(|d| d.downcast_ref::<M>().cloned()))
}

/// Focusable ids in order. While an overlay is open only its own controls are reachable.
pub fn order() -> Vec<FocusId> {
    REGISTRY.with(|r| {
        let r = r.borrow();
        let top = r.entries.iter().filter_map(|e| e.trap).max();
        r.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| match top {
                Some(t) => e.trap == Some(t),
                None => e.trap.is_none(),
            })
            .map(|(i, _)| FocusId(i as u32))
            .collect()
    })
}

/// The message a button would send when pressed.
pub fn activation<M: Clone + 'static>(id: FocusId) -> Option<M> {
    REGISTRY.with(|r| {
        let r = r.borrow();
        match &r.entries.get(id.0 as usize)?.kind {
            Kind::Button(Some(any)) => any.downcast_ref::<M>().cloned(),
            _ => None,
        }
    })
}

/// The widget id when this focus target is a text input.
pub fn input_widget(id: FocusId) -> Option<&'static str> {
    REGISTRY.with(|r| match r.borrow().entries.get(id.0 as usize)?.kind {
        Kind::Input(w) => Some(w),
        _ => None,
    })
}

/// Text inputs of the current frame (in order) with their widget ids.
pub fn inputs() -> Vec<(FocusId, &'static str)> {
    let in_order = order();
    in_order.into_iter().filter_map(|id| input_widget(id).map(|w| (id, w))).collect()
}

pub fn id_of_input(widget: &str) -> Option<FocusId> {
    inputs().into_iter().find(|(_, w)| *w == widget).map(|(id, _)| id)
}

pub fn has_overlay() -> bool {
    REGISTRY.with(|r| r.borrow().entries.iter().any(|e| e.trap.is_some()))
}

/// What the keyboard handler decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Moved(FocusId),
    Activate(FocusId),
    /// Escape: close the top overlay.
    CloseOverlay,
}

/// Focus state owned by the application.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FocusState {
    pub current: Option<FocusId>,
}

impl FocusState {
    pub fn handle(&mut self, key: Key) -> Outcome {
        let order = order();
        match key {
            Key::Escape => {
                if has_overlay() {
                    self.current = None;
                    Outcome::CloseOverlay
                } else {
                    Outcome::Nothing
                }
            }
            Key::Tab { shift } => {
                if order.is_empty() {
                    return Outcome::Nothing;
                }
                let pos = self.current.and_then(|c| order.iter().position(|o| *o == c));
                let next = match (pos, shift) {
                    (None, false) => 0,
                    (None, true) => order.len() - 1,
                    (Some(p), false) => (p + 1) % order.len(),
                    (Some(p), true) => (p + order.len() - 1) % order.len(),
                };
                self.current = Some(order[next]);
                Outcome::Moved(order[next])
            }
            Key::Enter | Key::Space => match self.current {
                Some(c) if order.contains(&c) && input_widget(c).is_none() => Outcome::Activate(c),
                _ => Outcome::Nothing,
            },
            Key::ArrowUp | Key::ArrowDown => Outcome::Nothing,
        }
    }

    /// After a click the focus follows the pointer's target: drop the keyboard focus.
    pub fn clear(&mut self) {
        self.current = None;
    }

    /// Opening an overlay moves focus into it; closing returns it to the opener.
    pub fn enter_overlay(&mut self) -> Option<FocusId> {
        let opener = self.current;
        self.current = None;
        opener
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    enum Msg {
        A,
        B,
        Close,
    }

    fn frame() {
        begin_frame();
        register_button(Some(&Msg::A));
        register_input("name");
        register_button(Some(&Msg::B));
    }

    #[test]
    fn tab_cycles_forward_and_backward() {
        frame();
        let mut f = FocusState::default();
        assert_eq!(f.handle(Key::Tab { shift: false }), Outcome::Moved(FocusId(0)));
        assert_eq!(f.handle(Key::Tab { shift: false }), Outcome::Moved(FocusId(1)));
        assert_eq!(f.handle(Key::Tab { shift: false }), Outcome::Moved(FocusId(2)));
        assert_eq!(f.handle(Key::Tab { shift: false }), Outcome::Moved(FocusId(0)), "wraps around");
        assert_eq!(f.handle(Key::Tab { shift: true }), Outcome::Moved(FocusId(2)), "shift goes back");
    }

    #[test]
    fn enter_and_space_activate_buttons_with_their_own_message() {
        frame();
        let mut f = FocusState { current: Some(FocusId(2)) };
        assert_eq!(f.handle(Key::Enter), Outcome::Activate(FocusId(2)));
        assert_eq!(activation::<Msg>(FocusId(2)), Some(Msg::B));
        assert_eq!(activation::<Msg>(FocusId(0)), Some(Msg::A));
        assert_eq!(activation::<String>(FocusId(0)), None, "wrong type is not a message");
        f.current = Some(FocusId(1));
        assert_eq!(f.handle(Key::Space), Outcome::Nothing, "text inputs keep their own keys");
        assert_eq!(input_widget(FocusId(1)), Some("name"));
        f.current = None;
        assert_eq!(f.handle(Key::Enter), Outcome::Nothing);
    }

    #[test]
    fn disabled_buttons_do_not_activate() {
        begin_frame();
        register_button::<Msg>(None);
        let mut f = FocusState { current: Some(FocusId(0)) };
        assert_eq!(f.handle(Key::Enter), Outcome::Activate(FocusId(0)));
        assert_eq!(activation::<Msg>(FocusId(0)), None, "nothing to send");
    }

    #[test]
    fn overlays_trap_focus_and_escape_closes_them() {
        begin_frame();
        register_button(Some(&Msg::A));
        register_button(Some(&Msg::B));
        begin_trap();
        register_button(Some(&Msg::Close));
        register_input("field");
        end_trap();
        register_dismiss(&Msg::Close);
        assert_eq!(dismiss::<Msg>(), Some(Msg::Close));
        let mut f = FocusState::default();
        assert_eq!(f.handle(Key::Tab { shift: false }), Outcome::Moved(FocusId(2)));
        assert_eq!(f.handle(Key::Tab { shift: false }), Outcome::Moved(FocusId(3)));
        assert_eq!(f.handle(Key::Tab { shift: false }), Outcome::Moved(FocusId(2)), "never leaves the overlay");
        assert_eq!(f.handle(Key::Escape), Outcome::CloseOverlay);
        begin_frame();
        register_button(Some(&Msg::A));
        assert_eq!(f.handle(Key::Escape), Outcome::Nothing, "nothing to close");
    }

    #[test]
    fn nested_overlays_keep_focus_in_the_innermost() {
        begin_frame();
        register_button(Some(&Msg::A));
        begin_trap();
        register_button(Some(&Msg::B));
        end_trap();
        begin_trap();
        register_button(Some(&Msg::Close));
        end_trap();
        assert_eq!(order(), vec![FocusId(2)]);
    }
}
