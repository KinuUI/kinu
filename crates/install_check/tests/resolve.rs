#[test]
fn application_depends_on_the_three_kinu_names() {
    let (app, input, platform) = kinu_install_check::consumer_names_resolve();
    assert!(app.contains("gpui"));
    assert!(input.contains("Input"));
    assert!(platform.contains("Application"));
    let _ = kinu_install_check::platform_entry();
}
