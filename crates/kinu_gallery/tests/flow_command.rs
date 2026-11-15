pub use kinu_gallery_theme as theme;
#[path = "support/view.rs"]
pub mod verification;
pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::ui::components::*;
        pub mod kbd {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../registry/kbd.rs"));
        }
        pub mod command {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/command.rs"
            ));
            mod tests {
                include!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../registry/tests/command.rs"
                ));
            }
        }
    }
}
#[path = "../src/components/command_anatomy.rs"]
mod anatomy;
#[path = "../src/components/command.rs"]
mod basic;
#[path = "../src/components/command_compact.rs"]
mod compact;
#[path = "../src/components/command_custom_rows.rs"]
mod custom_rows;
#[path = "../src/components/command_details.rs"]
mod details;
#[path = "../src/components/command_dialog.rs"]
mod dialog;
#[path = "../src/components/command_filters.rs"]
mod filters;
#[path = "../src/components/command_filters_tabs.rs"]
mod combined_filters;
#[path = "../src/components/command_footer.rs"]
mod footer;
#[path = "../src/components/command_shortcut.rs"]
mod shortcut;
#[path = "../src/components/command_suggestions.rs"]
mod suggestions;
#[path = "../src/components/command_tabs.rs"]
mod tabs;
fn compiled<V: gpui::Render + 'static>(_: fn(&mut gpui::Context<V>) -> V) {}
#[test]
fn independent_views_compile() {
    compiled(basic::CommandPreview::new);
    compiled(compact::CommandCompactPreview::new);
    compiled(details::CommandDetailsPreview::new);
    compiled(anatomy::FlowCommandAnatomy::new);
    compiled(suggestions::CommandSuggestionsPreview::new);
    compiled(footer::CommandFooterPreview::new);
    compiled(custom_rows::CommandCustomRowsPreview::new);
    compiled(dialog::CommandDialogPreview::new);
    compiled(tabs::CommandTabsPreview::new);
    compiled(filters::CommandFiltersPreview::new);
    compiled(combined_filters::CommandFiltersTabsPreview::new);
    compiled(shortcut::CommandShortcutPreview::new);
}
#[gpui::test]
fn styled_command_tabs_keep_their_accessible_names(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
    });
    let (_, cx) = cx.add_window_view(|_, cx| tabs::CommandTabsPreview::new(cx));
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    verification::draw(cx);
    cx.simulate_click(
        gpui::point(gpui::px(80.), gpui::px(20.)),
        gpui::Modifiers::default(),
    );
    cx.simulate_keystrokes("right");
    verification::draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let mut labels = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .filter(|node| node["aria"]["role"] == "Tab")
            .map(|node| node["aria"]["label"].as_str().unwrap_or("").to_owned())
            .collect::<Vec<_>>();
        labels.sort();
        assert_eq!(labels, ["Actions", "All", "Go to", "Help"]);
        let selected = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["role"] == "Tab" && node["aria"]["selected"] == true)
            .expect("one accepted selected tab");
        assert_eq!(selected["aria"]["label"], "Actions");
    });
}
#[gpui::test]
fn basic_search_has_one_native_input_and_clears_active_descendant_when_empty(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
    });
    let (_, cx) = cx.add_window_view(|_, cx| basic::CommandPreview::new(cx));
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    verification::draw(cx);
    cx.simulate_click(
        gpui::point(gpui::px(80.), gpui::px(20.)),
        gpui::Modifiers::default(),
    );
    cx.simulate_input("not-found-in-the-command-list");
    verification::draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        assert_eq!(
            nodes
                .values()
                .filter(|node| node["aria"]["role"] == "ComboBox")
                .count(),
            1
        );
        assert!(tree["active_descendant_focus"].is_null());
    });
}

#[gpui::test]
#[ignore = "Manual CPU-side interaction timing; excludes native presentation"]
fn profile_command_interactions(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| { theme::install(cx).unwrap(); cx.set_reduce_motion(true); });
    let (_, cx) = cx.add_window_view(|_, cx| basic::CommandPreview::new(cx));
    cx.simulate_resize(gpui::size(gpui::px(540.), gpui::px(500.)));
    verification::draw(cx);
    cx.simulate_click(gpui::point(gpui::px(80.), gpui::px(20.)), gpui::Modifiers::default());
    for operation in ["input", "hover", "scroll"] {
        let mut samples = Vec::new();
        for index in 0..32 {
            let started = std::time::Instant::now();
            match operation {
                "input" => { cx.simulate_keystrokes("cmd-a"); cx.simulate_input(if index % 2 == 0 { "support" } else { "" }); }
                "hover" => cx.simulate_mouse_move(gpui::point(gpui::px(100.), gpui::px(if index % 2 == 0 { 80. } else { 120. })), None, gpui::Modifiers::default()),
                "scroll" => cx.simulate_event(gpui::ScrollEvent {
                    position: gpui::point(gpui::px(200.), gpui::px(200.)),
                    delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(if index % 2 == 0 { -8. } else { 8. }))),
                    modifiers: gpui::Modifiers::default(), touch_phase: gpui::TouchPhase::Moved, source: gpui::ScrollSource::Pointer,
                }),
                _ => unreachable!(),
            }
            cx.update(|window, cx| window.draw(cx).clear(cx));
            samples.push(started.elapsed().as_secs_f64() * 1000.);
        }
        samples.sort_by(f64::total_cmp);
        eprintln!("COMMAND_INTERACTION operation={operation} p50={:.3}ms p95={:.3}ms", samples[16], samples[30]);
    }
}
