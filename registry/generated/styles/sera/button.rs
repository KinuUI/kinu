{
    let ButtonState {
        invalid,
        expanded,
        popup,
        start_icon,
        end_icon,
    } = state;
    let theme = Theme::current(window, cx);
    let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
    let clear = gpui::transparent_black();
    let base = StyleRefinement::default()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(clear)
        .bg_clip_padding()
        .rounded(px(theme.radius))
        .text_color(theme.foreground)
        .font_family(theme.font_sans.clone())
        .font_weight(gpui::FontWeight(600.0))
        .letter_spacing(px(0.0))
        .whitespace_nowrap();
    let base = base.uppercase();
    let (mut base, icon_size, group_radius) = match size {
        ButtonSize::Default => {
            let mut sized = base
                .h(px(40.0))
                .gap(px(6.0))
                .px(px(24.0))
                .text_size(px(12.0))
                .line_height(gpui::relative(4.0 / 3.0))
                .letter_spacing(px(12.0 * 0.1))
                .rounded(px(theme.radius * 0.0));
            if start_icon {
                sized = sized.pl(px(16.0));
            }
            if end_icon {
                sized = sized.pr(px(16.0));
            }
            (sized, 14.0, theme.radius * 0.0)
        }
        ButtonSize::Xs => {
            let mut sized = base
                .h(px(28.0))
                .gap(px(4.0))
                .px(px(12.0))
                .text_size(px(12.0))
                .line_height(gpui::relative(4.0 / 3.0))
                .letter_spacing(px(12.0 * 0.1))
                .rounded(px(theme.radius * 0.0));
            if start_icon {
                sized = sized.pl(px(8.0));
            }
            if end_icon {
                sized = sized.pr(px(8.0));
            }
            (sized, 12.0, theme.radius * 0.0)
        }
        ButtonSize::Sm => {
            let mut sized = base
                .h(px(36.0))
                .gap(px(4.0))
                .px(px(16.0))
                .text_size(px(12.0))
                .line_height(gpui::relative(4.0 / 3.0))
                .letter_spacing(px(12.0 * 0.1))
                .rounded(px(theme.radius * 0.0));
            if start_icon {
                sized = sized.pl(px(12.0));
            }
            if end_icon {
                sized = sized.pr(px(12.0));
            }
            (sized, 14.0, theme.radius * 0.0)
        }
        ButtonSize::Lg => {
            let mut sized = base
                .h(px(44.0))
                .gap(px(6.0))
                .px(px(32.0))
                .text_size(px(12.0))
                .line_height(gpui::relative(4.0 / 3.0))
                .letter_spacing(px(12.0 * 0.1))
                .rounded(px(theme.radius * 0.0));
            if start_icon {
                sized = sized.pl(px(20.0));
            }
            if end_icon {
                sized = sized.pr(px(20.0));
            }
            (sized, 14.0, theme.radius * 0.0)
        }
        ButtonSize::Icon => {
            let mut sized = base
                .size(px(40.0))
                .gap(px(0.0))
                .px(px(0.0))
                .text_size(px(12.0))
                .line_height(gpui::relative(4.0 / 3.0))
                .letter_spacing(px(12.0 * 0.1))
                .rounded(px(theme.radius * 0.0));
            if start_icon {
                sized = sized.pl(px(0.0));
            }
            if end_icon {
                sized = sized.pr(px(0.0));
            }
            (sized, 14.0, theme.radius * 0.0)
        }
        ButtonSize::IconXs => {
            let mut sized = base
                .size(px(28.0))
                .gap(px(0.0))
                .px(px(0.0))
                .text_size(px(12.0))
                .line_height(gpui::relative(4.0 / 3.0))
                .letter_spacing(px(12.0 * 0.1))
                .rounded(px(theme.radius * 0.0));
            if start_icon {
                sized = sized.pl(px(0.0));
            }
            if end_icon {
                sized = sized.pr(px(0.0));
            }
            (sized, 12.0, theme.radius * 0.0)
        }
        ButtonSize::IconSm => {
            let mut sized = base
                .size(px(36.0))
                .gap(px(0.0))
                .px(px(0.0))
                .text_size(px(12.0))
                .line_height(gpui::relative(4.0 / 3.0))
                .letter_spacing(px(12.0 * 0.1))
                .rounded(px(theme.radius * 0.0));
            if start_icon {
                sized = sized.pl(px(0.0));
            }
            if end_icon {
                sized = sized.pr(px(0.0));
            }
            (sized, 14.0, theme.radius * 0.0)
        }
        ButtonSize::IconLg => {
            let mut sized = base
                .size(px(44.0))
                .gap(px(0.0))
                .px(px(0.0))
                .text_size(px(12.0))
                .line_height(gpui::relative(4.0 / 3.0))
                .letter_spacing(px(12.0 * 0.1))
                .rounded(px(theme.radius * 0.0));
            if start_icon {
                sized = sized.pl(px(0.0));
            }
            if end_icon {
                sized = sized.pr(px(0.0));
            }
            (sized, 14.0, theme.radius * 0.0)
        }
    };
    let mut hover = StyleRefinement::default();
    let mut focus = StyleRefinement::default()
        .border_color(theme.ring)
        .outline_width(px(2.0))
        .outline_color(theme.ring.opacity(0.3));
    let active = if popup {
        StyleRefinement::default()
    } else {
        StyleRefinement::default().translate_y(px(1.))
    };
    match variant {
        ButtonVariant::Default => {
            base = base.bg(theme.primary).text_color(theme.primary_foreground);
            hover = hover.bg(theme.primary.opacity(0.8));
        }
        ButtonVariant::Secondary => {
            base = base
                .bg(theme.secondary)
                .text_color(theme.secondary_foreground);
            hover = hover.bg(theme.secondary_hover());
        }
        ButtonVariant::Outline => {
            base = base
                .border_color(theme.border)
                .bg(if dark { clear } else { clear });
            hover = hover
                .bg(if dark {
                    theme.input.opacity(0.3)
                } else {
                    theme.muted.into()
                })
                .text_color(theme.foreground);
            if expanded {
                base = base.bg(theme.muted).text_color(theme.foreground);
            }
        }
        ButtonVariant::Ghost => {
            hover = hover
                .bg(if dark {
                    theme.muted.opacity(0.5)
                } else {
                    theme.muted.into()
                })
                .text_color(theme.foreground);
            if expanded {
                base = base.bg(theme.muted).text_color(theme.foreground);
            }
        }
        ButtonVariant::Destructive => {
            base = base
                .bg(theme.destructive.opacity(if dark { 0.2 } else { 0.1 }))
                .text_color(theme.destructive);
            hover = hover.bg(theme.destructive.opacity(if dark { 0.3 } else { 0.2 }));
            focus = focus
                .border_color(theme.destructive.opacity(0.4))
                .outline_color(theme.destructive.opacity(if dark { 0.4 } else { 0.2 }));
        }
        ButtonVariant::Link => {
            base = base.text_color(theme.primary);
            hover = hover.underline();
            base = base.underline();
        }
    }
    if let Some(group) = window.element_context::<ButtonGroupPosition>() {
        let radius = px(group_radius);
        if group.vertical {
            base = base
                .rounded_tl(if group.first { radius } else { px(0.) })
                .rounded_tr(if group.first { radius } else { px(0.) })
                .rounded_bl(if group.last { radius } else { px(0.) })
                .rounded_br(if group.last { radius } else { px(0.) });
            if !group.first {
                base = base.border_t(px(0.));
            }
        } else {
            base = base
                .rounded_tl(if group.first { radius } else { px(0.) })
                .rounded_bl(if group.first { radius } else { px(0.) })
                .rounded_tr(if group.last { radius } else { px(0.) })
                .rounded_br(if group.last { radius } else { px(0.) });
            if !group.first {
                base = base.border_l(px(0.));
            }
        }
    }
    if invalid {
        let ring = theme.destructive.opacity(if dark { 0.4 } else { 0.2 });
        base = base
            .border_color(theme.destructive.opacity(if dark { 0.5 } else { 1. }))
            .outline_width(px(2.0))
            .outline_color(ring);
        focus = focus.outline_color(ring);
    }
    ButtonPresentation {
        base,
        hover,
        focus,
        active,
        icon_size,
    }
}
