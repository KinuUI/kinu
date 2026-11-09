{
    let _ = disabled;
    let theme = Theme::current(window, cx);
    let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
    let mut base = StyleRefinement::default()
        .w_full()
        .min_w(px(0.))
        .h(px(40.0))
        .rounded(px(0.0))
        .bg(if dark {
            gpui::transparent_black()
        } else {
            gpui::transparent_black()
        })
        .bg_clip_padding()
        .text_color(theme.foreground)
        .font_family(theme.font_sans.clone())
        .font_weight(gpui::FontWeight(400.))
        .text_size(px(14.0))
        .line_height(relative(10.0 / 7.0));
    base = base
        .pt(px(4.0 + 1.))
        .pb(px(4.0))
        .pl(px(0.0 + 1.))
        .pr(px(0.0 + 1.))
        .border_b(px(1.))
        .border_color(gpui::Hsla::from(theme.input));
    let mut focus = StyleRefinement::default().border_color(theme.ring);
    if invalid {
        let invalid_border = theme.destructive.opacity(if dark { 0.5 } else { 1.0 });
        base = base.border_color(invalid_border);
        focus = focus.border_color(invalid_border);
    }
    InputPresentation { base, focus }
}
