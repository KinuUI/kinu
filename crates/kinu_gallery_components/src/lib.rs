pub use kinu_gallery_theme as theme;

#[path = "../../kinu_gallery/src/components/text_view.rs"]
pub mod text_view;
#[path = "../../kinu_gallery/src/components/text_view_anatomy.rs"]
pub mod text_view_anatomy;
#[path = "../../kinu_gallery/src/components/text_view_html.rs"]
pub mod text_view_html;
#[path = "../../kinu_gallery/src/components/text_view_long.rs"]
pub mod text_view_long;
#[path = "../../kinu_gallery/src/components/text_view_compact.rs"]
pub mod text_view_compact;
#[path = "../../kinu_gallery/src/components/text_view_streaming.rs"]
pub mod text_view_streaming;
#[path = "../../kinu_gallery/src/components/text_view_custom.rs"]
pub mod text_view_custom;
#[path = "../../kinu_gallery/src/components/text_view_images.rs"]
pub mod text_view_images;

#[path = "../../kinu_gallery/src/components/color_picker.rs"]
pub mod color_picker;
#[path = "../../kinu_gallery/src/components/color_picker_anatomy.rs"]
pub mod color_picker_anatomy;
#[path = "../../kinu_gallery/src/components/color_picker_popover.rs"]
pub mod color_picker_popover;
#[path = "../../kinu_gallery/src/components/color_picker_swatches.rs"]
pub mod color_picker_swatches;
#[path = "../../kinu_gallery/src/components/color_picker_oklch.rs"]
pub mod color_picker_oklch;
#[path = "../../kinu_gallery/src/components/color_picker_controlled.rs"]
pub mod color_picker_controlled;
#[path = "../../kinu_gallery/src/components/color_picker_removable.rs"]
pub mod color_picker_removable;

#[path = "../../kinu_gallery/src/components/command.rs"]
pub mod command;
#[path = "../../kinu_gallery/src/components/command_anatomy.rs"]
pub mod command_anatomy;
#[path = "../../kinu_gallery/src/components/command_compact.rs"]
pub mod command_compact;
#[path = "../../kinu_gallery/src/components/command_details.rs"]
pub mod command_details;

#[path = "../../kinu_gallery/src/components/date_picker.rs"]
pub mod date_picker;
#[path = "../../kinu_gallery/src/components/date_picker_anatomy.rs"]
pub mod date_picker_anatomy;
#[path = "../../kinu_gallery/src/components/date_picker_auto.rs"]
pub mod date_picker_auto;
#[path = "../../kinu_gallery/src/components/date_picker_booked.rs"]
pub mod date_picker_booked;
#[path = "../../kinu_gallery/src/components/date_picker_compact.rs"]
pub mod date_picker_compact;
#[path = "../../kinu_gallery/src/components/date_picker_ghost.rs"]
pub mod date_picker_ghost;
#[path = "../../kinu_gallery/src/components/date_picker_presets.rs"]
pub mod date_picker_presets;
#[path = "../../kinu_gallery/src/components/date_picker_range.rs"]
pub mod date_picker_range;
#[path = "../../kinu_gallery/src/components/date_picker_stacked.rs"]
pub mod date_picker_stacked;
#[path = "../../kinu_gallery/src/components/date_picker_time.rs"]
pub mod date_picker_time;
#[path = "../../kinu_gallery/src/components/date_picker_time_range.rs"]
pub mod date_picker_time_range;

/// Editable component originals emitted through the same path as CLI installation.
pub mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui/mod.rs"));
}

#[path = "../../kinu_gallery/src/components/anatomy.rs"]
pub mod anatomy;

#[path = "../../kinu_gallery/src/components/checkbox.rs"]
pub mod checkbox;

#[path = "../../kinu_gallery/src/components/checkbox_anatomy.rs"]
pub mod checkbox_anatomy;

#[path = "../../kinu_gallery/src/components/switch.rs"]
pub mod switch;

#[path = "../../kinu_gallery/src/components/tabs.rs"]
pub mod tabs;

#[path = "../../kinu_gallery/src/components/tabs_anatomy.rs"]
pub mod tabs_anatomy;

#[path = "../../kinu_gallery/src/components/radio_group.rs"]
pub mod radio_group;

#[path = "../../kinu_gallery/src/components/radio_group_anatomy.rs"]
pub mod radio_group_anatomy;

#[path = "../../kinu_gallery/src/components/radio_group_compact.rs"]
pub mod radio_group_compact;

#[path = "../../kinu_gallery/src/components/radio_group_disabled.rs"]
pub mod radio_group_disabled;

#[path = "../../kinu_gallery/src/components/button.rs"]
pub mod button;

#[path = "../../kinu_gallery/src/components/button_anatomy.rs"]
pub mod button_anatomy;

#[path = "../../kinu_gallery/src/components/button_compact.rs"]
pub mod button_compact;

#[path = "../../kinu_gallery/src/components/button_disabled.rs"]
pub mod button_disabled;

