pub fn consumer_names_resolve() -> (&'static str, &'static str, &'static str) {
    (
        std::any::type_name::<gpui::App>(),
        std::any::type_name::<kinu_ui::Input>(),
        std::any::type_name::<fn() -> gpui::Application>(),
    )
}

pub fn platform_entry() -> fn() -> gpui::Application {
    gpui_platform::headless
}
