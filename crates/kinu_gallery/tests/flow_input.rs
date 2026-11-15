pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod utils {
        pub use kinu_gallery_components::ui::utils::*;
        pub mod input_surface {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../registry/utils/input_surface.rs"));
            mod tests {
                include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../registry/tests/input_surface.rs"));
            }
        }
    }
    pub mod components {
        pub use kinu_gallery::ui::components::*;
        pub mod input {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../registry/input.rs"));
            mod tests {
                include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../registry/tests/input.rs"));
            }
        }
        pub mod textarea {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../registry/textarea.rs"));
            mod tests {
                include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../registry/tests/textarea.rs"));
            }
        }
    }
}

mod frame_demand {
    use gpui::{Context, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext, Window, div, point, px};
    use kinu_gallery::ui::components::input::Input;
    use std::time::Duration;

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().p(px(20.)).child(Input::new("email", "").w(px(200.)).placeholder("Email"))
        }
    }

    #[gpui::test]
    fn hover_requests_frames_only_until_the_color_transition_settles(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (_, cx) = cx.add_window_view(|_, _| Host);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
        cx.simulate_mouse_move(point(px(50.), px(30.)), None, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.update(|window, cx| window.simulate_next_frame(cx)) > 0);
        cx.executor().advance_clock(Duration::from_millis(81));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| { window.simulate_next_frame(cx); });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
    }
}