#[path = "../../kinu_gallery/src/components/button_loading.rs"]
pub mod button_loading;

#[path = "../../kinu_gallery/src/components/badge.rs"]
pub mod badge;

#[path = "../../kinu_gallery/src/components/badge_anatomy.rs"]
pub mod badge_anatomy;

#[path = "../../kinu_gallery/src/components/badge_compact.rs"]
pub mod badge_compact;

#[path = "../../kinu_gallery/src/components/badge_dot.rs"]
pub mod badge_dot;

#[path = "../../kinu_gallery/src/components/tooltip.rs"]
pub mod tooltip;

#[path = "../../kinu_gallery/src/components/tooltip_anatomy.rs"]
pub mod tooltip_anatomy;

#[path = "../../kinu_gallery/src/components/tooltip_sides.rs"]
pub mod tooltip_sides;

#[path = "../../kinu_gallery/src/components/accordion.rs"]
pub mod accordion;

#[path = "../../kinu_gallery/src/components/accordion_anatomy.rs"]
pub mod accordion_anatomy;

#[path = "../../kinu_gallery/src/components/accordion_compact.rs"]
pub mod accordion_compact;

#[path = "../../kinu_gallery/src/components/accordion_disabled.rs"]
pub mod accordion_disabled;

#[path = "../../kinu_gallery/src/components/accordion_grouped.rs"]
pub mod accordion_grouped;

#[path = "../../kinu_gallery/src/components/accordion_multiple.rs"]
pub mod accordion_multiple;

#[path = "../../kinu_gallery/src/components/accordion_trigger_highlight.rs"]
pub mod accordion_trigger_highlight;

#[path = "../../kinu_gallery/src/components/tabs_compact.rs"]
pub mod tabs_compact;

#[path = "../../kinu_gallery/src/components/tabs_disabled.rs"]
pub mod tabs_disabled;

#[path = "../../kinu_gallery/src/components/tabs_icons.rs"]
pub mod tabs_icons;

#[path = "../../kinu_gallery/src/components/tabs_active_label.rs"]
pub mod tabs_active_label;

#[path = "../../kinu_gallery/src/components/card.rs"]
pub mod card;

#[path = "../../kinu_gallery/src/components/card_actions.rs"]
pub mod card_actions;

#[path = "../../kinu_gallery/src/components/card_anatomy.rs"]
pub mod card_anatomy;

#[path = "../../kinu_gallery/src/components/card_compact.rs"]
pub mod card_compact;

#[path = "../../kinu_gallery/src/components/card_dismiss.rs"]
pub mod card_dismiss;

#[path = "../../kinu_gallery/src/components/card_grid.rs"]
pub mod card_grid;

#[path = "../../kinu_gallery/src/components/card_links.rs"]
pub mod card_links;

#[path = "../../kinu_gallery/src/components/card_media.rs"]
pub mod card_media;

#[path = "../../kinu_gallery/src/components/card_outlined.rs"]
pub mod card_outlined;

#[path = "../../kinu_gallery/src/components/switch_compact.rs"]
pub mod switch_compact;

#[path = "../../kinu_gallery/src/components/switch_sharp.rs"]
pub mod switch_sharp;

#[path = "../../kinu_gallery/src/components/switch_disabled.rs"]
pub mod switch_disabled;

#[path = "../../kinu_gallery/src/components/switch_read_only.rs"]
pub mod switch_read_only;

#[path = "../../kinu_gallery/src/components/checkbox_compact.rs"]
pub mod checkbox_compact;

#[path = "../../kinu_gallery/src/components/checkbox_sharp.rs"]
pub mod checkbox_sharp;

#[path = "../../kinu_gallery/src/components/checkbox_disabled.rs"]
pub mod checkbox_disabled;

#[path = "../../kinu_gallery/src/components/card_selected.rs"]
pub mod card_selected;

#[path = "../../kinu_gallery/src/components/tooltip_grouped.rs"]
pub mod tooltip_grouped;

#[path = "../../kinu_gallery/src/components/tooltip_follow_cursor.rs"]
pub mod tooltip_follow_cursor;

#[path = "../../kinu_gallery/src/components/input.rs"]
pub mod input;

#[path = "../../kinu_gallery/src/components/input_anatomy.rs"]
pub mod input_anatomy;

#[path = "../../kinu_gallery/src/components/input_button.rs"]
pub mod input_button;

#[path = "../../kinu_gallery/src/components/input_compact.rs"]
pub mod input_compact;

#[path = "../../kinu_gallery/src/components/input_disabled.rs"]
pub mod input_disabled;

#[path = "../../kinu_gallery/src/components/input_field.rs"]
pub mod input_field;

#[path = "../../kinu_gallery/src/components/input_invalid.rs"]
pub mod input_invalid;

#[path = "../../kinu_gallery/src/components/input_read_only.rs"]
pub mod input_read_only;

#[path = "../../kinu_gallery/src/components/input_sharp.rs"]
pub mod input_sharp;

#[path = "../../kinu_gallery/src/components/input_number.rs"]
pub mod input_number;

