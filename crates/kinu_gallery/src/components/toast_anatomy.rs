use crate::ui::toast::{ToastManager, toast_motion, toaster};
use gpui::{App, AppContext, IntoElement, Window};
pub fn anatomy(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let manager = cx.new(|cx| ToastManager::new(toast_motion(cx)));
    toaster("toaster", manager, window, cx)
}
