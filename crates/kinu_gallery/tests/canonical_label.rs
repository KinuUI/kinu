pub use kinu_gallery_theme as theme;
pub mod ui { pub use kinu_gallery_components::ui::*; }
use ui::label::LabelUsage;
use gpui::{Context, InteractiveElement, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext, Window, div, point, px};
#[gpui::test]
fn styled_label_uses_native_field_activation_and_disabled_rules(cx: &mut TestAppContext) {
    use crate::ui::{checkbox::Checkbox, label::label};
    use kinu_ui::{CheckState, Field};
    struct Harness {
        state: CheckState,
        disabled: bool,
    }
    impl Render for Harness {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(220.))
                .h(px(24.))
                .debug_selector(|| "label-row".into())
                .child(
                    Field::new(
                        "choice",
                        Checkbox::new("choice-control", self.state)
                            .disabled(self.disabled)
                            .on_change(cx.listener(|this, value: &CheckState, _, cx| {
                                this.state = *value;
                                cx.notify();
                            })),
                    )
                    .label(
                        label(
                            "Accept terms",
                            LabelUsage::Choice,
                            self.disabled,
                            window,
                            cx,
                        )
                        .w(px(200.))
                        .h(px(24.)),
                    )
                    .disabled(self.disabled)
                    .flex()
                    .flex_row()
                    .items_center(),
                )
        }
    }
    cx.update(|cx| theme::install(cx).unwrap());
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        state: CheckState::Unchecked,
        disabled: false,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = cx.debug_bounds("label-row").unwrap();
    let target = bounds.origin + point(px(20.), px(12.));
    cx.simulate_click(target, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.state),
        CheckState::Checked
    );
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.disabled = true;
            cx.notify();
        });
        window.draw(cx).clear(cx);
    });
    cx.simulate_click(target, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.state),
        CheckState::Checked
    );
}