#[path = "../../kinu_gallery/src/components/input_number_compact.rs"]
pub mod input_number_compact;

#[path = "../../kinu_gallery/src/components/input_number_disabled.rs"]
pub mod input_number_disabled;

#[path = "../../kinu_gallery/src/components/input_number_read_only.rs"]
pub mod input_number_read_only;

#[path = "../../kinu_gallery/src/components/slider.rs"]
pub mod slider;

#[path = "../../kinu_gallery/src/components/slider_anatomy.rs"]
pub mod slider_anatomy;

#[path = "../../kinu_gallery/src/components/slider_default.rs"]
pub mod slider_default;

#[path = "../../kinu_gallery/src/components/slider_default_disabled.rs"]
pub mod slider_default_disabled;

#[path = "../../kinu_gallery/src/components/slider_default_format.rs"]
pub mod slider_default_format;

#[path = "../../kinu_gallery/src/components/slider_disabled.rs"]
pub mod slider_disabled;

#[path = "../../kinu_gallery/src/components/slider_format.rs"]
pub mod slider_format;

#[path = "../../kinu_gallery/src/components/slider_non_uniform.rs"]
pub mod slider_non_uniform;

#[path = "../../kinu_gallery/src/components/slider_range.rs"]
pub mod slider_range;

#[path = "../../kinu_gallery/src/components/slider_scrubber.rs"]
pub mod slider_scrubber;

#[path = "../../kinu_gallery/src/components/slider_steps.rs"]
pub mod slider_steps;

#[path = "../../kinu_gallery/src/components/slider_value_display.rs"]
pub mod slider_value_display;

#[path = "../../kinu_gallery/src/components/textarea.rs"]
pub mod textarea;

#[path = "../../kinu_gallery/src/components/textarea_anatomy.rs"]
pub mod textarea_anatomy;

#[path = "../../kinu_gallery/src/components/textarea_button.rs"]
pub mod textarea_button;

#[path = "../../kinu_gallery/src/components/textarea_compact.rs"]
pub mod textarea_compact;

#[path = "../../kinu_gallery/src/components/textarea_disabled.rs"]
pub mod textarea_disabled;

#[path = "../../kinu_gallery/src/components/textarea_field.rs"]
pub mod textarea_field;

#[path = "../../kinu_gallery/src/components/textarea_invalid.rs"]
pub mod textarea_invalid;

#[path = "../../kinu_gallery/src/components/dialog_anatomy.rs"]
pub mod dialog_anatomy;

#[path = "../../kinu_gallery/src/components/dialog_basic.rs"]
pub mod dialog_basic;

#[path = "../../kinu_gallery/src/components/dialog_compact.rs"]
pub mod dialog_compact;

#[path = "../../kinu_gallery/src/components/dialog_extra_large.rs"]
pub mod dialog_extra_large;

#[path = "../../kinu_gallery/src/components/dialog_large.rs"]
pub mod dialog_large;

#[path = "../../kinu_gallery/src/components/scroll_area.rs"]
pub mod scroll_area;

#[path = "../../kinu_gallery/src/components/scroll_area_anatomy.rs"]
pub mod scroll_area_anatomy;

#[path = "../../kinu_gallery/src/components/scroll_area_both.rs"]
pub mod scroll_area_both;

#[path = "../../kinu_gallery/src/components/scroll_area_fade.rs"]
pub mod scroll_area_fade;

#[path = "../../kinu_gallery/src/components/scroll_area_horizontal.rs"]
pub mod scroll_area_horizontal;

#[path = "../../kinu_gallery/src/components/field.rs"]
pub mod field;

#[path = "../../kinu_gallery/src/components/field_anatomy.rs"]
pub mod field_anatomy;

#[path = "../../kinu_gallery/src/components/field_checkbox.rs"]
pub mod field_checkbox;

#[path = "../../kinu_gallery/src/components/field_choice.rs"]
pub mod field_choice;

#[path = "../../kinu_gallery/src/components/field_errors.rs"]
pub mod field_errors;

#[path = "../../kinu_gallery/src/components/field_fieldset.rs"]
pub mod field_fieldset;

#[path = "../../kinu_gallery/src/components/field_separator.rs"]
pub mod field_separator;

#[path = "../../kinu_gallery/src/components/field_textarea.rs"]
pub mod field_textarea;

#[path = "../../kinu_gallery/src/components/input_group.rs"]
pub mod input_group;

#[path = "../../kinu_gallery/src/components/input_group_anatomy.rs"]
pub mod input_group_anatomy;

#[path = "../../kinu_gallery/src/components/input_group_compact.rs"]
pub mod input_group_compact;

#[path = "../../kinu_gallery/src/components/input_group_disabled.rs"]
pub mod input_group_disabled;

#[path = "../../kinu_gallery/src/components/input_group_error.rs"]
pub mod input_group_error;

#[path = "../../kinu_gallery/src/components/input_group_multiple.rs"]
pub mod input_group_multiple;

