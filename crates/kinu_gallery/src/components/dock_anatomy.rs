use crate::ui::dock::{DockState, dock};
use gpui::{App, Entity, IntoElement, Styled, Window};

pub fn workspace(state: &Entity<DockState>, window: &Window, cx: &App) -> impl IntoElement {
    dock(state, window, cx).size_full()
}
