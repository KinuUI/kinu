use super::*;
#[test]
fn appearance_uses_the_field_ladder_without_a_fixed_popup_width() {
    for (size, height) in [(ControlSize::Default, 36.), (ControlSize::Compact, 28.)] {
        let style = ComboboxStyle::new(ComponentTheme {
            size,
            ..crate::verification::tokens()
        });
        let p = appearance(style, ThemeScheme::Light);
        let control = (p.control)(kinu_ui::ComboboxControlState {
            disabled: false,
            invalid: false,
            multiple: false,
            has_chips: false,
        });
        assert_eq!(control.base.size.height, Some(px(height).into()));
        assert_eq!(p.popup.size.width, None);
        assert_eq!(p.scroll_padding, gpui::Edges::all(px(4.)));
    }
}
#[test]
fn disabled_invalid_and_borderless_are_appearance_only() {
    let mut style = ComboboxStyle::new(crate::verification::tokens());
    style.variant = ComboboxVariant::Borderless;
    let p = appearance(style.clone(), ThemeScheme::Dark);
    let control = (p.control)(kinu_ui::ComboboxControlState {
        disabled: true,
        invalid: true,
        multiple: false,
        has_chips: false,
    });
    assert_eq!(control.base.opacity, Some(0.5));
    assert_eq!(
        control.base.box_shadow.as_ref().unwrap()[0].color,
        gpui::Hsla::from((style
            .tokens
            .extras(ThemeScheme::Dark)).destructive)
            .opacity(0.5)
    );
}

#[test]
fn field_ring_does_not_consume_layout_and_only_clear_has_a_hover_fill() {
    for size in [ControlSize::Default, ControlSize::Compact] {
        let tokens = ComponentTheme {
            size,
            ..crate::verification::tokens()
        };
        let p = appearance(ComboboxStyle::new(tokens.clone()), ThemeScheme::Dark);
        let control = (p.control)(kinu_ui::ComboboxControlState {
            disabled: false,
            invalid: false,
            multiple: false,
            has_chips: false,
        });
        assert_eq!(control.base.border_widths.top, Some(px(0.).into()));
        assert_eq!(
            control.base.box_shadow.as_ref().unwrap()[0].spread_radius,
            px(1.)
        );
        assert_eq!(
            p.input.size.height,
            Some(px(if size == ControlSize::Compact { 20. } else { 24. }).into())
        );
        let trigger = action_appearance(ComboboxGlyph::Trigger, &tokens, ThemeScheme::Dark);
        let clear = action_appearance(ComboboxGlyph::Clear, &tokens, ThemeScheme::Dark);
        assert!(trigger.hover.background.is_none());
        assert!(clear.hover.background.is_some());
    }
}

#[test]
fn chips_and_remove_controls_keep_reference_size_and_shape() {
    for (size, height, remove_size) in
        [(ControlSize::Default, 24., 20.), (ControlSize::Compact, 20., 16.)]
    {
        for (shape, chip_radius, remove_radius) in [
            (Shape::Rounded, 6., 4.),
            (Shape::Pill, 9999., 9999.),
            (Shape::Sharp, 1., 1.),
        ] {
            for scheme in [ThemeScheme::Light, ThemeScheme::Dark] {
                let tokens = ComponentTheme {
                    size,
                    shape,
                    ..crate::verification::tokens()
                };
                let p = appearance(ComboboxStyle::new(tokens), scheme);
                assert_eq!(p.chip.size.height, Some(px(height).into()));
                assert_eq!(p.chip.corner_radii.top_left, Some(px(chip_radius).into()));
                assert_eq!(p.chip_remove.size.width, Some(px(remove_size).into()));
                assert_eq!(p.chip_remove.size.height, Some(px(remove_size).into()));
                assert_eq!(
                    p.chip_remove.corner_radii.top_left,
                    Some(px(remove_radius).into())
                );
            }
        }
    }
}