#[path = "../../kinu_gallery/src/components/select.rs"]
pub mod select;

#[path = "../../kinu_gallery/src/components/select_anatomy.rs"]
pub mod select_anatomy;

#[path = "../../kinu_gallery/src/components/select_disabled.rs"]
pub mod select_disabled;

#[path = "../../kinu_gallery/src/components/select_error.rs"]
pub mod select_error;

#[path = "../../kinu_gallery/src/components/select_groups.rs"]
pub mod select_groups;

#[path = "../../kinu_gallery/src/components/select_icons.rs"]
pub mod select_icons;

#[path = "../../kinu_gallery/src/components/select_scrollable.rs"]
pub mod select_scrollable;

#[path = "../../kinu_gallery/src/components/select_variants.rs"]
pub mod select_variants;

#[path = "../../kinu_gallery/src/components/banner.rs"]
pub mod banner;

#[path = "../../kinu_gallery/src/components/banner_actions.rs"]
pub mod banner_actions;

#[path = "../../kinu_gallery/src/components/banner_anatomy.rs"]
pub mod banner_anatomy;

#[path = "../../kinu_gallery/src/components/banner_fixed.rs"]
pub mod banner_fixed;

#[path = "../../kinu_gallery/src/components/banner_icon.rs"]
pub mod banner_icon;

#[path = "../../kinu_gallery/src/components/banner_statuses.rs"]
pub mod banner_statuses;

#[path = "../../kinu_gallery/src/components/banner_sticky.rs"]
pub mod banner_sticky;

#[path = "../../kinu_gallery/src/components/dropdown.rs"]
pub mod dropdown;

#[path = "../../kinu_gallery/src/components/dropdown_anatomy.rs"]
pub mod dropdown_anatomy;

#[path = "../../kinu_gallery/src/components/dropdown_submenus.rs"]
pub mod dropdown_submenus;

#[path = "../../kinu_gallery/src/components/calendar.rs"]
pub mod calendar;

#[path = "../../kinu_gallery/src/components/calendar_anatomy.rs"]
pub mod calendar_anatomy;

#[path = "../../kinu_gallery/src/components/calendar_available.rs"]
pub mod calendar_available;

#[path = "../../kinu_gallery/src/components/calendar_booked.rs"]
pub mod calendar_booked;

#[path = "../../kinu_gallery/src/components/calendar_detail.rs"]
pub mod calendar_detail;

#[path = "../../kinu_gallery/src/components/calendar_range.rs"]
pub mod calendar_range;

#[path = "../../kinu_gallery/src/components/calendar_stacked.rs"]
pub mod calendar_stacked;

#[path = "../../kinu_gallery/src/components/calendar_week_numbers.rs"]
pub mod calendar_week_numbers;

#[path = "../../kinu_gallery/src/components/breadcrumb.rs"]
pub mod breadcrumb;

#[path = "../../kinu_gallery/src/components/breadcrumb_anatomy.rs"]
pub mod breadcrumb_anatomy;

#[path = "../../kinu_gallery/src/components/breadcrumb_collapsed.rs"]
pub mod breadcrumb_collapsed;

#[path = "../../kinu_gallery/src/components/breadcrumb_compact.rs"]
pub mod breadcrumb_compact;

#[path = "../../kinu_gallery/src/components/breadcrumb_dropdown.rs"]
pub mod breadcrumb_dropdown;

#[path = "../../kinu_gallery/src/components/breadcrumb_dropdown_hover.rs"]
pub mod breadcrumb_dropdown_hover;

#[path = "../../kinu_gallery/src/components/breadcrumb_expand.rs"]
pub mod breadcrumb_expand;

#[path = "../../kinu_gallery/src/components/breadcrumb_icons.rs"]
pub mod breadcrumb_icons;

#[path = "../../kinu_gallery/src/components/breadcrumb_long.rs"]
pub mod breadcrumb_long;

#[path = "../../kinu_gallery/src/components/breadcrumb_overflow.rs"]
pub mod breadcrumb_overflow;

#[path = "../../kinu_gallery/src/components/breadcrumb_separator.rs"]
pub mod breadcrumb_separator;

#[path = "../../kinu_gallery/src/components/checkbox_group.rs"]
pub mod checkbox_group;

#[path = "../../kinu_gallery/src/components/checkbox_group_anatomy.rs"]
pub mod checkbox_group_anatomy;

#[path = "../../kinu_gallery/src/components/combobox.rs"]
pub mod combobox;

#[path = "../../kinu_gallery/src/components/combobox_icons.rs"]
pub mod combobox_icons;

#[path = "../../kinu_gallery/src/components/combobox_multiple.rs"]
pub mod combobox_multiple;

#[path = "../../kinu_gallery/src/components/combobox_create.rs"]
pub mod combobox_create;

#[path = "../../kinu_gallery/src/components/combobox_hide_selected.rs"]
pub mod combobox_hide_selected;

#[path = "../../kinu_gallery/src/components/combobox_borderless.rs"]
pub mod combobox_borderless;

