use crate::ui::spinner::Spinner;
use gpui::{Context, Render, Window, prelude::*};

pub struct BasicSpinnerExample;
impl BasicSpinnerExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicSpinnerExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Spinner::new("loading")
    }
}
