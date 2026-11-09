{
    let theme = Theme::current(window, cx);
    let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
    let mut base = StyleRefinement::default()
        .w_full()
        .min_w(px(0.))
        .h(px(32.0))
        .rounded(px(theme.radius))
        .bg(if disabled {
            if dark {
                theme.input.opacity(0.8)
            } else {
                theme.input.opacity(0.5)
            }
        } else {
            if dark {
                theme.input.opacity(0.3)
            } else {
                gpui::transparent_black()
            }
        })
        .bg_clip_padding()
        .text_color(theme.foreground)
        .font_family(theme.font_sans.clone())
        .font_weight(gpui::FontWeight(400.))
        .text_size(px(14.0))
        .line_height(relative(10.0 / 7.0));
    base = base
        .px(px(10.0))
        .py(px(4.0))
        .border_1()
        .border_color(gpui::Hsla::from(theme.input));
    let mut focus = StyleRefinement::default().border_color(theme.ring);
    focus = focus
        .outline_width(px(3.0))
        .outline_color(theme.ring.opacity(0.5));
    if invalid {
        let invalid_border = theme.destructive.opacity(if dark { 0.5 } else { 1.0 });
        base = base.border_color(invalid_border);
        focus = focus.border_color(invalid_border);
        let ring = theme.destructive.opacity(if dark { 0.4 } else { 0.2 });
        base = base.outline_width(px(3.0)).outline_color(ring);
        focus = focus.outline_color(ring);
    }
    InputPresentation { base, focus }
}