#[path = "../../kinu_gallery/src/components/combobox_compact.rs"]
pub mod combobox_compact;

#[path = "../../kinu_gallery/src/components/combobox_clear.rs"]
pub mod combobox_clear;

#[path = "../../kinu_gallery/src/components/combobox_disabled.rs"]
pub mod combobox_disabled;

#[path = "../../kinu_gallery/src/components/combobox_invalid.rs"]
pub mod combobox_invalid;

#[path = "../../kinu_gallery/src/components/combobox_long_list.rs"]
pub mod combobox_long_list;

#[path = "../../kinu_gallery/src/components/combobox_anatomy.rs"]
pub mod combobox_anatomy;

#[cfg(test)]
mod source_contract {
    #[test]
    fn compiled_components_are_exactly_the_cli_emitted_sources() {
        let environment = kinu_cli::SourceEnvironment::new("neutral", "theme", "ui")
            .expect("Flow source environment");
        let sources: &[(&str, Option<&str>, &str, &str)] =
            include!(concat!(env!("OUT_DIR"), "/sources.rs"));
        for (name, kind, path, source) in sources {
            let expected = match kind {
                Some(public) => kinu_cli::component_sources(public, &environment),
                None => kinu_cli::component_sources(name, &environment),
            }.expect("CLI emitted source");
            assert!(
                expected.iter().any(|expected| expected == source),
                "Compiled {path} must be an entire CLI-emitted {name} file"
            );
        }
        assert_eq!(
            sources
                .iter()
                .filter(|(_, kind, path, _)| kind.is_some() && !path.starts_with("utils/"))
                .count(),
            63 // The 62 displayed components and the shared icon module.
        );
        let utilities = sources.iter().filter_map(|(_, public, path, _)| {
            public.filter(|_| path.starts_with("utils/")).map(|name| (name, *path))
        }).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(utilities, std::collections::BTreeSet::from([
            ("scroll-fade", "utils/scroll_fade.rs"),
            ("shimmer", "utils/shimmer.rs"),
        ]));
    }
}

#[path = "../../kinu_gallery/src/components/command_suggestions.rs"]
pub mod command_suggestions;
#[path = "../../kinu_gallery/src/components/command_footer.rs"]
pub mod command_footer;
#[path = "../../kinu_gallery/src/components/command_custom_rows.rs"]
pub mod command_custom_rows;
#[path = "../../kinu_gallery/src/components/command_dialog.rs"]
pub mod command_dialog;
#[path = "../../kinu_gallery/src/components/command_tabs.rs"]
pub mod command_tabs;
#[path = "../../kinu_gallery/src/components/command_filters.rs"]
pub mod command_filters;
#[path = "../../kinu_gallery/src/components/command_filters_tabs.rs"]
pub mod command_filters_tabs;
#[path = "../../kinu_gallery/src/components/command_shortcut.rs"]
pub mod command_shortcut;

#[path = "../../kinu_gallery/src/components/sidebar.rs"]
pub mod sidebar;
#[path = "../../kinu_gallery/src/components/sidebar_floating.rs"]
pub mod sidebar_floating;
#[path = "../../kinu_gallery/src/components/sidebar_inset.rs"]
pub mod sidebar_inset;
#[path = "../../kinu_gallery/src/components/sidebar_right.rs"]
pub mod sidebar_right;
#[path = "../../kinu_gallery/src/components/sidebar_compact.rs"]
pub mod sidebar_compact;
#[path = "../../kinu_gallery/src/components/sidebar_sharp.rs"]
pub mod sidebar_sharp;
#[path = "../../kinu_gallery/src/components/sidebar_peek_hover.rs"]
pub mod sidebar_peek_hover;
#[path = "../../kinu_gallery/src/components/sidebar_peek_click.rs"]
pub mod sidebar_peek_click;
#[path = "../../kinu_gallery/src/components/sidebar_long.rs"]
pub mod sidebar_long;
#[path = "../../kinu_gallery/src/components/sidebar_nesting.rs"]
pub mod sidebar_nesting;
#[path = "../../kinu_gallery/src/components/sidebar_actions.rs"]
pub mod sidebar_actions;
#[path = "../../kinu_gallery/src/components/sidebar_workspace.rs"]
pub mod sidebar_workspace;
#[path = "../../kinu_gallery/src/components/sidebar_dialog.rs"]
pub mod sidebar_dialog;
#[path = "../../kinu_gallery/src/components/sidebar_callout.rs"]
pub mod sidebar_callout;
#[path = "../../kinu_gallery/src/components/sidebar_header_vertical.rs"]
pub mod sidebar_header_vertical;
#[path = "../../kinu_gallery/src/components/sidebar_header_horizontal.rs"]
pub mod sidebar_header_horizontal;
#[path = "../../kinu_gallery/src/components/sidebar_anatomy.rs"]
pub mod sidebar_anatomy;

#[path = "../../kinu_gallery/src/components/sidebar_callout_banner.rs"]
pub mod sidebar_callout_banner;

