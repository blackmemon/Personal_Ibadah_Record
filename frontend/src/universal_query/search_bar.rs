//! The search box of every module: shared search component plus debounce and cancellation (in `state.rs`).

use super::state::{Msg, QueryPanel};
use crate::components::search::search;
use crate::components::{Ctx, Element};

pub fn view<'a, M: Clone + 'static>(ctx: &Ctx, panel: &'a QueryPanel, id: &'static str, wrap: impl Fn(Msg) -> M + Copy + 'a) -> Element<'a, M> {
    search(ctx, id, &panel.search, move |t| wrap(Msg::SearchInput(t)), wrap(Msg::SearchNow))
}