#[path = "../../kinu_gallery/src/components/sidebar_comparison.rs"]
pub mod sidebar_comparison;

#[path = "../../kinu_gallery/src/components/sidebar_playground.rs"]
pub mod sidebar_playground;

#[path = "../../kinu_gallery/src/components/sidebar_alignment.rs"]
pub mod sidebar_alignment;

#[path = "../../kinu_gallery/src/components/table.rs"]
pub mod table;
#[path = "../../kinu_gallery/src/components/table_empty.rs"]
pub mod table_empty;
#[path = "../../kinu_gallery/src/components/table_anatomy.rs"]
pub mod table_anatomy;

#[path = "../../kinu_gallery/src/components/data_table.rs"]
pub mod data_table;

#[path = "../../kinu_gallery/src/components/data_table_anatomy.rs"]
pub mod data_table_anatomy;

#[path = "../../kinu_gallery/src/components/separator.rs"]
pub mod separator;
#[path = "../../kinu_gallery/src/components/separator_vertical.rs"]
pub mod separator_vertical;
#[path = "../../kinu_gallery/src/components/separator_custom.rs"]
pub mod separator_custom;
#[path = "../../kinu_gallery/src/components/separator_anatomy.rs"]
pub mod separator_anatomy;

#[path = "../../kinu_gallery/src/components/aspect_ratio.rs"]
pub mod aspect_ratio;
#[path = "../../kinu_gallery/src/components/aspect_ratio_anatomy.rs"]
pub mod aspect_ratio_anatomy;

#[path = "../../kinu_gallery/src/components/progress.rs"]
pub mod progress;
#[path = "../../kinu_gallery/src/components/progress_label.rs"]
pub mod progress_label;
#[path = "../../kinu_gallery/src/components/progress_anatomy.rs"]
pub mod progress_anatomy;

#[path = "../../kinu_gallery/src/components/spinner.rs"]
pub mod spinner;

#[path = "../../kinu_gallery/src/components/spinner_sizes.rs"]
pub mod spinner_sizes;

#[path = "../../kinu_gallery/src/components/spinner_anatomy.rs"]
pub mod spinner_anatomy;

#[path = "../../kinu_gallery/src/components/skeleton.rs"]
pub mod skeleton;

#[path = "../../kinu_gallery/src/components/skeleton_text.rs"]
pub mod skeleton_text;

#[path = "../../kinu_gallery/src/components/skeleton_anatomy.rs"]
pub mod skeleton_anatomy;

#[path = "../../kinu_gallery/src/components/label.rs"]
pub mod label;

#[path = "../../kinu_gallery/src/components/label_input.rs"]
pub mod label_input;

#[path = "../../kinu_gallery/src/components/label_disabled.rs"]
pub mod label_disabled;

#[path = "../../kinu_gallery/src/components/label_anatomy.rs"]
pub mod label_anatomy;

#[path = "../../kinu_gallery/src/components/kbd.rs"]
pub mod kbd;

#[path = "../../kinu_gallery/src/components/kbd_group.rs"]
pub mod kbd_group;

#[path = "../../kinu_gallery/src/components/kbd_icons.rs"]
pub mod kbd_icons;

#[path = "../../kinu_gallery/src/components/kbd_anatomy.rs"]
pub mod kbd_anatomy;

#[path = "../../kinu_gallery/src/components/marker.rs"]
pub mod marker;

#[path = "../../kinu_gallery/src/components/marker_icons.rs"]
pub mod marker_icons;

#[path = "../../kinu_gallery/src/components/marker_separator.rs"]
pub mod marker_separator;

#[path = "../../kinu_gallery/src/components/marker_border.rs"]
pub mod marker_border;

#[path = "../../kinu_gallery/src/components/marker_anatomy.rs"]
pub mod marker_anatomy;

#[path = "../../kinu_gallery/src/components/avatar.rs"]
pub mod avatar;

#[path = "../../kinu_gallery/src/components/avatar_sizes.rs"]
pub mod avatar_sizes;

#[path = "../../kinu_gallery/src/components/avatar_fallback.rs"]
pub mod avatar_fallback;

#[path = "../../kinu_gallery/src/components/avatar_anatomy.rs"]
pub mod avatar_anatomy;

#[path = "../../kinu_gallery/src/components/alert.rs"]
pub mod alert;

#[path = "../../kinu_gallery/src/components/alert_action.rs"]
pub mod alert_action;

#[path = "../../kinu_gallery/src/components/alert_destructive.rs"]
pub mod alert_destructive;

#[path = "../../kinu_gallery/src/components/alert_anatomy.rs"]
pub mod alert_anatomy;

#[path = "../../kinu_gallery/src/components/empty.rs"]
pub mod empty;

#[path = "../../kinu_gallery/src/components/empty_anatomy.rs"]
pub mod empty_anatomy;

#[path = "../../kinu_gallery/src/components/toggle.rs"]
pub mod toggle;

#[path = "../../kinu_gallery/src/components/toggle_anatomy.rs"]
pub mod toggle_anatomy;

#[path = "../../kinu_gallery/src/components/toggle_outline.rs"]
pub mod toggle_outline;

#[path = "../../kinu_gallery/src/components/toggle_sizes.rs"]
pub mod toggle_sizes;

#[path = "../../kinu_gallery/src/components/toggle_disabled.rs"]
pub mod toggle_disabled;

#[path = "../../kinu_gallery/src/components/toggle_invalid.rs"]
pub mod toggle_invalid;

#[path = "../../kinu_gallery/src/components/toggle_group.rs"]
pub mod toggle_group;


#[path = "../../kinu_gallery/src/components/toggle_group_outline.rs"]
pub mod toggle_group_outline;

#[path = "../../kinu_gallery/src/components/toggle_group_sizes.rs"]
pub mod toggle_group_sizes;

#[path = "../../kinu_gallery/src/components/toggle_group_vertical.rs"]
pub mod toggle_group_vertical;

#[path = "../../kinu_gallery/src/components/toggle_group_anatomy.rs"]
pub mod toggle_group_anatomy;

#[path = "../../kinu_gallery/src/components/collapsible.rs"]
pub mod collapsible;

#[path = "../../kinu_gallery/src/components/collapsible_anatomy.rs"]
pub mod collapsible_anatomy;

#[path = "../../kinu_gallery/src/components/pagination.rs"]
pub mod pagination;

#[path = "../../kinu_gallery/src/components/pagination_simple.rs"]
pub mod pagination_simple;

#[path = "../../kinu_gallery/src/components/pagination_anatomy.rs"]
pub mod pagination_anatomy;

#[path = "../../kinu_gallery/src/components/resizable.rs"]
pub mod resizable;

#[path = "../../kinu_gallery/src/components/resizable_vertical.rs"]
pub mod resizable_vertical;

#[path = "../../kinu_gallery/src/components/resizable_anatomy.rs"]
pub mod resizable_anatomy;

#[path = "../../kinu_gallery/src/components/popover.rs"]
pub mod popover;

#[path = "../../kinu_gallery/src/components/popover_alignments.rs"]
pub mod popover_alignments;

#[path = "../../kinu_gallery/src/components/popover_anatomy.rs"]
pub mod popover_anatomy;

#[path = "../../kinu_gallery/src/components/hover_card.rs"]
pub mod hover_card;

#[path = "../../kinu_gallery/src/components/hover_card_anatomy.rs"]
pub mod hover_card_anatomy;

#[path = "../../kinu_gallery/src/components/alert_dialog.rs"]
pub mod alert_dialog;

#[path = "../../kinu_gallery/src/components/alert_dialog_anatomy.rs"]
pub mod alert_dialog_anatomy;

#[path = "../../kinu_gallery/src/components/button_group.rs"]
pub mod button_group;

#[path = "../../kinu_gallery/src/components/button_group_vertical.rs"]
pub mod button_group_vertical;

#[path = "../../kinu_gallery/src/components/button_group_separator.rs"]
pub mod button_group_separator;

#[path = "../../kinu_gallery/src/components/button_group_anatomy.rs"]
pub mod button_group_anatomy;

#[path = "../../kinu_gallery/src/components/input_otp.rs"]
pub mod input_otp;

#[path = "../../kinu_gallery/src/components/input_otp_disabled.rs"]
pub mod input_otp_disabled;

#[path = "../../kinu_gallery/src/components/input_otp_anatomy.rs"]
pub mod input_otp_anatomy;

#[path = "../../kinu_gallery/src/components/item.rs"]
pub mod item;

#[path = "../../kinu_gallery/src/components/item_variants.rs"]
pub mod item_variants;

#[path = "../../kinu_gallery/src/components/item_sizes.rs"]
pub mod item_sizes;

#[path = "../../kinu_gallery/src/components/item_anatomy.rs"]
pub mod item_anatomy;

#[path = "../../kinu_gallery/src/components/context_menu.rs"]
pub mod context_menu;

#[path = "../../kinu_gallery/src/components/context_menu_anatomy.rs"]
pub mod context_menu_anatomy;

#[path = "../../kinu_gallery/src/components/drawer.rs"]
pub mod drawer;

#[path = "../../kinu_gallery/src/components/drawer_right.rs"]
pub mod drawer_right;

#[path = "../../kinu_gallery/src/components/drawer_snap_points.rs"]
pub mod drawer_snap_points;

#[path = "../../kinu_gallery/src/components/drawer_anatomy.rs"]
pub mod drawer_anatomy;

#[path = "../../kinu_gallery/src/components/sheet.rs"]
pub mod sheet;

#[path = "../../kinu_gallery/src/components/sheet_sides.rs"]
pub mod sheet_sides;

#[path = "../../kinu_gallery/src/components/sheet_anatomy.rs"]
pub mod sheet_anatomy;

#[path = "../../kinu_gallery/src/components/toast.rs"]
pub mod toast;

#[path = "../../kinu_gallery/src/components/toast_types.rs"]
pub mod toast_types;

#[path = "../../kinu_gallery/src/components/toast_promise.rs"]
pub mod toast_promise;

#[path = "../../kinu_gallery/src/components/toast_anatomy.rs"]
pub mod toast_anatomy;

#[path = "../../kinu_gallery/src/components/bubble.rs"]
pub mod bubble;

#[path = "../../kinu_gallery/src/components/bubble_variants.rs"]
pub mod bubble_variants;

#[path = "../../kinu_gallery/src/components/bubble_alignment.rs"]
pub mod bubble_alignment;

#[path = "../../kinu_gallery/src/components/bubble_reactions.rs"]
pub mod bubble_reactions;

#[path = "../../kinu_gallery/src/components/bubble_anatomy.rs"]
pub mod bubble_anatomy;

#[path = "../../kinu_gallery/src/components/scroll_fade.rs"]
pub mod scroll_fade;

#[path = "../../kinu_gallery/src/components/scroll_fade_short.rs"]
pub mod scroll_fade_short;

#[path = "../../kinu_gallery/src/components/scroll_fade_horizontal.rs"]
pub mod scroll_fade_horizontal;

#[path = "../../kinu_gallery/src/components/scroll_fade_anatomy.rs"]
pub mod scroll_fade_anatomy;

#[path = "../../kinu_gallery/src/components/shimmer.rs"]
pub mod shimmer;

#[path = "../../kinu_gallery/src/components/shimmer_color.rs"]
pub mod shimmer_color;

#[path = "../../kinu_gallery/src/components/shimmer_duration.rs"]
pub mod shimmer_duration;

#[path = "../../kinu_gallery/src/components/shimmer_reverse.rs"]
pub mod shimmer_reverse;

#[path = "../../kinu_gallery/src/components/shimmer_once.rs"]
pub mod shimmer_once;

#[path = "../../kinu_gallery/src/components/shimmer_disabled.rs"]
pub mod shimmer_disabled;

#[path = "../../kinu_gallery/src/components/shimmer_anatomy.rs"]
pub mod shimmer_anatomy;

#[path = "../../kinu_gallery/src/components/editor.rs"]
pub mod editor;
#[path = "../../kinu_gallery/src/components/editor_anatomy.rs"]
pub mod editor_anatomy;
#[path = "../../kinu_gallery/src/components/editor_compact.rs"]
pub mod editor_compact;
#[path = "../../kinu_gallery/src/components/editor_readonly.rs"]
pub mod editor_readonly;
#[path = "../../kinu_gallery/src/components/editor_disabled.rs"]
pub mod editor_disabled;

#[path = "../../kinu_gallery/src/components/editor_language_services.rs"]
pub mod editor_language_services;

#[path = "../../kinu_gallery/src/components/code_block.rs"]
pub mod code_block;

#[path = "../../kinu_gallery/src/components/code_block_header.rs"]
pub mod code_block_header;

#[path = "../../kinu_gallery/src/components/code_block_lines.rs"]
pub mod code_block_lines;

#[path = "../../kinu_gallery/src/components/code_block_diff.rs"]
pub mod code_block_diff;

#[path = "../../kinu_gallery/src/components/code_block_wrap.rs"]
pub mod code_block_wrap;

#[path = "../../kinu_gallery/src/components/code_block_height.rs"]
pub mod code_block_height;

#[path = "../../kinu_gallery/src/components/code_block_compact_destructive.rs"]
pub mod code_block_compact_destructive;

#[path = "../../kinu_gallery/src/components/code_block_anatomy.rs"]
pub mod code_block_anatomy;

#[path = "../../kinu_gallery/src/components/code_block_syntax.rs"]
pub mod code_block_syntax;

#[path = "../../kinu_gallery/src/components/tree.rs"]
pub mod tree;
#[path = "../../kinu_gallery/src/components/tree_anatomy.rs"]
pub mod tree_anatomy;
#[path = "../../kinu_gallery/src/components/tree_icons.rs"]
pub mod tree_icons;
#[path = "../../kinu_gallery/src/components/tree_loading.rs"]
pub mod tree_loading;
#[path = "../../kinu_gallery/src/components/tree_compact.rs"]
pub mod tree_compact;
#[path = "../../kinu_gallery/src/components/tree_disabled.rs"]
pub mod tree_disabled;
#[path = "../../kinu_gallery/src/components/tree_long.rs"]
pub mod tree_long;
#[path = "../../kinu_gallery/src/components/tree_context_menu.rs"]
pub mod tree_context_menu;

#[path = "../../kinu_gallery/src/components/block_editor.rs"]
pub mod block_editor;
#[path = "../../kinu_gallery/src/components/block_editor_compact.rs"]
pub mod block_editor_compact;
#[path = "../../kinu_gallery/src/components/block_editor_anatomy.rs"]
pub mod block_editor_anatomy;

#[path = "../../kinu_gallery/src/components/dock.rs"]
pub mod dock;
#[path = "../../kinu_gallery/src/components/dock_anatomy.rs"]
pub mod dock_anatomy;
