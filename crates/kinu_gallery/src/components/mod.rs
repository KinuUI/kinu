pub use kinu_gallery_components::{table, table_empty, table_anatomy, data_table, data_table_anatomy};
pub use kinu_gallery_components::{sidebar_playground, sidebar_callout_banner, sidebar_alignment, sidebar_comparison};
pub use kinu_gallery_components::{sidebar, sidebar_floating, sidebar_inset, sidebar_peek_hover, sidebar_peek_click, sidebar_nesting, sidebar_actions, sidebar_dialog, sidebar_callout, sidebar_header_vertical, sidebar_header_horizontal};
pub use kinu_gallery_components::{color_picker, color_picker_anatomy, color_picker_popover, color_picker_swatches, color_picker_oklch, color_picker_controlled, color_picker_removable};
pub use crate::components::tokens;
pub use kinu_gallery_components::{command, command_anatomy, command_compact, command_details};
pub use kinu_gallery_components::{command_custom_rows, command_dialog, command_footer, command_suggestions};
pub use kinu_gallery_components::command_tabs;
pub use kinu_gallery_components::command_filters;
pub use kinu_gallery_components::command_filters_tabs;
pub use kinu_gallery_components::command_shortcut;
pub use kinu_gallery_components::anatomy;
pub use kinu_gallery_components::checkbox;
pub use kinu_gallery_components::checkbox_anatomy;
pub use kinu_gallery_components::date_picker_auto;
pub use kinu_gallery_components::date_picker_range;
pub use kinu_gallery_components::switch;
pub use kinu_gallery_components::tabs;
pub use kinu_gallery_components::tabs_anatomy;
pub use kinu_gallery_components::{
    date_picker, date_picker_anatomy, date_picker_compact, date_picker_ghost,
};
pub use kinu_gallery_components::{date_picker_booked, date_picker_presets};
pub use kinu_gallery_components::{date_picker_stacked, date_picker_time, date_picker_time_range};

use super::{ApiEntry, ComponentDocs, PreviewDefinition, PreviewFrame, preview_view};

pub use kinu_gallery_components::{text_view, text_view_html, text_view_compact, text_view_long, text_view_streaming, text_view_custom, text_view_images};

pub(super) fn text_view_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add text-view"), manual: Some("component-text-view"),
        summary: "Render Markdown and HTML with the project's typography, theme, tables, and code blocks.",
        guidelines: &["Retain TextViewState and update source with set_text or push_str outside rendering.", "Use viewport_height for long documents. Register syntax languages once on the state."],
        anatomy: include_str!("text_view_anatomy.rs"),
        api: &[
            ApiEntry { name: "TextView::new(&state)", value_type: "TextView", default: "Required", description: "Presents an application-owned formatted document." },
            ApiEntry { name: "viewport_height", value_type: "Pixels", default: "Natural height", description: "Uses a virtualized, scrollable viewport." },
            ApiEntry { name: "size", value_type: "ControlSize", default: "Theme", description: "Selects the default or compact type scale and spacing." },
            ApiEntry { name: "render_node", value_type: "Node renderer", default: "Native content", description: "Embeds native application controls in selected document nodes." },
            ApiEntry { name: "on_link_click", value_type: "Link handler", default: "Open URL", description: "Handles a document link in the application." },
        ],
        example: None,
        previews: &[
            PreviewDefinition { frame: PreviewFrame::Standard, id: "main-preview", title: "Markdown", description: "", max_width: 640., source: include_str!("text_view.rs"),
                create: |window, cx| window.use_keyed_state("component-text-view", cx, |_, cx| text_view::TextViewPreview::new(cx)).into() },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "text-view-html", title: "HTML", description: "", max_width: 640., source: include_str!("text_view_html.rs"),
                create: |window, cx| window.use_keyed_state("component-text-view-html", cx, |_, cx| text_view_html::HtmlPreview::new(cx)).into() },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "text-view-compact", title: "Compact", description: "", max_width: 640., source: include_str!("text_view_compact.rs"),
                create: |window, cx| window.use_keyed_state("component-text-view-compact", cx, |_, cx| text_view_compact::CompactPreview::new(cx)).into() },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "text-view-long", title: "Long document", description: "", max_width: 640., source: include_str!("text_view_long.rs"),
                create: |window, cx| window.use_keyed_state("component-text-view-long", cx, |_, cx| text_view_long::LongDocumentPreview::new(cx)).into() },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "text-view-streaming", title: "Streaming", description: "", max_width: 640., source: include_str!("text_view_streaming.rs"),
                create: |window, cx| window.use_keyed_state("component-text-view-streaming", cx, |_, cx| text_view_streaming::StreamingPreview::new(cx)).into() },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "text-view-custom", title: "Custom nodes", description: "", max_width: 640., source: include_str!("text_view_custom.rs"),
                create: |window, cx| window.use_keyed_state("component-text-view-custom", cx, |_, cx| text_view_custom::CustomNodePreview::new(cx)).into() },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "text-view-images", title: "Images", description: "", max_width: 240., source: include_str!("text_view_images.rs"),
                create: |window, cx| window.use_keyed_state("component-text-view-images", cx, |_, cx| text_view_images::ImagePreview::new(cx)).into() },
        ],
    }
}

pub(super) fn color_picker_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add color-picker"),
        manual: Some("component-color-picker"),
        summary: "Choose a color with HEX, RGB, HSL, and OKLCH formats, transparency, and optional swatches.",
        guidelines: &[
            "Keep the color value, format, and popup state in your application.",
            "Use an inline panel or a popover to fit the surrounding interface.",
        ],
        anatomy: include_str!("color_picker_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "color_picker(id, value, format, format_open, style, window, cx)",
                value_type: "kinu_ui::ColorPicker",
                default: "Required",
                description: "Presents the controlled color picker with editable styling.",
            },
            ApiEntry {
                name: "on_change",
                value_type: "Fn(&ColorPickerChange, &mut Window, &mut App)",
                default: "None",
                description: "Receives proposed color and format changes.",
            },
            ApiEntry {
                name: "on_format_open_change",
                value_type: "Fn(&bool, &mut Window, &mut App)",
                default: "None",
                description: "Receives requests to open or close the format menu.",
            },
            ApiEntry {
                name: "swatches",
                value_type: "Vec<ColorPickerSwatch>",
                default: "Empty",
                description: "Offers named colors for selection below the panel.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Default",
                description: "",
                max_width: 360.,
                source: include_str!("color_picker.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-color-picker",
                        color_picker::ColorPickerPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "color-picker-popover",
                title: "Popover",
                description: "",
                max_width: 360.,
                source: include_str!("color_picker_popover.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-color-picker-popover",
                        color_picker_popover::ColorPickerPopoverPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "color-picker-swatches",
                title: "With Swatches",
                description: "",
                max_width: 360.,
                source: include_str!("color_picker_swatches.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-color-picker-swatches",
                        color_picker_swatches::ColorPickerSwatchesPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "color-picker-oklch",
                title: "OKLCH Format",
                description: "",
                max_width: 360.,
                source: include_str!("color_picker_oklch.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-color-picker-oklch",
                        color_picker_oklch::ColorPickerOklchPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "color-picker-controlled",
                title: "Controlled",
                description: "",
                max_width: 360.,
                source: include_str!("color_picker_controlled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-color-picker-controlled",
                        color_picker_controlled::ColorPickerControlledPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "color-picker-removable",
                title: "Removable Trigger",
                description: "",
                max_width: 360.,
                source: include_str!("color_picker_removable.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-color-picker-removable",
                        color_picker_removable::ColorPickerRemovablePreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub(super) fn date_picker_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add date-picker"),
        manual: Some("component-date-picker"),
        summary: "Choose a date from a calendar popup.",
        guidelines: &[
            "Keep the selected date, displayed month, and open state in your application.",
            "Apply selection, month, and open requests through the native callbacks.",
        ],
        anatomy: include_str!("date_picker_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "date_picker(id, selected, month, today, open, style, window, cx)",
                value_type: "kinu_ui::DatePicker",
                default: "Required",
                description: "Decorates the controlled native date picker with editable presentation.",
            },
            ApiEntry {
                name: "date_picker_value(id, value, month, today, open, style, window, cx)",
                value_type: "kinu_ui::DatePicker",
                default: "Required for ranges",
                description: "Accepts a single date or range through CalendarValue.",
            },
            ApiEntry {
                name: "on_value_change",
                value_type: "Callback",
                default: "None",
                description: "Receives single-date and completed-range requests; Escape cancels an unfinished range.",
            },
            ApiEntry {
                name: "DatePickerStyle::variant",
                value_type: "DatePickerVariant",
                default: "Outline",
                description: "Selects Outline or Ghost trigger presentation.",
            },
            ApiEntry {
                name: "DatePickerStyle::presets",
                value_type: "Vec<DatePickerPreset>",
                default: "Empty",
                description: "Offers complete date-range shortcuts while keeping the calendar open.",
            },
            ApiEntry {
                name: "DatePickerStyle::time",
                value_type: "Option<DatePickerTimeStyle>",
                default: "None",
                description: "Adds controlled single or ranged wall-clock values with explicit formatting and layout.",
            },
            ApiEntry {
                name: "on_time_change",
                value_type: "Callback",
                default: "None",
                description: "Receives validated time requests; moving a range start preserves its duration within the same day.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Single",
                description: "",
                max_width: 360.,
                source: include_str!("date_picker.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-date-picker",
                        date_picker::DatePickerPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "date-picker-ghost",
                title: "Ghost",
                description: "",
                max_width: 360.,
                source: include_str!("date_picker_ghost.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-date-picker-ghost",
                        date_picker_ghost::DatePickerGhostPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "date-picker-compact",
                title: "Compact",
                description: "",
                max_width: 360.,
                source: include_str!("date_picker_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-date-picker-compact",
                        date_picker_compact::DatePickerCompactPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "date-picker-range",
                title: "Range",
                description: "",
                max_width: 480.,
                source: include_str!("date_picker_range.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-date-picker-range",
                        date_picker_range::DatePickerRangePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "date-picker-presets",
                title: "Presets",
                description: "",
                max_width: 480.,
                source: include_str!("date_picker_presets.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-date-picker-presets",
                        date_picker_presets::DatePickerPresetsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "date-picker-booked",
                title: "Booking",
                description: "",
                max_width: 480.,
                source: include_str!("date_picker_booked.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-date-picker-booked",
                        date_picker_booked::DatePickerBookedPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "date-picker-time",
                title: "Time",
                description: "",
                max_width: 480.,
                source: include_str!("date_picker_time.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-date-picker-time",
                        date_picker_time::DatePickerTimePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "date-picker-time-range",
                title: "Time range",
                description: "",
                max_width: 560.,
                source: include_str!("date_picker_time_range.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-date-picker-time-range",
                        date_picker_time_range::DatePickerTimeRangePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "date-picker-stacked",
                title: "Stacked",
                description: "",
                max_width: 360.,
                source: include_str!("date_picker_stacked.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-date-picker-stacked",
                        date_picker_stacked::DatePickerStackedPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "date-picker-auto",
                title: "Responsive layout",
                description: "",
                max_width: 360.,
                source: include_str!("date_picker_auto.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-date-picker-auto",
                        date_picker_auto::DatePickerAutoPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

// Verify Anatomy constructors against the live preview renderer without creating views.
macro_rules! compiled_anatomy {
    ($view:ty, $init:path) => {
        const _: (
            fn(&mut gpui::Context<$view>) -> $view,
            fn(
                &'static str,
                fn(&mut gpui::Context<$view>) -> $view,
                &mut gpui::Window,
                &mut gpui::App,
            ) -> gpui::AnyView,
        ) = ($init, preview_view::<$view>);
    };
}

compiled_anatomy!(
    color_picker_anatomy::FlowColorPickerAnatomy,
    color_picker_anatomy::FlowColorPickerAnatomy::new
);
compiled_anatomy!(anatomy::FlowSwitchAnatomy, anatomy::FlowSwitchAnatomy::new);
compiled_anatomy!(
    date_picker_anatomy::FlowDatePickerAnatomy,
    date_picker_anatomy::FlowDatePickerAnatomy::new
);
compiled_anatomy!(
    checkbox_anatomy::FlowCheckboxAnatomy,
    checkbox_anatomy::FlowCheckboxAnatomy::new
);
compiled_anatomy!(
    tabs_anatomy::FlowTabsAnatomy,
    tabs_anatomy::FlowTabsAnatomy::new
);
compiled_anatomy!(
    radio_group_anatomy::FlowRadioGroupAnatomy,
    radio_group_anatomy::anatomy
);
compiled_anatomy!(
    button_anatomy::FlowButtonAnatomy,
    button_anatomy::FlowButtonAnatomy::new
);
compiled_anatomy!(
    badge_anatomy::FlowBadgeAnatomy,
    badge_anatomy::FlowBadgeAnatomy::new
);
compiled_anatomy!(
    tooltip_anatomy::FlowTooltipAnatomy,
    tooltip_anatomy::FlowTooltipAnatomy::new
);
compiled_anatomy!(
    accordion_anatomy::AccordionAnatomy,
    accordion_anatomy::anatomy
);
compiled_anatomy!(
    card_anatomy::FlowCardAnatomy,
    card_anatomy::FlowCardAnatomy::new
);

pub(super) fn switch_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add switch",
        ),
        manual: Some("component-switch"),
        summary: "A spring-driven switch with responsive thumb geometry.",
        guidelines: &[
            "Initialize the application theme with theme::install(cx) before opening a window.",
            "Edit theme.toml for shared tokens and the installed component source for presentation.",
            "When copying the component manually, install shared helpers with cargo kinu add flow-foundation first.",
            "Click the control or its label to toggle it.",
            "Focus the switch and press Space to change its value.",
        ],
        anatomy: include_str!("anatomy.rs"),
        api: &[
            ApiEntry {
                name: "new(id, checked)",
                value_type: "ElementId, bool",
                default: "Required",
                description: "Creates a controlled switch with application-owned selection state.",
            },
            ApiEntry {
                name: "label(text)",
                value_type: "SharedString",
                default: "None",
                description: "Sets the visible label.",
            },
            ApiEntry {
                name: "tokens(tokens.clone())",
                value_type: "ComponentTheme",
                default: "Application theme",
                description: "Customizes source-owned colors, shape, size and motion.",
            },
            ApiEntry {
                name: "disabled(value)",
                value_type: "bool",
                default: "false",
                description: "Disables pointer and keyboard interaction.",
            },
            ApiEntry {
                name: "read_only(value)",
                value_type: "bool",
                default: "false",
                description: "Preserves focus while preventing value changes.",
            },
            ApiEntry {
                name: "on_change(callback)",
                value_type: "bool, Window, App",
                default: "None",
                description: "Requests a change to the application-owned checked value.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Default",
                description: "",
                max_width: 416.,
                source: include_str!("switch.rs"),
                create: |window, cx| {
                    preview_view("flow-switch", switch::SwitchPreview::new, window, cx)
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "switch-compact",
                title: "Compact",
                description: "",
                max_width: 416.,
                source: include_str!("switch_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-switch-compact",
                        switch_compact::SwitchCompactPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "switch-sharp",
                title: "Sharp",
                description: "",
                max_width: 416.,
                source: include_str!("switch_sharp.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-switch-sharp",
                        switch_sharp::SwitchSharpPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "switch-disabled",
                title: "Disabled",
                description: "",
                max_width: 416.,
                source: include_str!("switch_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-switch-disabled",
                        switch_disabled::SwitchDisabledPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "switch-read_only",
                title: "Read only",
                description: "",
                max_width: 416.,
                source: include_str!("switch_read_only.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-switch-read_only",
                        switch_read_only::SwitchReadOnlyPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub(super) fn checkbox_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add checkbox",
        ),
        manual: Some("component-checkbox"),
        summary: "A control for turning an option on or off.",
        guidelines: &[
            "Initialize the application theme with theme::install(cx) before opening a window.",
            "Edit theme.toml for shared tokens and the installed component source for presentation.",
            "When copying the component manually, install shared helpers with cargo kinu add flow-foundation first.",
            "Click the checkbox or its label to change the value.",
            "Focus the checkbox and press Space to toggle it.",
        ],
        anatomy: include_str!("checkbox_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "new(id, value)",
                value_type: "ElementId, CheckState",
                default: "Required",
                description: "Creates a controlled checkbox with application-owned selection state.",
            },
            ApiEntry {
                name: "tokens(tokens.clone())",
                value_type: "ComponentTheme",
                default: "Application theme",
                description: "Customizes source-owned colors, shape and size.",
            },
            ApiEntry {
                name: "disabled(value)",
                value_type: "bool",
                default: "false",
                description: "Disables the control and honors enclosing Fieldset state.",
            },
            ApiEntry {
                name: "invalid(value)",
                value_type: "bool",
                default: "false",
                description: "Marks the control invalid for assistive technology.",
            },
            ApiEntry {
                name: "on_change(callback)",
                value_type: "CheckState, Window, App",
                default: "None",
                description: "Requests a change to the application-owned value.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Default",
                description: "",
                max_width: 416.,
                source: include_str!("checkbox.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-checkbox",
                        checkbox::CheckboxPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "checkbox-compact",
                title: "Compact",
                description: "",
                max_width: 416.,
                source: include_str!("checkbox_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-checkbox-compact",
                        checkbox_compact::CheckboxCompactPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "checkbox-sharp",
                title: "Sharp",
                description: "",
                max_width: 416.,
                source: include_str!("checkbox_sharp.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-checkbox-sharp",
                        checkbox_sharp::CheckboxSharpPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "checkbox-disabled",
                title: "Disabled",
                description: "",
                max_width: 416.,
                source: include_str!("checkbox_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-checkbox-disabled",
                        checkbox_disabled::CheckboxDisabledPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub(super) fn tabs_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add tabs\ncargo kinu add icon",
        ),
        manual: Some("component-tabs"),
        summary: "A set of sections with moving selection, hover, and focus highlights.",
        guidelines: &[
            "Initialize the application theme with theme::install(cx) before opening a window.",
            "Edit theme.toml for shared tokens and the installed component source for presentation.",
            "When copying the component manually, install shared helpers with cargo kinu add flow-foundation first.",
            "Move focus with arrow keys, then press Space or Enter to select a tab.",
            "Provide a concise accessible name for the tab list.",
        ],
        anatomy: include_str!("tabs_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "new(id, selected)",
                value_type: "ElementId, Option<T>",
                default: "Required",
                description: "Creates a controlled tab list.",
            },
            ApiEntry {
                name: "item(tab)",
                value_type: "Tab<T>",
                default: "None",
                description: "Adds a label, optional icon, and panel.",
            },
            ApiEntry {
                name: "active_label(enabled)",
                value_type: "bool",
                default: "false",
                description: "Displays the text label on the selected tab only.",
            },
            ApiEntry {
                name: "tokens(tokens.clone())",
                value_type: "ComponentTheme",
                default: "Application theme",
                description: "Customizes source-owned appearance and motion.",
            },
            ApiEntry {
                name: "on_change(callback)",
                value_type: "T, Window, App",
                default: "None",
                description: "Requests a selection change from the application.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Default",
                description: "",
                max_width: 448.,
                source: include_str!("tabs.rs"),
                create: |window, cx| {
                    preview_view("flow-tabs", tabs::TabsPreview::new, window, cx)
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "tabs-compact",
                title: "Compact",
                description: "",
                max_width: 448.,
                source: include_str!("tabs_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-tabs_compact",
                        tabs_compact::TabsCompactPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "tabs-disabled",
                title: "Disabled",
                description: "",
                max_width: 448.,
                source: include_str!("tabs_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-tabs_disabled",
                        tabs_disabled::TabsDisabledPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "tabs-icons",
                title: "Icons",
                description: "",
                max_width: 448.,
                source: include_str!("tabs_icons.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-tabs_icons",
                        tabs_icons::TabsIconsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "tabs-active-label",
                title: "Active label",
                description: "",
                max_width: 448.,
                source: include_str!("tabs_active_label.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-tabs_active_label",
                        tabs_active_label::TabsActiveLabelPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::radio_group;
pub use kinu_gallery_components::radio_group_anatomy;
pub use kinu_gallery_components::radio_group_compact;
pub use kinu_gallery_components::radio_group_disabled;

pub(super) fn radio_group_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add radio-group",
        ),
        manual: Some("component-radio-group"),
        summary: "A group of mutually exclusive options with animated selection and focus.",
        guidelines: &[
            "Initialize the application theme with theme::install(cx) before opening a window.",
            "Edit theme.toml for shared tokens and the installed component source for presentation.",
            "When copying the component manually, install shared helpers with cargo kinu add flow-foundation first.",
            "Keep the selected value in the caller and update it from on_change.",
            "Use arrow keys, Home, or End to select an enabled option.",
        ],
        anatomy: include_str!("radio_group_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "new(id, selected)",
                value_type: "ElementId, Option<T>",
                default: "Required",
                description: "Creates a controlled radio group.",
            },
            ApiEntry {
                name: "item(item)",
                value_type: "RadioItem<T>",
                default: "None",
                description: "Adds an option with a label or custom content.",
            },
            ApiEntry {
                name: "tokens(tokens.clone())",
                value_type: "ComponentTheme",
                default: "ComponentTheme::current(cx)",
                description: "Overrides the source-owned presentation settings.",
            },
            ApiEntry {
                name: "disabled / read_only",
                value_type: "bool",
                default: "false",
                description: "Controls whether the value can change.",
            },
            ApiEntry {
                name: "on_change(handler)",
                value_type: "Fn(&T, &mut Window, &mut App)",
                default: "None",
                description: "Requests a new caller-owned selection.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Default",
                description: "",
                max_width: 416.,
                source: include_str!("radio_group.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-radio",
                        radio_group::RadioGroupPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "compact-preview",
                title: "Compact",
                description: "",
                max_width: 416.,
                source: include_str!("radio_group_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-radio-compact",
                        radio_group_compact::CompactRadioGroupPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "disabled-preview",
                title: "Disabled",
                description: "",
                max_width: 416.,
                source: include_str!("radio_group_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-radio-disabled",
                        radio_group_disabled::DisabledRadioGroupPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::button;
pub use kinu_gallery_components::button_anatomy;
pub use kinu_gallery_components::button_compact;
pub use kinu_gallery_components::button_disabled;
pub use kinu_gallery_components::button_loading;

pub(super) fn button_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add button\ncargo kinu add icon",
        ),
        manual: Some("component-button"),
        summary: "A button with responsive surfaces, icon strokes, and loading feedback.",
        guidelines: &[
            "Initialize the application theme with theme::install(cx) before opening a window.",
            "Edit theme.toml for shared tokens and the installed component source for presentation.",
            "When copying the component manually, install shared helpers with cargo kinu add flow-foundation first.",
            "Choose a variant that matches the action's emphasis.",
            "Give icon-only buttons an accessible label.",
        ],
        anatomy: include_str!("button_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "new(id)",
                value_type: "ElementId",
                default: "Required",
                description: "Creates a button with caller-owned content and callbacks.",
            },
            ApiEntry {
                name: "label(text)",
                value_type: "SharedString",
                default: "Empty",
                description: "Sets the visible and accessible label.",
            },
            ApiEntry {
                name: "variant(variant)",
                value_type: "ButtonVariant",
                default: "Primary",
                description: "Chooses Primary, Secondary, Tertiary, Ghost, or Destructive presentation.",
            },
            ApiEntry {
                name: "size(size)",
                value_type: "ButtonSize",
                default: "Inherited",
                description: "Chooses the default, compact, or icon-only size.",
            },
            ApiEntry {
                name: "tokens(tokens.clone())",
                value_type: "ComponentTheme",
                default: "ComponentTheme::current(cx)",
                description: "Overrides the source-owned presentation settings.",
            },
            ApiEntry {
                name: "disabled / loading / active",
                value_type: "bool",
                default: "false",
                description: "Sets availability, progress, or persistent active presentation.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Variants",
                description: "",
                max_width: 448.,
                source: include_str!("button.rs"),
                create: |window, cx| {
                    preview_view("flow-button", button::ButtonPreview::new, window, cx)
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "compact-preview",
                title: "Compact",
                description: "",
                max_width: 448.,
                source: include_str!("button_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-button-compact",
                        button_compact::CompactButtonsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "disabled-preview",
                title: "Disabled",
                description: "",
                max_width: 448.,
                source: include_str!("button_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-button-disabled",
                        button_disabled::DisabledButtonsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "loading-preview",
                title: "Loading",
                description: "",
                max_width: 448.,
                source: include_str!("button_loading.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-button-loading",
                        button_loading::LoadingButtonsPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::badge;
pub use kinu_gallery_components::badge_anatomy;
pub use kinu_gallery_components::badge_compact;
pub use kinu_gallery_components::badge_dot;

pub(super) fn badge_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add badge",
        ),
        manual: Some("component-badge"),
        summary: "A compact status label with tinted and dot treatments.",
        guidelines: &[
            "Initialize the application theme with theme::install(cx) before opening a window.",
            "Edit theme.toml for shared tokens and the installed component source for presentation.",
            "When copying the component manually, install shared helpers with cargo kinu add flow-foundation first.",
            "Use concise labels for status, category, or metadata.",
        ],
        anatomy: include_str!("badge_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "new(label)",
                value_type: "SharedString",
                default: "Required",
                description: "Sets the visible label.",
            },
            ApiEntry {
                name: "variant(variant)",
                value_type: "BadgeVariant",
                default: "Solid",
                description: "Chooses a tinted fill or a neutral outline with a colored dot.",
            },
            ApiEntry {
                name: "color(color)",
                value_type: "BadgeColor",
                default: "Gray",
                description: "Chooses one of eighteen semantic or hue colors.",
            },
            ApiEntry {
                name: "size(size)",
                value_type: "ControlSize",
                default: "Inherited",
                description: "Chooses the default or compact size.",
            },
            ApiEntry {
                name: "tokens(tokens.clone())",
                value_type: "ComponentTheme",
                default: "Application theme",
                description: "Customizes palette, shape, and typography.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Solid",
                description: "",
                max_width: 512.,
                source: include_str!("badge.rs"),
                create: |window, cx| {
                    preview_view("flow-badge", badge::BadgePreview::new, window, cx)
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "dot-preview",
                title: "Dot",
                description: "",
                max_width: 512.,
                source: include_str!("badge_dot.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-badge-dot",
                        badge_dot::DotBadgePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "compact-preview",
                title: "Compact",
                description: "",
                max_width: 512.,
                source: include_str!("badge_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-badge-compact",
                        badge_compact::CompactBadgePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "label-preview",
                title: "Label",
                description: "",
                max_width: 512.,
                source: include_str!("badge_anatomy.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-badge-label",
                        badge_anatomy::FlowBadgeAnatomy::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::tooltip;
pub use kinu_gallery_components::tooltip_anatomy;
pub use kinu_gallery_components::tooltip_sides;
pub(super) fn tooltip_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add tooltip\ncargo kinu add button",
        ),
        manual: Some("component-tooltip"),
        summary: "A floating description with a responsive entrance and exit.",
        guidelines: &[
            "Initialize the application theme with theme::install(cx) before opening a window.",
            "Edit theme.toml for shared tokens and the installed component source for presentation.",
            "When copying the component manually, install shared helpers with cargo kinu add flow-foundation first.",
            "Keep tooltip text concise and give the trigger its own accessible name.",
            "Hover or focus the trigger to reveal its description.",
        ],
        anatomy: include_str!("tooltip_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "group(handle)",
                value_type: "&TooltipGroup",
                default: "None",
                description: "Shares a window-owned hover-delay group with adjacent tooltips.",
            },
            ApiEntry {
                name: "follow_cursor(axis)",
                value_type: "TooltipCursorAxis",
                default: "None",
                description: "Tracks the pointer on one axis while retaining the full trigger for input and accessibility.",
            },
            ApiEntry {
                name: "new(id, open, trigger, description)",
                value_type: "ElementId, bool, Button, SharedString",
                default: "Required",
                description: "Supplies identity, controlled visibility, trigger, and accessible description.",
            },
            ApiEntry {
                name: "content(content)",
                value_type: "IntoElement",
                default: "Description",
                description: "Customizes visible content independently of the accessible description.",
            },
            ApiEntry {
                name: "side / align",
                value_type: "PopupSide / PopupAlign",
                default: "Top / Center",
                description: "Sets preferred placement with native collision handling.",
            },
            ApiEntry {
                name: "tokens(tokens.clone())",
                value_type: "ComponentTheme",
                default: "Application theme",
                description: "Customizes typography, shape, palette, and motion.",
            },
            ApiEntry {
                name: "on_open_change(callback)",
                value_type: "bool, reason, Window, App",
                default: "None",
                description: "Notifies the application of visibility requests.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Default",
                description: "",
                max_width: 512.,
                source: include_str!("tooltip.rs"),
                create: |window, cx| {
                    preview_view("flow-tooltip", tooltip::TooltipPreview::new, window, cx)
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "sides-preview",
                title: "Sides",
                description: "",
                max_width: 512.,
                source: include_str!("tooltip_sides.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-tooltip-sides",
                        tooltip_sides::TooltipSidesPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "tooltip-grouped",
                title: "Grouped",
                description: "",
                max_width: 512.,
                source: include_str!("tooltip_grouped.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-tooltip-grouped",
                        tooltip_grouped::TooltipGroupedPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "tooltip-follow-cursor",
                title: "Follow cursor",
                description: "",
                max_width: 512.,
                source: include_str!("tooltip_follow_cursor.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-tooltip-follow-cursor",
                        tooltip_follow_cursor::TooltipFollowCursorPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::accordion;
pub use kinu_gallery_components::accordion_anatomy;
pub use kinu_gallery_components::accordion_compact;
pub use kinu_gallery_components::accordion_disabled;
pub use kinu_gallery_components::accordion_grouped;
pub use kinu_gallery_components::accordion_multiple;
pub use kinu_gallery_components::accordion_trigger_highlight;
pub(super) fn accordion_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add accordion",
        ),
        manual: Some("component-accordion"),
        summary: "Expandable sections with responsive height, indicators, and shared highlights.",
        guidelines: &[
            "Initialize the application theme with theme::install(cx) before opening a window.",
            "Edit theme.toml for shared tokens and the installed component source for presentation.",
            "When copying the component manually, install shared helpers with cargo kinu add flow-foundation first.",
            "Use a clear heading for each section.",
            "Use multiple selection when several sections should stay open together.",
        ],
        anatomy: include_str!("accordion_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "new(id, selected)",
                value_type: "ElementId, AccordionSelection<T>",
                default: "Required",
                description: "Creates a controlled single- or multiple-selection accordion.",
            },
            ApiEntry {
                name: "item(item)",
                value_type: "AccordionItem<T>",
                default: "None",
                description: "Adds a title and content with caller-owned styles.",
            },
            ApiEntry {
                name: "grouped()",
                value_type: "Self",
                default: "Standalone",
                description: "Shares hover and focus highlights across the group.",
            },
            ApiEntry {
                name: "highlight(highlight)",
                value_type: "AccordionHighlight",
                default: "Item",
                description: "Chooses a whole-item or trigger-only selected background.",
            },
            ApiEntry {
                name: "tokens(tokens.clone())",
                value_type: "ComponentTheme",
                default: "Application theme",
                description: "Customizes source-owned appearance and motion.",
            },
            ApiEntry {
                name: "on_change(callback)",
                value_type: "Selection, Window, App",
                default: "None",
                description: "Requests a selection update from the application.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Default",
                description: "",
                max_width: 512.,
                source: include_str!("accordion.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-accordion",
                        accordion::AccordionPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "accordion-grouped",
                title: "Grouped",
                description: "",
                max_width: 512.,
                source: include_str!("accordion_grouped.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-accordion_grouped",
                        accordion_grouped::GroupedAccordionPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "accordion-multiple",
                title: "Multiple",
                description: "",
                max_width: 512.,
                source: include_str!("accordion_multiple.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-accordion_multiple",
                        accordion_multiple::MultipleAccordionPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "accordion-compact",
                title: "Compact",
                description: "",
                max_width: 512.,
                source: include_str!("accordion_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-accordion_compact",
                        accordion_compact::CompactAccordionPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "accordion-trigger-highlight",
                title: "Trigger highlight",
                description: "",
                max_width: 512.,
                source: include_str!("accordion_trigger_highlight.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-accordion_trigger_highlight",
                        accordion_trigger_highlight::TriggerHighlightAccordionPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "accordion-disabled",
                title: "Disabled",
                description: "",
                max_width: 512.,
                source: include_str!("accordion_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-accordion_disabled",
                        accordion_disabled::DisabledAccordionPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::tabs_compact;

pub use kinu_gallery_components::tabs_disabled;

pub use kinu_gallery_components::tabs_icons;

pub use kinu_gallery_components::tabs_active_label;

pub use kinu_gallery_components::card;
pub use kinu_gallery_components::card_actions;
pub use kinu_gallery_components::card_anatomy;
pub use kinu_gallery_components::card_compact;
pub use kinu_gallery_components::card_dismiss;
pub use kinu_gallery_components::card_grid;
pub use kinu_gallery_components::card_links;
pub use kinu_gallery_components::card_media;
pub use kinu_gallery_components::card_outlined;
pub(super) fn card_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add card",
        ),
        manual: Some("component-card"),
        summary: "Flexible cards with shared hover, clear selection, and independent actions.",
        guidelines: &[
            "Initialize the application theme with theme::install(cx) before opening a window.",
            "Edit theme.toml for shared tokens and the installed component source for presentation.",
            "When copying the component manually, install shared helpers with cargo kinu add flow-foundation first.",
            "Use the title to describe the destination or content.",
            "Keep card activation separate from its footer actions.",
        ],
        anatomy: include_str!("card_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "description(text)",
                value_type: "SharedString",
                default: "None",
                description: "Sets the supporting text.",
            },
            ApiEntry {
                name: "action(element)",
                value_type: "IntoElement",
                default: "None",
                description: "Places an independent action beside the title.",
            },
            ApiEntry {
                name: "on_click(callback)",
                value_type: "Window, App",
                default: "None",
                description: "Makes the card an independent native activation target.",
            },
            ApiEntry {
                name: "dismiss_on_hover(value)",
                value_type: "bool",
                default: "true",
                description: "Reveals dismiss on pointer hover or focus within; false keeps it visible.",
            },
            ApiEntry {
                name: "CardGroup::fluid_hover(value)",
                value_type: "bool",
                default: "true",
                description: "Enables the moving hover highlight across cards.",
            },
            ApiEntry {
                name: "CardMedia::new(element) / icon(builder)",
                value_type: "IntoElement / Fn(CardIconStyle) -> AnyElement",
                default: "None",
                description: "Places a leading icon in a tinted 32px tile.",
            },
            ApiEntry {
                name: "CardMedia::logo(source) / connected(first, second)",
                value_type: "ImageSource",
                default: "None",
                description: "Displays one logo or a connected pair.",
            },
            ApiEntry {
                name: "CardMedia::logo_size(size)",
                value_type: "Pixels",
                default: "22px",
                description: "Sets each logo square to a positive finite size.",
            },
            ApiEntry {
                name: "CardMedia::logo_alt(label)",
                value_type: "SharedString",
                default: "None",
                description: "Names the logo image for assistive technology.",
            },
            ApiEntry {
                name: "CardImage::new(source, label)",
                value_type: "ImageSource, SharedString",
                default: "Required",
                description: "Adds a full-bleed banner when stacked or square image when inline.",
            },
            ApiEntry {
                name: "CardFeature::new(title)",
                value_type: "SharedString",
                default: "Required",
                description: "Creates an icon and text feature row.",
            },
            ApiEntry {
                name: "CardFeature::description(text) / icon(element)",
                value_type: "SharedString / IntoElement",
                default: "None",
                description: "Adds supporting text or a leading icon.",
            },
            ApiEntry {
                name: "CardButton::new(id, label)",
                value_type: "ElementId, SharedString",
                default: "Required",
                description: "Creates an independent footer action.",
            },
            ApiEntry {
                name: "CardButton::variant(variant)",
                value_type: "Primary | Secondary | Ghost | Link",
                default: "Ghost",
                description: "Selects the footer action presentation.",
            },
            ApiEntry {
                name: "CardButton::href(url)",
                value_type: "SharedString",
                default: "None",
                description: "Uses native link activation for a destination.",
            },
            ApiEntry {
                name: "CardButton::icon(builder)",
                value_type: "Fn(CardIconStyle) -> AnyElement",
                default: "None",
                description: "Receives icon size and animated stroke width for a caller-owned glyph.",
            },
            ApiEntry {
                name: "CardButton::icon_position(position)",
                value_type: "Start | End",
                default: "Start; End when external",
                description: "Places the footer icon before or after its label.",
            },
            ApiEntry {
                name: "CardButton::external(value)",
                value_type: "bool",
                default: "false",
                description: "Appends an outward arrow to the footer action.",
            },
            ApiEntry {
                name: "CardButton::disabled(value)",
                value_type: "bool",
                default: "false",
                description: "Disables activation and dims the footer action.",
            },
            ApiEntry {
                name: "CardButton::on_click(callback)",
                value_type: "ClickEvent, Window, App",
                default: "None",
                description: "Handles the independent footer action.",
            },
            ApiEntry {
                name: "Card::new(id, title)",
                value_type: "ElementId, SharedString",
                default: "Required",
                description: "Creates a card with caller-owned content and styles.",
            },
            ApiEntry {
                name: "title_content / description_content / media / image / content / footer",
                value_type: "IntoElement",
                default: "None",
                description: "Composes the card's visible content independently of its accessible name.",
            },
            ApiEntry {
                name: "accessibility_label(label)",
                value_type: "SharedString",
                default: "Title",
                description: "Sets the native activation target's accessible name.",
            },
            ApiEntry {
                name: "selected / disabled",
                value_type: "bool",
                default: "false",
                description: "Supplies controlled selection or availability.",
            },
            ApiEntry {
                name: "href(url)",
                value_type: "SharedString",
                default: "None",
                description: "Uses native link semantics for a destination.",
            },
            ApiEntry {
                name: "on_dismiss(callback)",
                value_type: "Window, App",
                default: "None",
                description: "Adds an independent dismiss action.",
            },
            ApiEntry {
                name: "CardGroup::new(id)",
                value_type: "ElementId",
                default: "Required",
                description: "Groups cards with shared layout and hover presentation.",
            },
            ApiEntry {
                name: "orientation / columns / border / separated",
                value_type: "Layout configuration",
                default: "Stacked / 1 / None / false",
                description: "Configures the group composition.",
            },
            ApiEntry {
                name: "tokens(tokens.clone())",
                value_type: "ComponentTheme",
                default: "Inherited",
                description: "Overrides visual tokens and passes them to content slots.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Default",
                description: "",
                max_width: 520.,
                source: include_str!("card.rs"),
                create: |window, cx| {
                    preview_view("flow-card", card::CardPreview::new, window, cx)
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "card-grid",
                title: "Grid",
                description: "",
                max_width: 560.,
                source: include_str!("card_grid.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-card_grid",
                        card_grid::CardGridPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "card-outlined",
                title: "Outlined",
                description: "",
                max_width: 520.,
                source: include_str!("card_outlined.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-card_outlined",
                        card_outlined::CardOutlinedPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "card-media",
                title: "Media",
                description: "",
                max_width: 560.,
                source: include_str!("card_media.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-card_media",
                        card_media::CardMediaPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "card-dismiss",
                title: "Dismiss",
                description: "",
                max_width: 560.,
                source: include_str!("card_dismiss.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-card_dismiss",
                        card_dismiss::CardDismissPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "card-links",
                title: "Links",
                description: "",
                max_width: 560.,
                source: include_str!("card_links.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-card_links",
                        card_links::CardLinksPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "card-compact",
                title: "Compact",
                description: "",
                max_width: 560.,
                source: include_str!("card_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-card_compact",
                        card_compact::CardCompactPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "card-actions",
                title: "Actions",
                description: "",
                max_width: 560.,
                source: include_str!("card_actions.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-card_actions",
                        card_actions::CardActionsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "card-selected",
                title: "Selected",
                description: "",
                max_width: 520.,
                source: include_str!("card_selected.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-card-selected",
                        card_selected::CardSelectedPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::switch_compact;

pub use kinu_gallery_components::switch_sharp;

pub use kinu_gallery_components::switch_disabled;

pub use kinu_gallery_components::switch_read_only;

pub use kinu_gallery_components::checkbox_compact;

pub use kinu_gallery_components::checkbox_sharp;

pub use kinu_gallery_components::checkbox_disabled;

pub use kinu_gallery_components::card_selected;

pub use kinu_gallery_components::tooltip_grouped;

pub use kinu_gallery_components::tooltip_follow_cursor;

pub use kinu_gallery_components::input;
pub use kinu_gallery_components::input_anatomy;
pub use kinu_gallery_components::input_button;
pub use kinu_gallery_components::input_compact;
pub use kinu_gallery_components::input_disabled;
pub use kinu_gallery_components::input_field;
pub use kinu_gallery_components::input_invalid;
pub use kinu_gallery_components::input_read_only;
pub use kinu_gallery_components::input_sharp;

compiled_anatomy!(
    input_anatomy::FlowInputAnatomy,
    input_anatomy::FlowInputAnatomy::new
);

pub use kinu_gallery_components::input_number;
pub use kinu_gallery_components::input_number_compact;
pub use kinu_gallery_components::input_number_disabled;
pub use kinu_gallery_components::input_number_read_only;

pub(super) fn input_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add input",
        ),
        manual: Some("component-input"),
        summary: "Single-line text and numeric inputs with a hairline border and neutral focus treatment.",
        guidelines: &[
            "Pass the current value and update it in on_change.",
            "Use NumberInput with Option<f64> for numeric values and NumberFieldChange callbacks.",
            "Use Field to associate labels, descriptions and validation messages.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
            "Install flow-button to use the With a button example.",
        ],
        anatomy: include_str!("input_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "NumberInput::new(id, value)",
                value_type: "ElementId, Option<f64>",
                default: "Required",
                description: "Creates a numeric input with native editing, keyboard stepping and overlaid step buttons.",
            },
            ApiEntry {
                name: "NumberInput::min / max / step(value)",
                value_type: "f64",
                default: "Native NumberField bounds / step 1",
                description: "Configures bounds and step size through the native NumberField.",
            },
            ApiEntry {
                name: "NumberInput::on_value_committed(callback)",
                value_type: "NumberFieldChange, Window, App",
                default: "None",
                description: "Receives the accepted value when editing or stepping finishes.",
            },
            ApiEntry {
                name: "Input::new(id, value)",
                value_type: "ElementId, SharedString",
                default: "Required",
                description: "Creates an input with an application-owned value.",
            },
            ApiEntry {
                name: "placeholder(text)",
                value_type: "SharedString",
                default: "Empty",
                description: "Displays a hint while the value is empty.",
            },
            ApiEntry {
                name: "tokens(tokens.clone())",
                value_type: "ComponentTheme",
                default: "Application theme",
                description: "Sets source-owned colors, shape and size.",
            },
            ApiEntry {
                name: "disabled(value)",
                value_type: "bool",
                default: "false",
                description: "Disables editing and focus.",
            },
            ApiEntry {
                name: "read_only(value)",
                value_type: "bool",
                default: "false",
                description: "Allows focus and selection while preventing edits.",
            },
            ApiEntry {
                name: "invalid(value)",
                value_type: "bool",
                default: "false",
                description: "Exposes invalid state and its visual treatment.",
            },
            ApiEntry {
                name: "on_change(callback)",
                value_type: "SharedString, Window, App",
                default: "None",
                description: "Requests an update to the application-owned value.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Basic",
                description: "",
                max_width: 320.,
                source: include_str!("input.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-main-preview",
                        input::InputPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-field",
                title: "With Field",
                description: "",
                max_width: 320.,
                source: include_str!("input_field.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-field",
                        input_field::InputFieldPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-invalid",
                title: "Invalid",
                description: "",
                max_width: 320.,
                source: include_str!("input_invalid.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-invalid",
                        input_invalid::InputInvalidPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-disabled",
                title: "Disabled",
                description: "",
                max_width: 320.,
                source: include_str!("input_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-disabled",
                        input_disabled::InputDisabledPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-button",
                title: "With a button",
                description: "",
                max_width: 384.,
                source: include_str!("input_button.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-button",
                        input_button::InputButtonPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-read-only",
                title: "Read-only",
                description: "",
                max_width: 320.,
                source: include_str!("input_read_only.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-read-only",
                        input_read_only::InputReadOnlyPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-compact",
                title: "Compact",
                description: "",
                max_width: 320.,
                source: include_str!("input_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-compact",
                        input_compact::InputCompactPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-sharp",
                title: "Sharp",
                description: "",
                max_width: 320.,
                source: include_str!("input_sharp.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-sharp",
                        input_sharp::InputSharpPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-number",
                title: "Number",
                description: "",
                max_width: 320.,
                source: include_str!("input_number.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-number",
                        input_number::NumberInputPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-number-compact",
                title: "Number compact",
                description: "",
                max_width: 320.,
                source: include_str!("input_number_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-number-compact",
                        input_number_compact::CompactNumberInputPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-number-disabled",
                title: "Number disabled",
                description: "",
                max_width: 320.,
                source: include_str!("input_number_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-number-disabled",
                        input_number_disabled::DisabledNumberInputPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-number-read-only",
                title: "Number read-only",
                description: "",
                max_width: 320.,
                source: include_str!("input_number_read_only.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-number-read-only",
                        input_number_read_only::ReadOnlyNumberInputPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::slider;
pub use kinu_gallery_components::slider_anatomy;
pub use kinu_gallery_components::slider_default;
pub use kinu_gallery_components::slider_default_disabled;
pub use kinu_gallery_components::slider_default_format;
pub use kinu_gallery_components::slider_disabled;
pub use kinu_gallery_components::slider_format;
pub use kinu_gallery_components::slider_non_uniform;
pub use kinu_gallery_components::slider_range;
pub use kinu_gallery_components::slider_scrubber;
pub use kinu_gallery_components::slider_steps;
pub use kinu_gallery_components::slider_value_display;

compiled_anatomy!(slider_anatomy::SliderAnatomy, slider_anatomy::anatomy);

pub(super) fn slider_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add slider",
        ),
        manual: Some("component-slider"),
        summary: "Controlled sliders with animated tracks, value editing and discrete stops.",
        guidelines: &[
            "Pass a SliderValue and update it in on_change.",
            "Use SliderScale to keep numeric constraints shared by pointer, keyboard and numeric editing.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
        ],
        anatomy: include_str!("slider_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "Slider::new(id, value, scale)",
                value_type: "ElementId, SliderValue, SliderScale",
                default: "Required",
                description: "Creates a controlled slider with native input behavior.",
            },
            ApiEntry {
                name: "compact()",
                value_type: "Self",
                default: "Default size",
                description: "Uses a compact track and editable value display.",
            },
            ApiEntry {
                name: "on_change(callback)",
                value_type: "SliderChange callback",
                default: "None",
                description: "Requests a new controlled value after an accepted operation.",
            },
            ApiEntry {
                name: "disabled(value) / read_only(value)",
                value_type: "bool",
                default: "false",
                description: "Restricts editing while preserving the controlled value.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                id: "main-preview",
                title: "Basic",
                description: "A compact slider with a directly editable value.",
                source: include_str!("slider.rs"),
                create: |window, cx| {
                    preview_view("flow-slider", slider::SliderPreview::new, window, cx)
                },
                frame: PreviewFrame::Standard,
                max_width: 400.,
            },
            PreviewDefinition {
                id: "flow-slider-range",
                title: "Range",
                description: "Two thumbs define a controlled interval.",
                source: include_str!("slider_range.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-slider-range",
                        slider_range::RangeSliderPreview::new,
                        window,
                        cx,
                    )
                },
                frame: PreviewFrame::Standard,
                max_width: 400.,
            },
            PreviewDefinition {
                id: "flow-slider-steps",
                title: "Steps",
                description: "Display stops along a stepped scale.",
                source: include_str!("slider_steps.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-slider-steps",
                        slider_steps::StepsSliderPreview::new,
                        window,
                        cx,
                    )
                },
                frame: PreviewFrame::Standard,
                max_width: 400.,
            },
            PreviewDefinition {
                id: "flow-slider-non-uniform",
                title: "Non-uniform steps",
                description: "Select from a set of permitted numeric values.",
                source: include_str!("slider_non_uniform.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-slider-non-uniform",
                        slider_non_uniform::NonUniformSliderPreview::new,
                        window,
                        cx,
                    )
                },
                frame: PreviewFrame::Standard,
                max_width: 400.,
            },
            PreviewDefinition {
                id: "flow-slider-value-display",
                title: "Value display",
                description: "Place values around the track.",
                source: include_str!("slider_value_display.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-slider-value-display",
                        slider_value_display::ValueDisplaySliderPreview::new,
                        window,
                        cx,
                    )
                },
                frame: PreviewFrame::Standard,
                max_width: 400.,
            },
            PreviewDefinition {
                id: "flow-slider-format",
                title: "Formatted values",
                description: "Format the displayed value while editing its numeric source.",
                source: include_str!("slider_format.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-slider-format",
                        slider_format::FormatSliderPreview::new,
                        window,
                        cx,
                    )
                },
                frame: PreviewFrame::Standard,
                max_width: 400.,
            },
            PreviewDefinition {
                id: "flow-slider-scrubber",
                title: "Scrubber",
                description: "A default-size track with a scrubber grip.",
                source: include_str!("slider_scrubber.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-slider-scrubber",
                        slider_scrubber::ScrubberSliderPreview::new,
                        window,
                        cx,
                    )
                },
                frame: PreviewFrame::Standard,
                max_width: 400.,
            },
            PreviewDefinition {
                id: "flow-slider-disabled",
                title: "Disabled",
                description: "Disabled compact sliders retain their values.",
                source: include_str!("slider_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-slider-disabled",
                        slider_disabled::DisabledSliderPreview::new,
                        window,
                        cx,
                    )
                },
                frame: PreviewFrame::Standard,
                max_width: 400.,
            },
            PreviewDefinition {
                id: "flow-slider-default",
                title: "Default size",
                description: "A full-size slider with a visible thumb.",
                source: include_str!("slider_default.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-slider-default",
                        slider_default::DefaultSliderPreview::new,
                        window,
                        cx,
                    )
                },
                frame: PreviewFrame::Standard,
                max_width: 400.,
            },
            PreviewDefinition {
                id: "flow-slider-default-format",
                title: "Default formatted values",
                description: "Show formatted values on the full-size slider.",
                source: include_str!("slider_default_format.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-slider-default-format",
                        slider_default_format::DefaultFormatSliderPreview::new,
                        window,
                        cx,
                    )
                },
                frame: PreviewFrame::Standard,
                max_width: 400.,
            },
            PreviewDefinition {
                id: "flow-slider-default-disabled",
                title: "Default disabled",
                description: "Disabled full-size sliders retain their values.",
                source: include_str!("slider_default_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-slider-default-disabled",
                        slider_default_disabled::DefaultDisabledSliderPreview::new,
                        window,
                        cx,
                    )
                },
                frame: PreviewFrame::Standard,
                max_width: 400.,
            },
        ],
    }
}

pub use kinu_gallery_components::textarea;
pub use kinu_gallery_components::textarea_anatomy;
pub use kinu_gallery_components::textarea_button;
pub use kinu_gallery_components::textarea_compact;
pub use kinu_gallery_components::textarea_disabled;
pub use kinu_gallery_components::textarea_field;
pub use kinu_gallery_components::textarea_invalid;
compiled_anatomy!(
    textarea_anatomy::FlowTextareaAnatomy,
    textarea_anatomy::FlowTextareaAnatomy::new
);

pub(super) fn textarea_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add textarea",
        ),
        manual: Some("component-textarea"),
        summary: "A multi-line input that grows with its content and scrolls after ten lines.",
        guidelines: &[
            "Pass the current text and update it in on_change.",
            "Use Field to associate labels, descriptions and validation messages.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
            "Install flow-button to use the With a button example.",
        ],
        anatomy: include_str!("textarea_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "Textarea::new(id, value)",
                value_type: "ElementId, SharedString",
                default: "Required",
                description: "Creates a controlled multiline text field.",
            },
            ApiEntry {
                name: "on_change(callback)",
                value_type: "SharedString callback",
                default: "None",
                description: "Requests an application-owned value change.",
            },
            ApiEntry {
                name: "tokens(value)",
                value_type: "ComponentTheme",
                default: "Application theme",
                description: "Sets size, shape, typography and colors.",
            },
            ApiEntry {
                name: "disabled(value) / read_only(value) / invalid(value)",
                value_type: "bool",
                default: "false",
                description: "Controls input availability and validation presentation.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Basic",
                description: "",
                max_width: 384.,
                source: include_str!("textarea.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-textarea",
                        textarea::TextareaPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "textarea-field",
                title: "With Field",
                description: "Associate a label and description with the field.",
                max_width: 384.,
                source: include_str!("textarea_field.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-textarea-field",
                        textarea_field::TextareaFieldPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "textarea-invalid",
                title: "Invalid",
                description: "Show validation feedback for a short biography.",
                max_width: 384.,
                source: include_str!("textarea_invalid.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-textarea-invalid",
                        textarea_invalid::TextareaInvalidPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "textarea-disabled",
                title: "Disabled",
                description: "A disabled textarea retains its content.",
                max_width: 384.,
                source: include_str!("textarea_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-textarea-disabled",
                        textarea_disabled::TextareaDisabledPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "textarea-button",
                title: "With a button",
                description: "Compose a message and send action.",
                max_width: 384.,
                source: include_str!("textarea_button.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-textarea-button",
                        textarea_button::TextareaButtonPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "textarea-compact",
                title: "Compact",
                description: "Use the compact size ladder.",
                max_width: 384.,
                source: include_str!("textarea_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-textarea-compact",
                        textarea_compact::TextareaCompactPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::dialog_anatomy;
compiled_anatomy!(
    dialog_anatomy::FlowDialogAnatomy,
    dialog_anatomy::FlowDialogAnatomy::new
);
pub use kinu_gallery_components::dialog_basic;
pub use kinu_gallery_components::dialog_compact;
pub use kinu_gallery_components::dialog_extra_large;
pub use kinu_gallery_components::dialog_large;
compiled_anatomy!(
    dialog_basic::BasicDialogPreview,
    dialog_basic::BasicDialogPreview::new
);
compiled_anatomy!(
    dialog_large::LargeDialogPreview,
    dialog_large::LargeDialogPreview::new
);
compiled_anatomy!(
    dialog_extra_large::ExtraLargeDialogPreview,
    dialog_extra_large::ExtraLargeDialogPreview::new
);
compiled_anatomy!(
    dialog_compact::CompactDialogPreview,
    dialog_compact::CompactDialogPreview::new
);

pub(super) fn dialog_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add dialog",
        ),
        manual: Some("component-dialog"),
        summary: "A modal surface with three widths and spring entrance and exit motion.",
        guidelines: &[
            "Keep open state in your application and update it in on_open_change.",
            "Set the accessible title and description on the returned native Dialog.",
            "Use DialogStyle to edit width, surface, shape and close-button presentation.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
        ],
        anatomy: include_str!("dialog_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "dialog(id, open, content, style.clone(), window, cx)",
                value_type: "kinu_ui::Dialog",
                default: "Required",
                description: "Applies presentation and returns the native controlled modal.",
            },
            ApiEntry {
                name: "DialogStyle::new(tokens.clone())",
                value_type: "DialogStyle",
                default: "Small, centered",
                description: "Configures width, surface, position and close button.",
            },
            ApiEntry {
                name: "DialogSize",
                value_type: "Small | Large | ExtraLarge",
                default: "Small",
                description: "Selects the panel width within the current size ladder.",
            },
            ApiEntry {
                name: "dialog_header(title, description, window, cx)",
                value_type: "Div",
                default: "None",
                description: "Builds the visible title and description.",
            },
            ApiEntry {
                name: "dialog_footer()",
                value_type: "Div",
                default: "None",
                description: "Builds the action layout with editable children.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Basic",
                description: "",
                max_width: 400.,
                source: include_str!("dialog_basic.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-dialog",
                        dialog_basic::BasicDialogPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "dialog-large",
                title: "Large",
                description: "A wider surface for a short form.",
                max_width: 400.,
                source: include_str!("dialog_large.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-dialog-large",
                        dialog_large::LargeDialogPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "dialog-extra-large",
                title: "Extra large",
                description: "A wide canvas for content.",
                max_width: 400.,
                source: include_str!("dialog_extra_large.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-dialog-extra-large",
                        dialog_extra_large::ExtraLargeDialogPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "dialog-compact",
                title: "Compact",
                description: "Use the compact width and typography ladder.",
                max_width: 400.,
                source: include_str!("dialog_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-dialog-compact",
                        dialog_compact::CompactDialogPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::scroll_area;
pub use kinu_gallery_components::scroll_area_anatomy;
pub use kinu_gallery_components::scroll_area_both;
pub use kinu_gallery_components::scroll_area_fade;
pub use kinu_gallery_components::scroll_area_horizontal;
compiled_anatomy!(
    scroll_area_anatomy::FlowScrollAreaAnatomy,
    scroll_area_anatomy::FlowScrollAreaAnatomy::new
);

pub(super) fn scroll_area_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add scroll-area",
        ),
        manual: Some("component-scroll-area"),
        summary: "A scrollable viewport with quiet, discoverable scrollbars and optional fading edges.",
        guidelines: &[
            "Give the scroll area a bounded width and height.",
            "Configure content and accessible labels on the native viewport.",
            "Use scroll_fade to dissolve the edges that have more content to scroll.",
        ],
        anatomy: include_str!("scroll_area_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "scroll_area(id, viewport, axes, window, cx)",
                value_type: "kinu_ui::ScrollArea",
                default: "Required",
                description: "Styles native scrolling and retains its input and state API.",
            },
            ApiEntry {
                name: "scroll_fade(viewport, axis)",
                value_type: "ScrollAreaViewport",
                default: "None",
                description: "Adds distance-aware fading along one axis.",
            },
            ApiEntry {
                name: "ScrollAreaAxes",
                value_type: "Vertical | Horizontal | Both",
                default: "Explicit",
                description: "Selects scrolling axes and scrollbar presentation.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Basic",
                description: "",
                max_width: 400.,
                source: include_str!("scroll_area.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-scroll-area",
                        scroll_area::ScrollAreaPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "scroll-area-fade",
                title: "Fading edges",
                description: "Fade only where more content remains.",
                max_width: 400.,
                source: include_str!("scroll_area_fade.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-scroll-area-fade",
                        scroll_area_fade::ScrollAreaFadePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "scroll-area-horizontal",
                title: "Horizontal",
                description: "Scroll a row wider than its viewport.",
                max_width: 400.,
                source: include_str!("scroll_area_horizontal.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-scroll-area-horizontal",
                        scroll_area_horizontal::ScrollAreaHorizontalPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "scroll-area-both",
                title: "Double overflow",
                description: "Scroll content in both directions.",
                max_width: 400.,
                source: include_str!("scroll_area_both.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-scroll-area-both",
                        scroll_area_both::ScrollAreaBothPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::field;
pub use kinu_gallery_components::field_anatomy;
pub use kinu_gallery_components::field_checkbox;
pub use kinu_gallery_components::field_choice;
pub use kinu_gallery_components::field_errors;
pub use kinu_gallery_components::field_fieldset;
pub use kinu_gallery_components::field_separator;
pub use kinu_gallery_components::field_textarea;
compiled_anatomy!(
    field_anatomy::FlowFieldAnatomy,
    field_anatomy::FlowFieldAnatomy::new
);

pub(super) fn field_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add field",
        ),
        manual: Some("component-field"),
        summary: "Compose a control with its label, description and validation feedback.",
        guidelines: &[
            "Keep the control value in your application and update it in its change callback.",
            "Use the returned native Field to associate labels, descriptions and errors.",
            "Install flow-input for the text-input examples and flow-textarea for the multiline example.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
        ],
        anatomy: include_str!("field_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "field(id, control, layout, window, cx)",
                value_type: "Field<C>",
                default: "Required",
                description: "Styles a native field and retains its validation and binding API.",
            },
            ApiEntry {
                name: "FieldLayout",
                value_type: "Vertical | LeadingControl | TrailingControl",
                default: "Explicit",
                description: "Selects how the control and its bound parts are arranged.",
            },
            ApiEntry {
                name: "field_label / field_description / field_error",
                value_type: "Native field part",
                default: "None",
                description: "Builds styled parts associated with the native control.",
            },
            ApiEntry {
                name: "field_errors",
                value_type: "Option<Stateful<Div>>",
                default: "None",
                description: "Formats multiple validation messages.",
            },
            ApiEntry {
                name: "field_group / fieldset / fieldset_legend",
                value_type: "Native layout or fieldset",
                default: "None",
                description: "Groups related fields and their legend.",
            },
            ApiEntry {
                name: "choice_card",
                value_type: "Field<Checkbox>",
                default: "None",
                description: "Presents a checkbox as a labeled choice card.",
            },
            ApiEntry {
                name: "field_separator",
                value_type: "Div",
                default: "None",
                description: "Separates adjacent field sections.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Basic",
                description: "",
                max_width: 400.,
                source: include_str!("field.rs"),
                create: |window, cx| {
                    preview_view("flow-field", field::FieldPreview::new, window, cx)
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "field-textarea",
                title: "With Textarea",
                description: "A multiline value with a label and description.",
                max_width: 400.,
                source: include_str!("field_textarea.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-field-textarea",
                        field_textarea::FieldTextareaPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "field-checkbox",
                title: "Checkbox",
                description: "Place a label and description beside a checkbox.",
                max_width: 400.,
                source: include_str!("field_checkbox.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-field-checkbox",
                        field_checkbox::FieldCheckboxPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "field-choice",
                title: "Choice card",
                description: "Select a choice through a labeled card.",
                max_width: 400.,
                source: include_str!("field_choice.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-field-choice",
                        field_choice::FieldChoicePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "field-fieldset",
                title: "Fieldset",
                description: "Group related fields under a shared legend.",
                max_width: 400.,
                source: include_str!("field_fieldset.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-field-fieldset",
                        field_fieldset::FieldFieldsetPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "field-errors",
                title: "Errors",
                description: "Show validation messages associated with the control.",
                max_width: 400.,
                source: include_str!("field_errors.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-field-errors",
                        field_errors::FieldErrorsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "field-separator",
                title: "Separator",
                description: "Separate sections with an optional label.",
                max_width: 400.,
                source: include_str!("field_separator.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-field-separator",
                        field_separator::FieldSeparatorPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::input_group;
pub use kinu_gallery_components::input_group_anatomy;
pub use kinu_gallery_components::input_group_compact;
pub use kinu_gallery_components::input_group_disabled;
pub use kinu_gallery_components::input_group_error;
pub use kinu_gallery_components::input_group_multiple;
compiled_anatomy!(
    input_group_anatomy::FlowInputGroupAnatomy,
    input_group_anatomy::FlowInputGroupAnatomy::new
);

pub(super) fn input_group_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add input-group",
        ),
        manual: Some("component-input-group"),
        summary: "Labeled text fields with shared fluid hover and native validation and focus.",
        guidelines: &[
            "Keep each field value in your application and update it in on_change.",
            "Give each field a stable, unique ID.",
            "Use named icons for leading field illustrations.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
        ],
        anatomy: include_str!("input_group_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "InputGroup::new(id).field(field)",
                value_type: "InputGroup",
                default: "Required",
                description: "Creates an explicit group of labeled text fields.",
            },
            ApiEntry {
                name: "InputField::new(id, label, value)",
                value_type: "InputField",
                default: "Required",
                description: "Creates a controlled text field with its accessible label.",
            },
            ApiEntry {
                name: "icon(name)",
                value_type: "IconName",
                default: "None",
                description: "Adds a leading icon that follows hover and focus.",
            },
            ApiEntry {
                name: "error(message)",
                value_type: "SharedString",
                default: "None",
                description: "Associates a validation message with the control.",
            },
            ApiEntry {
                name: "disabled(value) / read_only(value) / label_hidden(value)",
                value_type: "bool",
                default: "false",
                description: "Controls editing and label visibility while retaining its accessible name.",
            },
            ApiEntry {
                name: "on_change(callback)",
                value_type: "SharedString callback",
                default: "None",
                description: "Requests an application-owned value change.",
            },
            ApiEntry {
                name: "tokens(value)",
                value_type: "ComponentTheme",
                default: "Application theme",
                description: "Sets the shared size, shape, typography and color values.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Basic",
                description: "",
                max_width: 400.,
                source: include_str!("input_group.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-group",
                        input_group::InputGroupPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-group-multiple",
                title: "Multiple fields",
                description: "Share a fluid hover cue between labeled fields.",
                max_width: 400.,
                source: include_str!("input_group_multiple.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-group-multiple",
                        input_group_multiple::InputGroupMultiplePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-group-error",
                title: "Error state",
                description: "Associate validation feedback with a field.",
                max_width: 400.,
                source: include_str!("input_group_error.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-group-error",
                        input_group_error::InputGroupErrorPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-group-compact",
                title: "Compact",
                description: "Use the compact size ladder.",
                max_width: 400.,
                source: include_str!("input_group_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-group-compact",
                        input_group_compact::InputGroupCompactPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "input-group-disabled",
                title: "Disabled",
                description: "Keep an unavailable field visible.",
                max_width: 400.,
                source: include_str!("input_group_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-input-group-disabled",
                        input_group_disabled::InputGroupDisabledPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::select;
pub use kinu_gallery_components::select_anatomy;
pub use kinu_gallery_components::select_disabled;
pub use kinu_gallery_components::select_error;
pub use kinu_gallery_components::select_groups;
pub use kinu_gallery_components::select_icons;
pub use kinu_gallery_components::select_scrollable;
pub use kinu_gallery_components::select_variants;
compiled_anatomy!(
    select_anatomy::FlowSelectAnatomy,
    select_anatomy::FlowSelectAnatomy::new
);

pub(super) fn select_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some(
            "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu>\ncargo kinu add select",
        ),
        manual: Some("component-select"),
        summary: "A controlled selection menu with fluid highlights, named icons and a scrollable list.",
        guidelines: &[
            "Keep the selection and open state in your application and update them in the native change callbacks.",
            "Give each option a stable value and accessible label.",
            "Use SelectStyle to edit the trigger variant, surface and shared design values.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
        ],
        anatomy: include_str!("select_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "select(id, selection, open, style.clone(), window, cx)",
                value_type: "kinu_ui::Select<T>",
                default: "Required",
                description: "Returns the native controlled Select with editable presentation.",
            },
            ApiEntry {
                name: "SelectStyle::new(tokens.clone())",
                value_type: "SelectStyle",
                default: "Bordered",
                description: "Sets the trigger variant, surface and size, shape, typography and color values.",
            },
            ApiEntry {
                name: "SelectVariant",
                value_type: "Bordered | Borderless",
                default: "Bordered",
                description: "Chooses the trigger treatment.",
            },
            ApiEntry {
                name: "item / group",
                value_type: "Native Select item or group",
                default: "None",
                description: "Adds typed options through the native Select API.",
            },
            ApiEntry {
                name: "select_icon / trigger_icon",
                value_type: "Icon presentation",
                default: "None",
                description: "Creates a named icon that follows the native part state.",
            },
            ApiEntry {
                name: "select_error",
                value_type: "FieldError",
                default: "None",
                description: "Builds validation feedback associated with the control.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Basic",
                description: "",
                max_width: 400.,
                source: include_str!("select.rs"),
                create: |window, cx| {
                    preview_view("flow-select", select::SelectPreview::new, window, cx)
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "select-variants",
                title: "Variants",
                description: "Choose bordered or borderless presentation.",
                max_width: 400.,
                source: include_str!("select_variants.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-select-variants",
                        select_variants::SelectVariantsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "select-icons",
                title: "With icons",
                description: "Add named icons to the trigger and options.",
                max_width: 400.,
                source: include_str!("select_icons.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-select-icons",
                        select_icons::SelectIconsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "select-groups",
                title: "Groups",
                description: "Organize related options under labels.",
                max_width: 400.,
                source: include_str!("select_groups.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-select-groups",
                        select_groups::SelectGroupsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "select-scrollable",
                title: "Scrollable",
                description: "Navigate a long list with scrollbars and fading edges.",
                max_width: 400.,
                source: include_str!("select_scrollable.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-select-scrollable",
                        select_scrollable::SelectScrollablePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "select-error",
                title: "Error state",
                description: "Associate validation feedback with the control.",
                max_width: 400.,
                source: include_str!("select_error.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-select-error",
                        select_error::SelectErrorPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "select-disabled",
                title: "Disabled",
                description: "Keep an unavailable selection visible.",
                max_width: 400.,
                source: include_str!("select_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-select-disabled",
                        select_disabled::SelectDisabledPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}
pub use kinu_gallery_components::banner;
pub use kinu_gallery_components::banner_actions;
pub use kinu_gallery_components::banner_anatomy;
pub use kinu_gallery_components::banner_fixed;
pub use kinu_gallery_components::banner_icon;
pub use kinu_gallery_components::banner_statuses;
pub use kinu_gallery_components::banner_sticky;
compiled_anatomy!(
    banner_anatomy::FlowBannerAnatomy,
    banner_anatomy::FlowBannerAnatomy::new
);

pub(super) fn banner_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add banner"),
        manual: Some("component-banner"),
        summary: "A status notice with a colored icon, optional details and actions, and a collapsing dismissal.",
        guidelines: &[
            "Keep the open value in your application and accept changes through on_open_change.",
            "Use warning or error for urgent announcements; other statuses use polite announcements.",
            "Write the primary action first to keep keyboard navigation in a useful order.",
            "Use Sticky inside a scroll container to keep the notice visible while its surrounding content scrolls.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
        ],
        anatomy: include_str!("banner_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "banner(id, open, status, contrast, placement, window, cx)",
                value_type: "kinu_ui::Banner",
                default: "Required",
                description: "Creates the controlled native notice with editable presentation.",
            },
            ApiEntry {
                name: "BannerStatus",
                value_type: "Default | Info | Success | Warning | Error",
                default: "Required",
                description: "Selects the icon tone and announcement priority.",
            },
            ApiEntry {
                name: "BannerContrast",
                value_type: "Low | High",
                default: "Required",
                description: "Chooses a neutral background or a status-tinted wash.",
            },
            ApiEntry {
                name: "BannerPlacement",
                value_type: "Inline | Sticky",
                default: "Required",
                description: "Places the notice in normal flow or pins it within its nearest scroll container.",
            },
            ApiEntry {
                name: "title / description / icon",
                value_type: "Text or fresh content slot",
                default: "None",
                description: "Supplies the notice content; icon replaces the default status glyph.",
            },
            ApiEntry {
                name: "action",
                value_type: "BannerAction",
                default: "None",
                description: "Adds a fresh action slot with primary, secondary, or quiet visual priority.",
            },
            ApiEntry {
                name: "dismiss_icon / dismiss_label",
                value_type: "Fresh icon slot / text",
                default: "None / Dismiss",
                description: "Adds the native dismiss button and its accessible name.",
            },
            ApiEntry {
                name: "action_button(facts, variant, window, cx)",
                value_type: "Button",
                default: "None",
                description: "Styles a compact action and keeps the native action's focus handle.",
            },
            ApiEntry {
                name: "accessibility_label / accessibility_description",
                value_type: "Text",
                default: "Title / description",
                description: "Sets the accessible name and description when supplying custom content slots.",
            },
            ApiEntry {
                name: "on_open_change",
                value_type: "Fn(bool, Window, App)",
                default: "None",
                description: "Requests dismissal without changing the application's controlled value.",
            },
            ApiEntry {
                name: "surrounding_gap",
                value_type: "Pixels",
                default: "0",
                description: "Reuses the surrounding column's gap so dismissal also reclaims its spacing.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Basic",
                description: "",
                max_width: 560.,
                source: include_str!("banner.rs"),
                create: |window, cx| {
                    preview_view("flow-banner", banner::BannerPreview::new, window, cx)
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "banner-statuses",
                title: "Statuses",
                description: "Five statuses in low and high contrast.",
                max_width: 560.,
                source: include_str!("banner_statuses.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-banner-statuses",
                        banner_statuses::BannerStatusesPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "banner-actions",
                title: "Actions",
                description: "The primary action trails the title or leads below the details.",
                max_width: 520.,
                source: include_str!("banner_actions.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-banner-actions",
                        banner_actions::BannerActionsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "banner-fixed",
                title: "Fixed",
                description: "An edge-to-edge notice above scrolling page content.",
                max_width: 560.,
                source: include_str!("banner_fixed.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-banner-fixed",
                        banner_fixed::BannerFixedPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "banner-icon",
                title: "Custom icon",
                description: "Replace the status glyph with a named icon.",
                max_width: 520.,
                source: include_str!("banner_icon.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-banner-icon",
                        banner_icon::BannerIconPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "banner-sticky",
                title: "Sticky",
                description: "The header scrolls away while the notice stays at the scroll container's edge.",
                max_width: 560.,
                source: include_str!("banner_sticky.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-banner-sticky",
                        banner_sticky::BannerStickyPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::dropdown;
pub use kinu_gallery_components::dropdown_anatomy;
pub use kinu_gallery_components::dropdown_submenus;

compiled_anatomy!(
    dropdown_anatomy::FlowDropdownAnatomy,
    dropdown_anatomy::FlowDropdownAnatomy::new
);

pub(super) fn dropdown_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add dropdown-menu"),
        manual: Some("component-dropdown"),
        summary: "Displays actions and choices from a trigger.",
        guidelines: &[
            "Keep the open value in your application and accept requests through on_open_change.",
            "For submenus, keep the accepted path and update it through on_open_path_change.",
            "Use native item, group, and selection builders on the returned Menu.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
        ],
        anatomy: include_str!("dropdown_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "dropdown_menu(id, open, trigger, style.clone(), window, cx)",
                value_type: "kinu_ui::Menu<T>",
                default: "Required",
                description: "Creates a controlled menu with a button trigger.",
            },
            ApiEntry {
                name: "dropdown_menu_with_trigger(id, open, trigger, style.clone(), window, cx)",
                value_type: "kinu_ui::Menu<T>",
                default: "Required",
                description: "Uses an application-styled kinu_ui::Button as the trigger.",
            },
            ApiEntry {
                name: "DropdownStyle::new(tokens.clone())",
                value_type: "DropdownStyle",
                default: "Required",
                description: "Supplies the editable color, typography, shape, size, and motion tokens.",
            },
            ApiEntry {
                name: "DropdownStyle.surface",
                value_type: "SurfaceLevel",
                default: "Three",
                description: "Chooses the popup surface color.",
            },
            ApiEntry {
                name: "dropdown_icon(name, cx)",
                value_type: "Fresh icon renderer",
                default: "None",
                description: "Renders a named icon from the registered row's interaction and selection state.",
            },
            ApiEntry {
                name: "dropdown_submenu(id, label)",
                value_type: "kinu_ui::MenuSubmenu<T>",
                default: "None",
                description: "Places a child menu beside its trigger row.",
            },
            ApiEntry {
                name: "on_open_change",
                value_type: "Fn(bool, MenuOpenChangeReason, Window, App)",
                default: "None",
                description: "Requests a change to the application's open value.",
            },
            ApiEntry {
                name: "open_path / on_open_path_change",
                value_type: "Vec<ElementId> / callback",
                default: "Empty / None",
                description: "Supplies and updates the accepted root-to-submenu path.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Triggered menu",
                description: "",
                max_width: 360.,
                source: include_str!("dropdown.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-dropdown",
                        dropdown::DropdownPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "dropdown-submenus",
                title: "Submenus",
                description: "Move to a submenu across neighboring rows while its trigger stays highlighted.",
                max_width: 360.,
                source: include_str!("dropdown_submenus.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-dropdown-submenus",
                        dropdown_submenus::DropdownSubmenusPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::calendar;
pub use kinu_gallery_components::calendar_anatomy;
pub use kinu_gallery_components::calendar_available;
pub use kinu_gallery_components::calendar_booked;
pub use kinu_gallery_components::calendar_detail;
pub use kinu_gallery_components::calendar_range;
pub use kinu_gallery_components::calendar_stacked;
pub use kinu_gallery_components::calendar_week_numbers;
compiled_anatomy!(
    calendar_anatomy::FlowCalendarAnatomy,
    calendar_anatomy::FlowCalendarAnatomy::new
);

pub(super) fn calendar_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add calendar"),
        manual: Some("component-calendar"),
        summary: "A date grid for choosing a date or range.",
        guidelines: &[
            "Keep the selected date and displayed month in your application.",
            "Accept selection and month requests through on_change and on_month_change.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
        ],
        anatomy: include_str!("calendar_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "calendar(id, value, month, today, window, cx)",
                value_type: "kinu_ui::Calendar",
                default: "Required",
                description: "Applies editable presentation to the native controlled calendar.",
            },
            ApiEntry {
                name: "calendar_with_cell_size",
                value_type: "Factory",
                default: "Token size",
                description: "Sets the day, caption and weekday dimensions together.",
            },
            ApiEntry {
                name: "orientation",
                value_type: "CalendarOrientation",
                default: "Auto",
                description: "Uses horizontal, vertical or parent-width responsive month placement.",
            },
            ApiEntry {
                name: "fill",
                value_type: "bool",
                default: "false",
                description: "Stretches day columns to the parent width while capping button and row height at the cell size.",
            },
            ApiEntry {
                name: "number_of_months",
                value_type: "NonZeroUsize",
                default: "1",
                description: "Sets how many consecutive months to display.",
            },
            ApiEntry {
                name: "booked_dates / available_dates",
                value_type: "Date predicate",
                default: "Unrestricted",
                description: "Restricts selectable dates and prevents a range from crossing unavailable dates.",
            },
            ApiEntry {
                name: "day_detail",
                value_type: "Optional detail slot",
                default: "None",
                description: "Adds custom day content and its accessible description.",
            },
            ApiEntry {
                name: "show_week_numbers",
                value_type: "Builder",
                default: "Hidden",
                description: "Shows ISO week numbers with Monday-first weekdays.",
            },
            ApiEntry {
                name: "on_change",
                value_type: "Callback",
                default: "None",
                description: "Requests a change to the application's selected date.",
            },
            ApiEntry {
                name: "on_month_change",
                value_type: "Callback",
                default: "None",
                description: "Requests a change to the displayed month.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Single",
                description: "",
                max_width: 360.,
                source: include_str!("calendar.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-calendar",
                        calendar::CalendarPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "calendar-range",
                title: "Range",
                description: "",
                max_width: 544.,
                source: include_str!("calendar_range.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-calendar-range",
                        calendar_range::CalendarRangePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "calendar-stacked",
                title: "Stacked months",
                description: "",
                max_width: 360.,
                source: include_str!("calendar_stacked.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-calendar-stacked",
                        calendar_stacked::CalendarStackedPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "calendar-booked",
                title: "Booked and unavailable",
                description: "",
                max_width: 360.,
                source: include_str!("calendar_booked.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-calendar-booked",
                        calendar_booked::CalendarBookedPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "calendar-available",
                title: "Available weekdays",
                description: "",
                max_width: 360.,
                source: include_str!("calendar_available.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-calendar-available",
                        calendar_available::CalendarAvailablePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "calendar-detail",
                title: "Cell size",
                description: "",
                max_width: 408.,
                source: include_str!("calendar_detail.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-calendar-detail",
                        calendar_detail::CalendarDetailPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "calendar-week-numbers",
                title: "Week numbers",
                description: "",
                max_width: 360.,
                source: include_str!("calendar_week_numbers.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-calendar-week-numbers",
                        calendar_week_numbers::CalendarWeekNumbersPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::breadcrumb;
pub use kinu_gallery_components::breadcrumb_anatomy;
pub use kinu_gallery_components::breadcrumb_collapsed;
pub use kinu_gallery_components::breadcrumb_compact;
pub use kinu_gallery_components::breadcrumb_dropdown;
pub use kinu_gallery_components::breadcrumb_dropdown_hover;
pub use kinu_gallery_components::breadcrumb_expand;
pub use kinu_gallery_components::breadcrumb_icons;
pub use kinu_gallery_components::breadcrumb_long;
pub use kinu_gallery_components::breadcrumb_overflow;
pub use kinu_gallery_components::breadcrumb_separator;
compiled_anatomy!(
    breadcrumb_anatomy::FlowBreadcrumbAnatomy,
    breadcrumb_anatomy::FlowBreadcrumbAnatomy::new
);

pub(super) fn breadcrumb_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add breadcrumb"),
        manual: Some("component-breadcrumb"),
        summary: "A trail of links leading to the current page.",
        guidelines: &[
            "Keep navigation destinations on native links and identify the current page explicitly.",
            "Own expanded and menu-open values in your application.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
        ],
        anatomy: include_str!("breadcrumb_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "Breadcrumb::new(id).step(step)",
                value_type: "Breadcrumb",
                default: "Required",
                description: "Builds an accessible navigation trail from native links, actions, menus and the current page.",
            },
            ApiEntry {
                name: "Step::link / link_element",
                value_type: "Step",
                default: "None",
                description: "Retains the native link's URL and activation callback.",
            },
            ApiEntry {
                name: "Step::current",
                value_type: "Step",
                default: "None",
                description: "Identifies the current page without making it focusable.",
            },
            ApiEntry {
                name: "Step::menu",
                value_type: "Step",
                default: "None",
                description: "Supplies a prepared native button to a controlled menu factory.",
            },
            ApiEntry {
                name: "collapsed / collapse",
                value_type: "Hidden-step slot",
                default: "None",
                description: "Presents hidden middle steps through a caller-owned action or menu.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Basic",
                description: "",
                max_width: 360.,
                source: include_str!("breadcrumb.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-breadcrumb",
                        breadcrumb::BreadcrumbPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "breadcrumb-compact",
                title: "Compact",
                description: "",
                max_width: 360.,
                source: include_str!("breadcrumb_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-breadcrumb-compact",
                        breadcrumb_compact::BreadcrumbCompactPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "breadcrumb-icons",
                title: "Icons",
                description: "",
                max_width: 440.,
                source: include_str!("breadcrumb_icons.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-breadcrumb-icons",
                        breadcrumb_icons::BreadcrumbIconsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "breadcrumb-separator",
                title: "Custom separator",
                description: "",
                max_width: 440.,
                source: include_str!("breadcrumb_separator.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-breadcrumb-separator",
                        breadcrumb_separator::BreadcrumbSeparatorPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "breadcrumb-long",
                title: "Long labels",
                description: "",
                max_width: 440.,
                source: include_str!("breadcrumb_long.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-breadcrumb-long",
                        breadcrumb_long::BreadcrumbLongPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "breadcrumb-expand",
                title: "Expand in place",
                description: "",
                max_width: 560.,
                source: include_str!("breadcrumb_expand.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-breadcrumb-expand",
                        breadcrumb_expand::BreadcrumbExpandPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "breadcrumb-dropdown",
                title: "Click to open",
                description: "",
                max_width: 440.,
                source: include_str!("breadcrumb_dropdown.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-breadcrumb-dropdown",
                        breadcrumb_dropdown::BreadcrumbDropdownPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "breadcrumb-collapsed",
                title: "Collapsed",
                description: "",
                max_width: 440.,
                source: include_str!("breadcrumb_collapsed.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-breadcrumb-collapsed",
                        breadcrumb_collapsed::BreadcrumbCollapsedPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "breadcrumb-dropdown-hover",
                title: "Open on hover",
                description: "",
                max_width: 440.,
                source: include_str!("breadcrumb_dropdown_hover.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-breadcrumb-dropdown-hover",
                        breadcrumb_dropdown_hover::BreadcrumbDropdownHoverPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "breadcrumb-overflow",
                title: "Overflow",
                description: "",
                max_width: 600.,
                source: include_str!("breadcrumb_overflow.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-breadcrumb-overflow",
                        breadcrumb_overflow::BreadcrumbOverflowPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

pub use kinu_gallery_components::checkbox_group;
pub use kinu_gallery_components::checkbox_group_anatomy;
compiled_anatomy!(
    checkbox_group_anatomy::FlowCheckboxGroupAnatomy,
    checkbox_group_anatomy::anatomy
);
pub(super) fn checkbox_group_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add checkbox-group"),
        manual: Some("component-checkbox-group"),
        summary: "A group of independent choices with joined selection backgrounds.",
        guidelines: &[
            "Keep selected values in your application and accept updates through on_change.",
            "Use arrows to move focus and Space or Enter to toggle a choice.",
            "Initialize the application theme with theme::install(cx) before opening a window.",
        ],
        anatomy: include_str!("checkbox_group_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "checkbox_group(id, selected, cx)",
                value_type: "kinu_ui::CheckboxGroup<T>",
                default: "Required",
                description: "Applies editable presentation to independent native checkbox choices.",
            },
            ApiEntry {
                name: "checkbox_item(id, value, label, cx)",
                value_type: "kinu_ui::CheckboxGroupItem<T>",
                default: "Required",
                description: "Creates a choice with native input and accessibility semantics.",
            },
            ApiEntry {
                name: "on_change",
                value_type: "Callback",
                default: "None",
                description: "Requests updates to the application's selected values.",
            },
        ],
        example: None,
        previews: &[PreviewDefinition {
            frame: PreviewFrame::Standard,
            id: "main-preview",
            title: "Basic",
            description: "",
            max_width: 360.,
            source: include_str!("checkbox_group.rs"),
            create: |window, cx| {
                preview_view(
                    "flow-checkbox-group",
                    checkbox_group::CheckboxGroupPreview::new,
                    window,
                    cx,
                )
            },
        }],
    }
}

pub use kinu_gallery_components::combobox;
pub use kinu_gallery_components::combobox_anatomy;
pub use kinu_gallery_components::combobox_borderless;
pub use kinu_gallery_components::combobox_clear;
pub use kinu_gallery_components::combobox_compact;
pub use kinu_gallery_components::combobox_disabled;
pub use kinu_gallery_components::combobox_invalid;
pub use kinu_gallery_components::combobox_icons;
pub use kinu_gallery_components::combobox_long_list;
pub use kinu_gallery_components::combobox_multiple;
pub use kinu_gallery_components::combobox_create;
pub use kinu_gallery_components::combobox_hide_selected;

compiled_anatomy!(
    combobox_anatomy::FlowComboboxAnatomy,
    combobox_anatomy::FlowComboboxAnatomy::new
);

pub(super) fn combobox_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add combobox"),
        manual: Some("component-combobox"),
        summary: "Type to filter a list. Choose one option or several.",
        guidelines: &[
            "Keep the query, selection, and open state in your application.",
            "Use Selection::Single or Selection::Multiple to choose the selection mode.",
        ],
        anatomy: include_str!("combobox_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "combobox(id, selected, query, open, style, window, cx)",
                value_type: "kinu_ui::Combobox<T>",
                default: "Required",
                description: "Decorates the native controlled field and candidate list.",
            },
            ApiEntry {
                name: "ComboboxStyle",
                value_type: "Presentation",
                default: "Bordered",
                description: "Configures source-owned appearance and common theme settings.",
            },
            ApiEntry {
                name: "items / filter",
                value_type: "Native Combobox API",
                default: "No items",
                description: "Supplies typed options and optional filtering.",
            },
            ApiEntry {
                name: "on_create / create_label",
                value_type: "Native creation callback and label formatter",
                default: "None",
                description: "The creation callback adds its returned candidate to application-owned items before requesting selection.",
            },
            ApiEntry {
                name: "hide_selected / map_parts_presentation",
                value_type: "Native visibility and empty-result presentation",
                default: "Visible candidates",
                description: "Hides picked rows without unregistering their values and distinguishes empty-result reasons.",
            },
            ApiEntry {
                name: "on_query_change / on_selection_change / on_open_change",
                value_type: "Callbacks",
                default: "None",
                description: "Applies native requests to application-owned state.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Basic",
                description: "",
                max_width: 400.,
                source: include_str!("combobox.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-combobox-basic",
                        combobox::ComboboxPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "combobox-icons",
                title: "With icons",
                description: "",
                max_width: 400.,
                source: include_str!("combobox_icons.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-combobox-icons",
                        combobox_icons::ComboboxIconsPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "combobox-multiple",
                title: "Multiple selection",
                description: "",
                max_width: 400.,
                source: include_str!("combobox_multiple.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-combobox-multiple",
                        combobox_multiple::ComboboxMultiplePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "combobox-create",
                title: "Create from the query",
                description: "",
                max_width: 400.,
                source: include_str!("combobox_create.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-combobox-create",
                        combobox_create::ComboboxCreatePreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "combobox-hide-selected",
                title: "Hide picked rows",
                description: "",
                max_width: 400.,
                source: include_str!("combobox_hide_selected.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-combobox-hide-selected",
                        combobox_hide_selected::ComboboxHideSelectedPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "combobox-borderless",
                title: "Borderless",
                description: "",
                max_width: 400.,
                source: include_str!("combobox_borderless.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-combobox-borderless",
                        combobox_borderless::ComboboxBorderlessPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "combobox-compact",
                title: "Compact",
                description: "",
                max_width: 400.,
                source: include_str!("combobox_compact.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-combobox-compact",
                        combobox_compact::ComboboxCompactPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "combobox-clear",
                title: "Clearable",
                description: "",
                max_width: 400.,
                source: include_str!("combobox_clear.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-combobox-clear",
                        combobox_clear::ComboboxClearPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "combobox-disabled",
                title: "Disabled",
                description: "",
                max_width: 400.,
                source: include_str!("combobox_disabled.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-combobox-disabled",
                        combobox_disabled::ComboboxDisabledPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "combobox-invalid",
                title: "Invalid",
                description: "",
                max_width: 400.,
                source: include_str!("combobox_invalid.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-combobox-invalid",
                        combobox_invalid::ComboboxInvalidPreview::new,
                        window,
                        cx,
                    )
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "combobox-long",
                title: "Long list",
                description: "",
                max_width: 400.,
                source: include_str!("combobox_long_list.rs"),
                create: |window, cx| {
                    preview_view(
                        "flow-combobox-long",
                        combobox_long_list::ComboboxLongListPreview::new,
                        window,
                        cx,
                    )
                },
            },
        ],
    }
}

compiled_anatomy!(command_anatomy::FlowCommandAnatomy, command_anatomy::FlowCommandAnatomy::new);

pub(super) fn command_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add command"),
        manual: Some("component-command"),
        summary: "Search and run commands from a keyboard-driven list.",
        guidelines: &["Keep the search query in your application and handle activation through on_activate."],
        anatomy: include_str!("command_anatomy.rs"),
        api: &[
            ApiEntry { name: "command(id, query, style, window, cx)", value_type: "kinu_ui::Command<T>", default: "Required", description: "Applies editable presentation to the native command collection." },
            ApiEntry { name: "command_item(id, value, label, icon, style)", value_type: "kinu_ui::CommandItem<T>", default: "Required", description: "Creates a native command with an icon and state-dependent presentation." },
            ApiEntry { name: "on_query_change / on_activate", value_type: "Callback", default: "None", description: "Receives controlled query changes and command activation." },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview", title: "Basic", description: "", max_width: 520.,
                source: include_str!("command.rs"),
                create: |window, cx| preview_view("flow-command", command::CommandPreview::new, window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "command-details", title: "Descriptions and shortcuts", description: "", max_width: 520.,
                source: include_str!("command_details.rs"),
                create: |window, cx| preview_view("flow-command-details", command_details::CommandDetailsPreview::new, window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "command-compact", title: "Compact", description: "", max_width: 520.,
                source: include_str!("command_compact.rs"),
                create: |window, cx| preview_view("flow-command-compact", command_compact::CommandCompactPreview::new, window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "command-suggestions", title: "Suggestions", description: "", max_width: 520.,
                source: include_str!("command_suggestions.rs"),
                create: |window, cx| preview_view("flow-command-suggestions", command_suggestions::CommandSuggestionsPreview::new, window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "command-tabs", title: "Tabs", description: "", max_width: 520.,
                source: include_str!("command_tabs.rs"),
                create: |window, cx| preview_view("flow-command-tabs", command_tabs::CommandTabsPreview::new, window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "command-filters", title: "Filters", description: "", max_width: 520.,
                source: include_str!("command_filters.rs"),
                create: |window, cx| preview_view("flow-command-filters", command_filters::CommandFiltersPreview::new, window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "command-filters-tabs", title: "Tabs and filters", description: "", max_width: 520.,
                source: include_str!("command_filters_tabs.rs"),
                create: |window, cx| preview_view("flow-command-filters-tabs", command_filters_tabs::CommandFiltersTabsPreview::new, window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "command-footer", title: "Footer", description: "", max_width: 520.,
                source: include_str!("command_footer.rs"),
                create: |window, cx| preview_view("flow-command-footer", command_footer::CommandFooterPreview::new, window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "command-custom-rows", title: "Custom rows", description: "", max_width: 520.,
                source: include_str!("command_custom_rows.rs"),
                create: |window, cx| preview_view("flow-command-custom-rows", command_custom_rows::CommandCustomRowsPreview::new, window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "command-dialog", title: "Dialog", description: "", max_width: 520.,
                source: include_str!("command_dialog.rs"),
                create: |window, cx| preview_view("flow-command-dialog", command_dialog::CommandDialogPreview::new, window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "command-shortcut", title: "Dialog shortcut", description: "", max_width: 520.,
                source: include_str!("command_shortcut.rs"),
                create: |window, cx| preview_view("flow-command-shortcut", command_shortcut::CommandShortcutPreview::new, window, cx),
            },
        ],
    }
}

compiled_anatomy!(table_anatomy::FlowTableAnatomy, table_anatomy::FlowTableAnatomy::new);

pub(super) fn table_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add table"),
        manual: Some("component-table"),
        summary: "A semantic table with shared column widths and fluid row highlighting.",
        guidelines: &["Describe columns and rows as data, and keep selected row identities in your application."],
        anatomy: include_str!("table_anatomy.rs"),
        api: &[
            ApiEntry { name: "table(id, window, cx)", value_type: "kinu_ui::Table", default: "Required", description: "Applies editable presentation to the native table." },
            ApiEntry { name: "columns / rows", value_type: "TableColumn / TableRow", default: "Required", description: "Shares intrinsic column measurements across the header and body." },
            ApiEntry { name: "selected", value_type: "Row IDs", default: "Empty", description: "Displays controlled selection, merging adjacent selected rows." },
            ApiEntry { name: "empty / TableEmpty::rows", value_type: "TableEmpty / usize", default: "3 rows", description: "Spans all columns and reserves height when there are no records." },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard, id: "main-preview", title: "Basic", description: "", max_width: 566.,
                source: include_str!("table.rs"),
                create: |window, cx| preview_view("flow-table", table::TablePreview::new, window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard, id: "table-empty", title: "Empty", description: "", max_width: 566.,
                source: include_str!("table_empty.rs"),
                create: |window, cx| preview_view("flow-table-empty", table_empty::TableEmptyPreview::new, window, cx),
            },
        ],
    }
}

compiled_anatomy!(data_table_anatomy::FlowDataTableAnatomy, data_table_anatomy::FlowDataTableAnatomy::new);

pub(super) fn data_table_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add data-table"),
        manual: Some("component-data-table"),
        summary: "A virtualized table for large datasets with shared column widths and editable presentation.",
        guidelines: &["Provide fixed or proportional column widths and keep selected row identities in your application."],
        anatomy: include_str!("data_table_anatomy.rs"),
        api: &[
            ApiEntry { name: "data_table(id, row_count, row_factory, window, cx)", value_type: "kinu_ui::DataTable", default: "Required", description: "Builds visible fixed-height rows lazily with shared fixed or proportional columns." },
            ApiEntry { name: "viewport_height / track_scroll", value_type: "Pixels / UniformListScrollHandle", default: "Required / Internal", description: "Sets the body viewport and connects an application-owned scroll handle." },
            ApiEntry { name: "scroll_fade", value_type: "ScrollFade", default: "None", description: "Optionally fades the scrollable body while keeping the header and scrollbar visible." },
            ApiEntry { name: "selected", value_type: "Row IDs", default: "Empty", description: "Displays application-owned selected row identities." },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard, id: "main-preview", title: "Large dataset", description: "Browse 10,000 members with two selected rows.", max_width: 566.,
                source: include_str!("data_table.rs"),
                create: |window, cx| preview_view("flow-data-table", data_table::DataTablePreview::new, window, cx),
            },
        ],
    }
}


pub(super) fn separator_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add separator"),
        manual: Some("component-separator"),
        summary: "Separate content regions with horizontal or vertical boundaries.",
        guidelines: &[
            "Use semantic separators for meaningful content boundaries.",
            "Use decorative separators when nearby content already conveys the grouping.",
            "Let vertical separators stretch within a container that owns its height.",
        ],
        anatomy: include_str!("separator_anatomy.rs"),
        api: &[
            ApiEntry { name: "Separator::new(id)", value_type: "Separator", default: "Horizontal, semantic", description: "Uses the shared theme border color and a one-pixel line." },
            ApiEntry { name: "orientation", value_type: "Orientation", default: "Horizontal", description: "Changes the line direction without adding focus or activation." },
            ApiEntry { name: "kind", value_type: "SeparatorKind", default: "Semantic", description: "Controls whether the boundary is exposed to assistive technology." },
            ApiEntry { name: "GPUI style methods", value_type: "Styled", default: "Theme defaults", description: "Override dimensions and color on an individual separator." },
        ],
        example: None,
        previews: &[
            PreviewDefinition { frame: PreviewFrame::Standard, id: "main-preview", title: "Horizontal", description: "", source: include_str!("separator.rs"), max_width: 416., create: |window, cx| preview_view("component-separator-main", |_| kinu_gallery_components::separator::SeparatorPreview::new(), window, cx) },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "separator-vertical", title: "Vertical", description: "", source: include_str!("separator_vertical.rs"), max_width: 416., create: |window, cx| preview_view("component-separator-vertical", |_| kinu_gallery_components::separator_vertical::VerticalSeparatorPreview::new(), window, cx) },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "separator-custom", title: "Custom", description: "", source: include_str!("separator_custom.rs"), max_width: 416., create: |window, cx| preview_view("component-separator-custom", |_| kinu_gallery_components::separator_custom::CustomSeparatorPreview::new(), window, cx) },
        ],
    }
}

pub(super) fn aspect_ratio_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add aspect-ratio"),
        manual: Some("component-aspect-ratio"),
        summary: "Keep content at a chosen width-to-height ratio as its container changes.",
        guidelines: &[
            "Let the container determine width and the ratio determine height.",
            "Use native GPUI styles to set positioning, clipping, and image fit for your content.",
        ],
        anatomy: include_str!("aspect_ratio_anatomy.rs"),
        api: &[
            ApiEntry { name: "aspect_ratio(ratio)", value_type: "gpui::Div", default: "Required", description: "Uses native GPUI ratio layout; the ratio must be finite and positive." },
            ApiEntry { name: "GPUI style and child methods", value_type: "Styled / ParentElement", default: "Caller owned", description: "Sets width, decoration, and content using native GPUI APIs." },
        ],
        example: None,
        previews: &[
            PreviewDefinition { frame: PreviewFrame::Standard, id: "main-preview", title: "Ratios", description: "", source: include_str!("aspect_ratio.rs"), max_width: 416., create: |window, cx| preview_view("component-aspect-ratio", |_| kinu_gallery_components::aspect_ratio::AspectRatioPreview::new(), window, cx) },
        ],
    }
}

pub(super) fn progress_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add progress"),
        manual: Some("component-progress"),
        summary: "A progress indicator with application-owned values.",
        guidelines: &[
            "Supply the current value and numeric range through ProgressState.",
            "Use label for a visible accessible name, or accessibility_label when the name is not displayed.",
        ],
        anatomy: include_str!("progress_anatomy.rs"),
        api: &[
            ApiEntry { name: "Progress::new(id, state)", value_type: "ElementId, ProgressState", default: "Required", description: "Supplies the current value, minimum, and maximum." },
            ApiEntry { name: "label", value_type: "SharedString", default: "None", description: "Displays a label and uses it as the accessible name." },
            ApiEntry { name: "value_label", value_type: "SharedString", default: "None", description: "Displays a value label beside the visible label." },
            ApiEntry { name: "accessibility_label / value_text", value_type: "SharedString", default: "None", description: "Sets the accessible name and the description of the current value." },
        ],
        example: None,
        previews: &[
            PreviewDefinition { frame: PreviewFrame::Standard, id: "main-preview", title: "Default", description: "", source: include_str!("progress.rs"), max_width: 416., create: |window, cx| preview_view("component-progress-basic", |_| kinu_gallery_components::progress::BasicProgressExample::new(), window, cx) },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "label", title: "Label", description: "", source: include_str!("progress_label.rs"), max_width: 416., create: |window, cx| preview_view("component-progress-label", |_| kinu_gallery_components::progress_label::LabeledProgressExample::new(), window, cx) },
        ],
    }
}

pub(super) fn spinner_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add spinner",
                ),
                manual: Some("component-spinner"),
                summary: "An animated indicator that a task is in progress.",
                guidelines: &[
                    "Edit the installed source to customize the indicator.",
                    "Use size and text color styles to match the surrounding content.",
                    "Provide an accessible label when the loading status needs a more specific name.",
                ],
                anatomy: include_str!("spinner_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id)",
                        value_type: "ElementId",
                        default: "Required",
                        description: "Identifies the loading indicator and its animation state.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "Loading",
                        description: "Names the status indicator.",
                    },
                    ApiEntry {
                        name: "Styled",
                        value_type: "style methods",
                        default: "16px square; inherited color",
                        description: "Overrides the installed size, color, and presentation.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        max_width: 416.,
                        source: include_str!("spinner.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-spinner-basic",
                                |_| {
                                    kinu_gallery_components::spinner::BasicSpinnerExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "sizes",
                        title: "Sizes",
                        description: "",
                        max_width: 416.,
                        source: include_str!("spinner_sizes.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-spinner-sizes",
                                |_| {
                                    kinu_gallery_components::spinner_sizes::SpinnerSizesExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn skeleton_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add skeleton",
                ),
                manual: Some("component-skeleton"),
                summary: "A loading placeholder with a pulsing fill.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit the installed source and theme files to customize its presentation.",
                    "Match the placeholder dimensions to the content it represents.",
                ],
                anatomy: include_str!("skeleton_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id)",
                        value_type: "ElementId",
                        default: "Required",
                        description: "Identifies the placeholder and preserves its animation state.",
                    },
                    ApiEntry {
                        name: "Styled",
                        value_type: "style methods",
                        default: "Installed defaults",
                        description: "Sets dimensions, corners, fill, and other presentation values in the copied source or calling view.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        max_width: 416.,
                        source: include_str!("skeleton.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-skeleton-basic",
                                |_| {
                                    kinu_gallery_components::skeleton::BasicSkeletonExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "text",
                        title: "Text",
                        description: "",
                        max_width: 416.,
                        source: include_str!("skeleton_text.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-skeleton-text",
                                |_| {
                                    kinu_gallery_components::skeleton_text::TextSkeletonExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn label_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu> --base-color {base_color}\ncargo kinu add label\ncargo kinu add checkbox\ncargo kinu add input",
                ),
                manual: Some("component-label"),
                summary: "An accessible text label for a field control.",
                guidelines: &["Use the returned native element to apply final style overrides."],
                anatomy: include_str!("label_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "label(text, usage, disabled, window, cx)",
                        value_type: "FieldLabel",
                        default: "Required",
                        description: "Styles a native field label while Field supplies naming and activation.",
                    },
                    ApiEntry {
                        name: "LabelUsage",
                        value_type: "Default / Choice",
                        default: "Explicit",
                        description: "Selects text-field or choice-control typography.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "Explicit",
                        description: "Applies disabled presentation; disable the associated control separately.",
                    },
                    ApiEntry {
                        name: "Styled",
                        value_type: "native style methods",
                        default: "Installed presentation",
                        description: "Applies final caller-owned style overrides.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        max_width: 416.,
                        source: include_str!("label.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-label-basic",
                                |_| {
                                    kinu_gallery_components::label::BasicLabelExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "input-preview",
                        title: "With input",
                        description: "",
                        max_width: 416.,
                        source: include_str!("label_input.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-label-input",
                                |_| {
                                    kinu_gallery_components::label_input::InputLabelExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "disabled-preview",
                        title: "Disabled",
                        description: "",
                        max_width: 416.,
                        source: include_str!("label_disabled.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-label-disabled",
                                |_| {
                                    kinu_gallery_components::label_disabled::DisabledLabelExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn kbd_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add kbd",
                ),
                manual: Some("component-kbd"),
                summary: "Displays a keyboard key or shortcut hint.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit the installed source and theme files to customize its presentation.",
                    "Use KbdGroup to combine keys into a shortcut hint. Register the matching action separately.",
                ],
                anatomy: include_str!("kbd_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "Kbd::new()",
                        value_type: "Kbd",
                        default: "Installed defaults",
                        description: "Creates a static key hint; add text with child().",
                    },
                    ApiEntry {
                        name: "surface",
                        value_type: "KbdSurface",
                        default: "Inherited or Default",
                        description: "Selects Default, Tooltip, or InputGroup contrast for this key.",
                    },
                    ApiEntry {
                        name: "icon",
                        value_type: "impl IntoElement + Styled",
                        default: "None",
                        description: "Adds an icon, applying the default size only when it has no explicit dimensions.",
                    },
                    ApiEntry {
                        name: "KbdGroup::new()",
                        value_type: "KbdGroup",
                        default: "Empty",
                        description: "Creates an inline group of key hints and separators.",
                    },
                    ApiEntry {
                        name: "KbdSurface::scope",
                        value_type: "impl IntoElement",
                        default: "None",
                        description: "Provides surrounding-surface contrast to descendant key hints.",
                    },
                    ApiEntry {
                        name: "Styled / ParentElement",
                        value_type: "style methods / child elements",
                        default: "Installed defaults",
                        description: "Customizes presentation and content after the installed styles.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        max_width: 416.,
                        source: include_str!("kbd.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-kbd-basic",
                                |_| kinu_gallery_components::kbd::BasicKbdExample::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "group",
                        title: "Group",
                        description: "",
                        max_width: 416.,
                        source: include_str!("kbd_group.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-kbd-group",
                                |_| kinu_gallery_components::kbd_group::KbdGroupExample::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "icons",
                        title: "Icons",
                        description: "",
                        max_width: 416.,
                        source: include_str!("kbd_icons.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-kbd-icons",
                                |_| kinu_gallery_components::kbd_icons::KbdIconsExample::new(),
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn marker_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu> --base-color {base_color}\ncargo kinu add marker\ncargo kinu add icon",
                ),
                manual: Some("component-marker"),
                summary: "Displays an inline note, bordered row, or labelled separator.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit installed source and theme files to customize presentation.",
                    "Use the icon slot for decorative artwork and keep meaningful text in the content slot.",
                ],
                anatomy: include_str!("marker_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, content)",
                        value_type: "Marker, IntoElement",
                        default: "Required",
                        description: "Creates a marker with caller-owned text or arbitrary content.",
                    },
                    ApiEntry {
                        name: "variant",
                        value_type: "MarkerVariant::Default / Separator / Border",
                        default: "Default",
                        description: "Chooses an inline marker, labelled separator, or bordered row.",
                    },
                    ApiEntry {
                        name: "icon",
                        value_type: "IntoElement + Styled",
                        default: "None",
                        description: "Adds decorative artwork using the preset's inline dimensions.",
                    },
                    ApiEntry {
                        name: "icon_style / content_style",
                        value_type: "StyleRefinement",
                        default: "Installed presentation",
                        description: "Applies final caller-owned appearance to the individual slots.",
                    },
                    ApiEntry {
                        name: "Styled",
                        value_type: "native style methods",
                        default: "Installed presentation",
                        description: "Customizes the marker surface after the preset's presentation.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: include_str!("marker.rs"),
                        max_width: 384.,
                        create: |window, cx| {
                            preview_view(
                                "component-marker-basic",
                                |_| {
                                    kinu_gallery_components::marker::BasicMarkerExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "separator-preview",
                        title: "Separator",
                        description: "",
                        source: include_str!("marker_separator.rs"),
                        max_width: 384.,
                        create: |window, cx| {
                            preview_view(
                                "component-marker-separator",
                                |_| {
                                    kinu_gallery_components::marker_separator::SeparatorMarkerExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "border-preview",
                        title: "Border",
                        description: "",
                        source: include_str!("marker_border.rs"),
                        max_width: 384.,
                        create: |window, cx| {
                            preview_view(
                                "component-marker-border",
                                |_| {
                                    kinu_gallery_components::marker_border::BorderMarkerExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "icons-preview",
                        title: "Icons",
                        description: "",
                        source: include_str!("marker_icons.rs"),
                        max_width: 384.,
                        create: |window, cx| {
                            preview_view(
                                "component-marker-icons",
                                |_| {
                                    kinu_gallery_components::marker_icons::IconMarkerExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn avatar_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add avatar",
                ),
                manual: Some("component-avatar"),
                summary: "An avatar with an image and an editable fallback.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit the installed component and theme files to customize its presentation.",
                    "Provide an accessible label for the person or organization represented by the image.",
                    "Provide fallback content to show while the image is unavailable.",
                ],
                anatomy: include_str!("avatar_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id)",
                        value_type: "ElementId",
                        default: "Required",
                        description: "Identifies the avatar and preserves its image loading state.",
                    },
                    ApiEntry {
                        name: "size",
                        value_type: "AvatarSize",
                        default: "Default",
                        description: "Select Default, Sm, or Lg.",
                    },
                    ApiEntry {
                        name: "image",
                        value_type: "ImageSource",
                        default: "None",
                        description: "Loads an image through the primitive and crops it to cover the avatar.",
                    },
                    ApiEntry {
                        name: "fallback",
                        value_type: "impl IntoElement",
                        default: "None",
                        description: "Sets content shown while no loaded image is available.",
                    },
                    ApiEntry {
                        name: "fallback_delay",
                        value_type: "Duration",
                        default: "0 ms",
                        description: "Sets how long the fallback waits before its first display.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the avatar for assistive technology.",
                    },
                    ApiEntry {
                        name: "on_loading_status_change",
                        value_type: "callback",
                        default: "None",
                        description: "Receives the image loading status and any loading error.",
                    },
                    ApiEntry {
                        name: "image_style / fallback_style",
                        value_type: "StyleRefinement",
                        default: "Empty",
                        description: "Overrides the presentation of the corresponding slot.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        max_width: 416.,
                        source: include_str!("avatar.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-avatar-basic",
                                |_| {
                                    kinu_gallery_components::avatar::BasicAvatarExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "fallback",
                        title: "Fallback",
                        description: "",
                        max_width: 416.,
                        source: include_str!("avatar_fallback.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-avatar-fallback",
                                |_| {
                                    kinu_gallery_components::avatar_fallback::AvatarFallbackExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "sizes",
                        title: "Sizes",
                        description: "",
                        max_width: 416.,
                        source: include_str!("avatar_sizes.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-avatar-sizes",
                                |_| {
                                    kinu_gallery_components::avatar_sizes::AvatarSizesExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn alert_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu> --base-color {base_color}\ncargo kinu add alert\ncargo kinu add button",
                ),
                manual: Some("component-alert"),
                summary: "Displays a message with optional artwork and an action.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit the installed source and theme files to customize presentation.",
                    "Install Button when using the action example.",
                ],
                anatomy: include_str!("alert_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id)",
                        value_type: "Alert",
                        default: "Required",
                        description: "Creates an alert with its semantic alert role.",
                    },
                    ApiEntry {
                        name: "variant",
                        value_type: "AlertVariant::Default / Destructive",
                        default: "Default",
                        description: "Selects ordinary or destructive presentation.",
                    },
                    ApiEntry {
                        name: "title / description / paragraph",
                        value_type: "IntoElement",
                        default: "None",
                        description: "Supplies the title, description, and additional spaced paragraphs.",
                    },
                    ApiEntry {
                        name: "icon",
                        value_type: "IntoElement + Styled",
                        default: "None",
                        description: "Adds artwork with the preset icon size and alignment.",
                    },
                    ApiEntry {
                        name: "action",
                        value_type: "IntoElement",
                        default: "None",
                        description: "Adds an action below the message, aligned with its text.",
                    },
                    ApiEntry {
                        name: "title_style / description_style / action_style",
                        value_type: "StyleRefinement",
                        default: "Installed presentation",
                        description: "Applies caller-owned overrides to the individual slots.",
                    },
                    ApiEntry {
                        name: "Styled",
                        value_type: "native style methods",
                        default: "Installed presentation",
                        description: "Overrides the alert surface after the preset's presentation.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        max_width: 640.,
                        source: include_str!("alert.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-alert-basic",
                                |_| {
                                    kinu_gallery_components::alert::BasicAlertExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "destructive-preview",
                        title: "Destructive",
                        description: "",
                        max_width: 640.,
                        source: include_str!("alert_destructive.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-alert-destructive",
                                |_| {
                                    kinu_gallery_components::alert_destructive::DestructiveAlertExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "action-preview",
                        title: "With action",
                        description: "",
                        max_width: 640.,
                        source: include_str!("alert_action.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-alert-action",
                                |_| {
                                    kinu_gallery_components::alert_action::ActionAlertExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn empty_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add empty\ncargo kinu add button\ncargo kinu add icon",
                ),
                manual: Some("component-empty"),
                summary: "An empty state with optional media, descriptive text, and actions.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit installed source and theme files to customize presentation.",
                ],
                anatomy: include_str!("empty_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new()",
                        value_type: "Empty",
                        default: "Required",
                        description: "Creates a centered empty state.",
                    },
                    ApiEntry {
                        name: "media(variant, element)",
                        value_type: "EmptyMediaVariant::Default / Icon, styled element",
                        default: "None",
                        description: "Supplies artwork with the selected media presentation.",
                    },
                    ApiEntry {
                        name: "title / description / content",
                        value_type: "IntoElement",
                        default: "None",
                        description: "Adds descriptive content and primary actions.",
                    },
                    ApiEntry {
                        name: "header_style / content_style",
                        value_type: "StyleRefinement",
                        default: "Installed presentation",
                        description: "Applies caller-owned slot appearance.",
                    },
                    ApiEntry {
                        name: "Styled / ParentElement",
                        value_type: "style methods / child elements",
                        default: "Installed presentation",
                        description: "Customizes the root and adds supplementary content.",
                    },
                ],
                example: None,
                previews: &[PreviewDefinition {
                    frame: PreviewFrame::EdgeToEdge,
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: include_str!("empty.rs"),
                    max_width: 384.,
                    create: |window, cx| {
                        preview_view(
                            "component-empty-basic",
                            |_| kinu_gallery_components::empty::BasicEmptyExample::new(),
                            window,
                            cx,
                        )
                    },
                }],
            }
}

pub(super) fn toggle_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add toggle",
                ),
                manual: Some("component-toggle"),
                summary: "A controlled toggle button with editable variants and sizes.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "The application owns the value. Store on_change requests and supply the value on each render.",
                    "Edit the installed component and theme files to customize its presentation.",
                ],
                anatomy: include_str!("toggle_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, value)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Pass the application-owned value on each render.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables pointer, keyboard, and accessibility activation.",
                    },
                    ApiEntry {
                        name: "invalid",
                        value_type: "bool",
                        default: "false",
                        description: "Changes validation presentation. Field owns validation semantics.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the control when a Field label is not used.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback",
                        default: "None",
                        description: "Requests the next value; the caller stores it and renders again.",
                    },
                    ApiEntry {
                        name: "variant",
                        value_type: "ToggleVariant",
                        default: "Default",
                        description: "Select Default or Outline.",
                    },
                    ApiEntry {
                        name: "size",
                        value_type: "ToggleSize",
                        default: "Default",
                        description: "Default and Lg use the common default density; Sm uses compact density.",
                    },
                    ApiEntry {
                        name: "icon_start / icon_end",
                        value_type: "impl IntoElement",
                        default: "None",
                        description: "Places an icon and applies the corresponding inline spacing.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        max_width: 416.,
                        source: include_str!("toggle.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-toggle-basic",
                                |_| {
                                    kinu_gallery_components::toggle::BasicToggleExample::new(
                                    )
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "outline",
                        title: "Outline",
                        description: "",
                        max_width: 416.,
                        source: include_str!("toggle_outline.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-toggle-outline",
                                |_| {
                                    kinu_gallery_components::toggle_outline::OutlineToggleExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "disabled",
                        title: "Disabled",
                        description: "",
                        max_width: 416.,
                        source: include_str!("toggle_disabled.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-toggle-disabled",
                                |_| {
                                    kinu_gallery_components::toggle_disabled::DisabledToggleExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "sizes",
                        title: "Sizes",
                        description: "",
                        max_width: 416.,
                        source: include_str!("toggle_sizes.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-toggle-sizes",
                                |_| {
                                    kinu_gallery_components::toggle_sizes::ToggleSizesExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "invalid",
                        title: "Invalid",
                        description: "",
                        max_width: 416.,
                        source: include_str!("toggle_invalid.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-toggle-invalid",
                                |_| {
                                    kinu_gallery_components::toggle_invalid::InvalidToggleExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn toggle_group_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add toggle-group",
                ),
                manual: Some("component-toggle-group"),
                summary: "A group of buttons with single or multiple pressed values.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit the installed source and theme files to customize its presentation.",
                    "Keep the value in the calling view and update it in the change callback.",
                ],
                anatomy: include_str!("toggle_group_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, selection)",
                        value_type: "Selection<T>",
                        default: "Required",
                        description: "Supplies controlled single or multiple selection.",
                    },
                    ApiEntry {
                        name: "item",
                        value_type: "ToggleGroupItem<T>",
                        default: "Empty",
                        description: "Adds a toggle created with id and value.",
                    },
                    ApiEntry {
                        name: "variant",
                        value_type: "ToggleVariant",
                        default: "Default",
                        description: "Selects Default or Outline presentation.",
                    },
                    ApiEntry {
                        name: "size",
                        value_type: "ToggleSize",
                        default: "Default",
                        description: "Default and Lg use the common default density; Sm uses compact density.",
                    },
                    ApiEntry {
                        name: "spacing",
                        value_type: "f32",
                        default: "2",
                        description: "Sets spacing between items in quarter-rem units.",
                    },
                    ApiEntry {
                        name: "orientation",
                        value_type: "Orientation",
                        default: "Horizontal",
                        description: "Sets the layout and keyboard navigation axis.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables every toggle.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the toggle group.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback",
                        default: "None",
                        description: "Receives the requested selection; update the caller-owned value.",
                    },
                    ApiEntry {
                        name: "ToggleGroupItem::accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names an individual toggle.",
                    },
                    ApiEntry {
                        name: "ToggleGroupItem::disabled / invalid",
                        value_type: "bool",
                        default: "false",
                        description: "Configures an individual toggle.",
                    },
                    ApiEntry {
                        name: "ToggleGroupItem::icon_start / icon_end",
                        value_type: "impl IntoElement",
                        default: "None",
                        description: "Adds content in an icon slot.",
                    },
                    ApiEntry {
                        name: "ToggleGroupItem::icon_only",
                        value_type: "bool",
                        default: "false",
                        description: "Uses the common square button geometry for an icon-only item.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        max_width: 416.,
                        source: include_str!("toggle_group.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-toggle-group-basic",
                                |_| {
                                    kinu_gallery_components::toggle_group::BasicToggleGroupExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "outline",
                        title: "Outline",
                        description: "",
                        max_width: 416.,
                        source: include_str!("toggle_group_outline.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-toggle-group-outline",
                                |_| {
                                    kinu_gallery_components::toggle_group_outline::OutlineToggleGroupExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "sizes",
                        title: "Sizes",
                        description: "",
                        max_width: 416.,
                        source: include_str!("toggle_group_sizes.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-toggle-group-sizes",
                                |_| {
                                    kinu_gallery_components::toggle_group_sizes::ToggleGroupSizesExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "vertical",
                        title: "Vertical",
                        description: "",
                        max_width: 416.,
                        source: include_str!("toggle_group_vertical.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-toggle-group-vertical",
                                |_| {
                                    kinu_gallery_components::toggle_group_vertical::VerticalToggleGroupExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn collapsible_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add collapsible",
                ),
                manual: Some("component-collapsible"),
                summary: "An interactive disclosure that expands or collapses content.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit the installed source and theme files to customize its presentation.",
                    "Keep the selected value or open state in the calling view and update it in the change callback.",
                ],
                anatomy: include_str!("collapsible_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, open, trigger, panel)",
                        value_type: "bool, Button, CollapsiblePanel",
                        default: "Required",
                        description: "Supplies the controlled open state, trigger, and panel.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables the disclosure trigger.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback",
                        default: "None",
                        description: "Receives the requested open state; update the caller-owned value.",
                    },
                    ApiEntry {
                        name: "trigger_layout",
                        value_type: "closure",
                        default: "None",
                        description: "Composes the trigger with surrounding content.",
                    },
                    ApiEntry {
                        name: "CollapsiblePanel::new",
                        value_type: "PanelRetention",
                        default: "Required",
                        description: "Selects mounted or unmounted retention for closed content.",
                    },
                    ApiEntry {
                        name: "CollapsiblePanel::transition",
                        value_type: "PanelTransition",
                        default: "Instant",
                        description: "Configures the height transition.",
                    },
                ],
                example: None,
                previews: &[PreviewDefinition {
                    frame: PreviewFrame::Standard,
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    max_width: 416.,
                    source: include_str!("collapsible.rs"),
                    create: |window, cx| {
                        preview_view(
                            "component-collapsible-basic",
                            |_| {
                                kinu_gallery_components::collapsible::BasicCollapsibleExample::new()
                            },
                            window,
                            cx,
                        )
                    },
                }],
            }
}

pub(super) fn pagination_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add pagination",
                ),
                manual: Some("component-pagination"),
                summary: "Navigation links for moving between pages of content.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Supply real destination URLs; page numbers and the current page remain caller-owned.",
                    "Edit installed source and theme files to customize presentation.",
                ],
                anatomy: include_str!("pagination_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "Pagination::new(id)",
                        value_type: "Pagination",
                        default: "Required",
                        description: "Creates a named navigation landmark with a semantic list.",
                    },
                    ApiEntry {
                        name: "item / accessibility_label / Styled",
                        value_type: "element / text / style methods",
                        default: "None / pagination / Installed presentation",
                        description: "Adds native controls and customizes the navigation container.",
                    },
                    ApiEntry {
                        name: "pagination_link(id, url, label, state, window, cx)",
                        value_type: "gpui::Link, PageState::Other / Current",
                        default: "Required",
                        description: "Styles a real URL link and marks the current page without changing its activation semantics.",
                    },
                    ApiEntry {
                        name: "pagination_previous / pagination_next",
                        value_type: "id, url, text, Window, App -> gpui::Link",
                        default: "Required",
                        description: "Adds named previous or next links with responsive text and directional artwork.",
                    },
                    ApiEntry {
                        name: "pagination_ellipsis(window, cx)",
                        value_type: "gpui::Div",
                        default: "None",
                        description: "Supplies decorative omitted-page artwork.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: include_str!("pagination.rs"),
                        max_width: 480.,
                        create: |window, cx| {
                            preview_view(
                                "component-pagination-basic",
                                |_| {
                                    kinu_gallery_components::pagination::BasicPaginationExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "simple-preview",
                        title: "Simple",
                        description: "",
                        source: include_str!("pagination_simple.rs"),
                        max_width: 480.,
                        create: |window, cx| {
                            preview_view(
                                "component-pagination-simple",
                                |_| {
                                    kinu_gallery_components::pagination_simple::SimplePaginationExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn resizable_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add resizable",
                ),
                manual: Some("component-resizable"),
                summary: "Resizable panel layouts with accessible keyboard separators.",
                guidelines: &[
                    "Initialize the application theme before opening a window.",
                    "Keep interaction state in the caller and edit installed source to customize presentation.",
                ],
                anatomy: include_str!("resizable_anatomy.rs"),
                api: &[
                    ApiEntry { name: "ResizablePanel::collapsed / collapse_edge", value_type: "Controlled visibility", default: "Expanded", description: "Collapses a region toward an edge without overwriting its expanded percentage." },
                    ApiEntry { name: "collapse_motion", value_type: "ResizeMotion", default: "Shared theme", description: "Configures enter and exit timing; pointer resizing remains immediate." },
                    ApiEntry {
                        name: "resizable(id, sizes, window, cx)",
                        value_type: "Resizable",
                        default: "Caller controlled",
                        description: "Creates a controlled panel group whose percentages belong to the caller.",
                    },
                    ApiEntry {
                        name: "panel / axis / with_handle",
                        value_type: "Panel composition",
                        default: "Caller controlled",
                        description: "Adds constrained panels and chooses the divider presentation.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "ResizeChange",
                        default: "Caller controlled",
                        description: "Receives proposed panel percentages from pointer or keyboard input.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: include_str!("resizable.rs"),
                        max_width: 384.,
                        create: |window, cx| {
                            preview_view(
                                "component-resizable-basic",
                                |_| {
                                    kinu_gallery_components::resizable::BasicResizableExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "resizable-vertical-preview",
                        title: "Vertical",
                        description: "",
                        source: include_str!("resizable_vertical.rs"),
                        max_width: 384.,
                        create: |window, cx| {
                            preview_view(
                                "component-resizable-vertical",
                                |_| {
                                    kinu_gallery_components::resizable_vertical::VerticalResizableExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn popover_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add popover",
                ),
                manual: Some("component-popover"),
                summary: "Displays rich content in a popup anchored to a trigger.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit the installed source and theme files to customize its presentation.",
                    "Keep the open value in the calling view and update it in the change callback.",
                ],
                anatomy: include_str!("popover_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, open, trigger)",
                        value_type: "bool, Button",
                        default: "Required",
                        description: "Supplies controlled visibility and the trigger.",
                    },
                    ApiEntry {
                        name: "title / description",
                        value_type: "SharedString",
                        default: "None",
                        description: "Sets the visible and accessible popup heading and description.",
                    },
                    ApiEntry {
                        name: "positioner",
                        value_type: "PopoverPositioner",
                        default: "Bottom / Center / 4 px gap",
                        description: "Configures preferred placement and collision behavior.",
                    },
                    ApiEntry {
                        name: "initial_focus / final_focus",
                        value_type: "PopoverFocusTarget",
                        default: "Default",
                        description: "Configures where focus moves when opening and closing.",
                    },
                    ApiEntry {
                        name: "motion",
                        value_type: "PopupMotion",
                        default: "Installed animation",
                        description: "Overrides the popup presentation animation.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback",
                        default: "None",
                        description: "Receives the requested visibility and reason; update the caller-owned open value.",
                    },
                    ApiEntry {
                        name: "Styled / ParentElement",
                        value_type: "style methods / child elements",
                        default: "Installed defaults",
                        description: "Customizes the content surface and adds popup content.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Basic",
                        description: "",
                        max_width: 416.,
                        source: include_str!("popover.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-popover-basic",
                                |_| {
                                    kinu_gallery_components::popover::BasicPopoverExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "alignments",
                        title: "Alignments",
                        description: "",
                        max_width: 416.,
                        source: include_str!("popover_alignments.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-popover-alignments",
                                |_| {
                                    kinu_gallery_components::popover_alignments::PopoverAlignmentsExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn hover_card_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add hover-card",
                ),
                manual: Some("component-hover-card"),
                summary: "A popup with supplementary content shown on hover or focus.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit the installed source and theme files to customize its presentation.",
                    "Keep the open value in the calling view and update it in the change callback.",
                ],
                anatomy: include_str!("hover_card_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, open, trigger)",
                        value_type: "bool, Button",
                        default: "Required",
                        description: "Supplies controlled visibility and the installed trigger button.",
                    },
                    ApiEntry {
                        name: "side / align",
                        value_type: "PopupSide / PopupAlign",
                        default: "Bottom / Center",
                        description: "Selects preferred placement; collision handling resolves the final position.",
                    },
                    ApiEntry {
                        name: "side_offset / align_offset",
                        value_type: "Pixels",
                        default: "4 px / 4 px",
                        description: "Sets the gap and alignment offset relative to the trigger.",
                    },
                    ApiEntry {
                        name: "open_delay / close_delay",
                        value_type: "Duration",
                        default: "600 ms / 300 ms",
                        description: "Configures opening and closing delays.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Prevents the card from opening.",
                    },
                    ApiEntry {
                        name: "motion",
                        value_type: "PopupMotion",
                        default: "Installed animation",
                        description: "Overrides popup presentation animation.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback",
                        default: "None",
                        description: "Receives the requested visibility and reason; update the caller-owned open value.",
                    },
                    ApiEntry {
                        name: "Styled / ParentElement",
                        value_type: "style methods / child elements",
                        default: "Installed defaults",
                        description: "Customizes the popup surface and adds supplementary content.",
                    },
                ],
                example: None,
                previews: &[PreviewDefinition {
                    frame: PreviewFrame::Standard,
                    id: "main-preview",
                    title: "Basic",
                    description: "",
                    max_width: 416.,
                    source: include_str!("hover_card.rs"),
                    create: |window, cx| {
                        preview_view(
                            "component-hover-card-basic",
                            |_| {
                                kinu_gallery_components::hover_card::BasicHoverCardExample::new()
                            },
                            window,
                            cx,
                        )
                    },
                }],
            }
}

pub(super) fn alert_dialog_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add alert-dialog",
                ),
                manual: Some("component-alert-dialog"),
                summary: "A modal confirmation surface that requires a deliberate closing action.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit the installed source and theme files to customize its presentation.",
                    "Keep the open value in the calling view and update it in the change callback.",
                ],
                anatomy: include_str!("alert_dialog_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, open, title)",
                        value_type: "bool, SharedString",
                        default: "Required",
                        description: "Supplies controlled visibility and the visible, accessible title.",
                    },
                    ApiEntry {
                        name: "trigger",
                        value_type: "Button",
                        default: "None",
                        description: "Sets the installed button that requests opening.",
                    },
                    ApiEntry {
                        name: "size",
                        value_type: "AlertDialogSize",
                        default: "Default",
                        description: "Selects Default or Sm surface and action layout.",
                    },
                    ApiEntry {
                        name: "description",
                        value_type: "SharedString",
                        default: "None",
                        description: "Sets the visible and accessible description.",
                    },
                    ApiEntry {
                        name: "footer",
                        value_type: "impl IntoElement",
                        default: "Empty",
                        description: "Adds an action to the responsive footer.",
                    },
                    ApiEntry {
                        name: "actions",
                        value_type: "PopupActions",
                        default: "None",
                        description: "Connects an application-owned operation handle, for example to a cancel button.",
                    },
                    ApiEntry {
                        name: "content_style / header_style / footer_style",
                        value_type: "StyleRefinement",
                        default: "Empty",
                        description: "Overrides the corresponding installed presentation slot.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback",
                        default: "None",
                        description: "Receives the requested visibility and reason; update the caller-owned open value.",
                    },
                ],
                example: None,
                previews: &[PreviewDefinition {
                    frame: PreviewFrame::Standard,
                    id: "main-preview",
                    title: "Basic",
                    description: "",
                    max_width: 416.,
                    source: include_str!("alert_dialog.rs"),
                    create: |window, cx| {
                        preview_view(
                            "component-alert-dialog-basic",
                            |_| {
                                kinu_gallery_components::alert_dialog::BasicAlertDialogExample::new()
                            },
                            window,
                            cx,
                        )
                    },
                }],
            }
}

pub(super) fn button_group_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add button-group",
                ),
                manual: Some("component-button-group"),
                summary: "Visually joins buttons while preserving their native activation and tab behavior.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit installed source and theme files to customize presentation.",
                ],
                anatomy: include_str!("button_group_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "ButtonGroup::new(id)",
                        value_type: "ButtonGroup",
                        default: "Required",
                        description: "Creates a horizontal group with a semantic group role.",
                    },
                    ApiEntry {
                        name: "vertical()",
                        value_type: "ButtonGroup",
                        default: "Horizontal",
                        description: "Stacks grouped controls vertically.",
                    },
                    ApiEntry {
                        name: "accessibility_label / accessibility_labelled_by",
                        value_type: "text / ID",
                        default: "None",
                        description: "Names the group directly or relates it to an existing label.",
                    },
                    ApiEntry {
                        name: "ButtonGroupSeparator::new(id)",
                        value_type: "ButtonGroupSeparator",
                        default: "Vertical",
                        description: "Creates a decorative divider between grouped controls.",
                    },
                    ApiEntry {
                        name: "orientation",
                        value_type: "Orientation",
                        default: "Vertical",
                        description: "Selects the divider direction.",
                    },
                    ApiEntry {
                        name: "Styled / ParentElement",
                        value_type: "style methods / child elements",
                        default: "Installed presentation",
                        description: "Customizes the group and supplies its controls.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Basic",
                        description: "",
                        source: include_str!("button_group.rs"),
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "component-button-group-basic",
                                |_| {
                                    kinu_gallery_components::button_group::BasicButtonGroupExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "vertical-preview",
                        title: "Vertical",
                        description: "",
                        source: include_str!("button_group_vertical.rs"),
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "component-button-group-vertical",
                                |_| {
                                    kinu_gallery_components::button_group_vertical::VerticalButtonGroupExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "separator-preview",
                        title: "Separator",
                        description: "",
                        source: include_str!("button_group_separator.rs"),
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "component-button-group-separator",
                                |_| {
                                    kinu_gallery_components::button_group_separator::SeparatorButtonGroupExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn input_otp_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some(
                    "cargo kinu add input-otp",
                ),
                manual: Some("component-input-otp"),
                summary: "A controlled numeric code input displayed as individual slots.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit the installed source and theme files to customize its presentation.",
                    "Keep the value in the calling view and update it in the change callback.",
                ],
                anatomy: include_str!("input_otp_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, value, length)",
                        value_type: "SharedString, usize",
                        default: "Required",
                        description: "Supplies the controlled code and number of slots.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables editing and interaction.",
                    },
                    ApiEntry {
                        name: "read_only",
                        value_type: "bool",
                        default: "false",
                        description: "Allows reading and selection while preventing edits.",
                    },
                    ApiEntry {
                        name: "invalid",
                        value_type: "bool",
                        default: "false",
                        description: "Applies invalid presentation; use Field for validation semantics.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the code input.",
                    },
                    ApiEntry {
                        name: "slot_style",
                        value_type: "StyleRefinement",
                        default: "Empty",
                        description: "Overrides the installed slot presentation.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback",
                        default: "None",
                        description: "Receives the requested code; update the caller-owned value.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Basic",
                        description: "",
                        max_width: 416.,
                        source: include_str!("input_otp.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-input-otp-basic",
                                |_| {
                                    kinu_gallery_components::input_otp::BasicInputOtpExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "disabled",
                        title: "Disabled",
                        description: "",
                        max_width: 416.,
                        source: include_str!("input_otp_disabled.rs"),
                        create: |window, cx| {
                            preview_view(
                                "component-input-otp-disabled",
                                |_| {
                                    kinu_gallery_components::input_otp_disabled::DisabledInputOtpExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn item_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some("cargo kinu add item"),
                manual: Some("component-item"),
                summary: "A versatile row for displaying media, a title, supporting content, and actions.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Use Field for form controls and Item for descriptive content and actions.",
                    "Edit installed source and theme files to customize presentation.",
                ],
                anatomy: include_str!("item_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, title)",
                        value_type: "ElementId, SharedString",
                        default: "Required",
                        description: "Creates a presentational row with a visible title.",
                    },
                    ApiEntry {
                        name: "variant",
                        value_type: "ItemVariant::Default / Outline / Muted",
                        default: "Default",
                        description: "Chooses the row background and border.",
                    },
                    ApiEntry {
                        name: "size",
                        value_type: "ItemSize::Default / Sm / Xs",
                        default: "Default",
                        description: "Chooses editable spacing and media dimensions.",
                    },
                    ApiEntry {
                        name: "description / content",
                        value_type: "IntoElement",
                        default: "None",
                        description: "Adds supporting content or replaces the title and description slot.",
                    },
                    ApiEntry {
                        name: "media / image",
                        value_type: "ItemMediaVariant, Styled element / ImageSource",
                        default: "None",
                        description: "Adds artwork, icons, or cover-fit images.",
                    },
                    ApiEntry {
                        name: "actions / header / footer",
                        value_type: "IntoElement",
                        default: "None",
                        description: "Places application-owned actions and full-width supplementary content.",
                    },
                    ApiEntry {
                        name: "link",
                        value_type: "SharedString",
                        default: "None",
                        description: "Uses the native link for URL activation and focus.",
                    },
                    ApiEntry {
                        name: "ItemGroup::item / separator",
                        value_type: "Item / ElementId",
                        default: "Empty",
                        description: "Composes a semantic list with size-aware spacing.",
                    },
                    ApiEntry {
                        name: "Styled / content_style",
                        value_type: "StyleRefinement",
                        default: "Installed presentation",
                        description: "Applies caller-owned presentation after the installed presentation.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Basic",
                        description: "",
                        source: include_str!("item.rs"),
                        max_width: 448.,
                        create: |window, cx| {
                            preview_view(
                                "component-item-basic",
                                |_| {
                                    kinu_gallery_components::item::BasicItemExample::new(
                                    )
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "variant-preview",
                        title: "Variant",
                        description: "",
                        source: include_str!("item_variants.rs"),
                        max_width: 448.,
                        create: |window, cx| {
                            preview_view(
                                "component-item-variants",
                                |_| {
                                    kinu_gallery_components::item_variants::VariantItemExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "size-preview",
                        title: "Size",
                        description: "",
                        source: include_str!("item_sizes.rs"),
                        max_width: 448.,
                        create: |window, cx| {
                            preview_view(
                                "component-item-sizes",
                                |_| {
                                    kinu_gallery_components::item_sizes::SizeItemExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn context_menu_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some("cargo kinu add context-menu"),
                manual: Some("component-context-menu"),
                summary: "A command menu opened from a contextual pointer or keyboard gesture.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit the installed source and theme files to customize its presentation.",
                    "The styling functions return native controls; use their typed item, group, selection, and callback builders.",
                    "Keep open and selection values in the calling view and update them in change callbacks.",
                ],
                anatomy: include_str!("context_menu_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "context_menu(id, open, region, window, cx)",
                        value_type: "ContextMenu<T>",
                        default: "Required",
                        description: "Styles a native context menu around the supplied Div region.",
                    },
                    ApiEntry {
                        name: "context_submenu(id, label)",
                        value_type: "MenuSubmenu<T>",
                        default: "Required",
                        description: "Creates a native context submenu with installed positioning defaults.",
                    },
                    ApiEntry {
                        name: "item / group / submenu / choices",
                        value_type: "native builders",
                        default: "None",
                        description: "Adds commands, grouped rows, nested menus, and controlled single or multiple selection.",
                    },
                    ApiEntry {
                        name: "on_open_change / on_invoke",
                        value_type: "callbacks",
                        default: "None",
                        description: "Handles requested visibility changes and invoked typed command values.",
                    },
                    ApiEntry {
                        name: "appearance / motion",
                        value_type: "MenuAppearance / PopupMotion",
                        default: "Installed presentation",
                        description: "Overrides presentation without changing native input behavior.",
                    },
                ],
                example: None,
                previews: &[PreviewDefinition {
                    frame: PreviewFrame::Standard,
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    max_width: 416.,
                    source: include_str!("context_menu.rs"),
                    create: |window, cx| {
                        preview_view(
                            "component-context-menu-basic",
                            |_| {
                                kinu_gallery_components::context_menu::BasicContextMenuExample::new()
                            },
                            window,
                            cx,
                        )
                    },
                }],
            }
}

pub(super) fn drawer_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some("cargo kinu add drawer"),
                manual: Some("component-drawer"),
                summary: "A panel that opens from an edge of the window.",
                guidelines: &[
                    "Initialize the application theme before opening a window.",
                    "Keep interaction state in the caller and edit installed source to customize presentation.",
                ],
                anatomy: include_str!("drawer_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "drawer(id, open, edge, trigger, content, window, cx)",
                        value_type: "Drawer",
                        default: "Caller controlled",
                        description: "Adds editable presentation to the native drawer.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "DrawerOpenChangeReason",
                        default: "Caller controlled",
                        description: "Requests caller-owned visibility changes.",
                    },
                    ApiEntry {
                        name: "snapping_drawer / snap_points / on_snap_change",
                        value_type: "DrawerSnapPoint",
                        default: "No snap points",
                        description: "Keeps the active snap point in caller-owned state; lengths use pixels or rems, and fractions use viewport height.",
                    },
                    ApiEntry {
                        name: "snap_mode",
                        value_type: "DrawerSnapMode",
                        default: "Projected",
                        description: "Chooses projected or sequential movement between snap points.",
                    },
                    ApiEntry {
                        name: "drawer_header / drawer_footer",
                        value_type: "Content layout",
                        default: "Caller controlled",
                        description: "Styles a title, description, and footer.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: include_str!("drawer.rs"),
                        max_width: 384.,
                        create: |window, cx| {
                            preview_view(
                                "component-drawer-basic",
                                |_| {
                                    kinu_gallery_components::drawer::BasicDrawerExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "drawer-right-preview",
                        title: "Right",
                        description: "",
                        source: include_str!("drawer_right.rs"),
                        max_width: 384.,
                        create: |window, cx| {
                            preview_view(
                                "component-drawer-right",
                                |_| {
                                    kinu_gallery_components::drawer_right::RightDrawerExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "drawer-snap-points-preview",
                        title: "Snap points",
                        description: "Drag between a compact view and the expanded drawer.",
                        source: include_str!("drawer_snap_points.rs"),
                        max_width: 384.,
                        create: |window, cx| {
                            preview_view(
                                "component-drawer-snap-points",
                                |_| {
                                    kinu_gallery_components::drawer_snap_points::SnapPointsDrawerExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn sheet_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some("cargo kinu add sheet\ncargo kinu add input\ncargo kinu add label"),
                manual: Some("component-sheet"),
                summary: "A dialog panel that opens from an edge of the window.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Edit installed source and theme files to customize presentation.",
                ],
                anatomy: include_str!("sheet_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, open, title)",
                        value_type: "Sheet",
                        default: "Required",
                        description: "Creates a controlled sheet with an explicit accessible title.",
                    },
                    ApiEntry {
                        name: "trigger",
                        value_type: "installed Button",
                        default: "Required",
                        description: "Supplies the control that opens and restores focus from the sheet.",
                    },
                    ApiEntry {
                        name: "side",
                        value_type: "SheetSide::Top / Right / Bottom / Left",
                        default: "Right",
                        description: "Selects the edge used for placement and motion.",
                    },
                    ApiEntry {
                        name: "description / header / footer",
                        value_type: "text / elements",
                        default: "None",
                        description: "Supplies the accessible description and optional header or footer slots.",
                    },
                    ApiEntry {
                        name: "show_close_button",
                        value_type: "bool",
                        default: "true",
                        description: "Shows the named close control.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, SheetOpenChangeReason, Window, App)",
                        default: "None",
                        description: "Reports requested visibility changes for the caller to accept.",
                    },
                    ApiEntry {
                        name: "actions / motion / backdrop",
                        value_type: "PopupActions / PopupMotion / PopupBackdrop",
                        default: "Installed defaults",
                        description: "Uses native closing actions and custom presentation.",
                    },
                    ApiEntry {
                        name: "content_style / header_style / footer_style",
                        value_type: "StyleRefinement",
                        default: "Installed presentation",
                        description: "Applies final slot style overrides.",
                    },
                    ApiEntry {
                        name: "Styled / ParentElement",
                        value_type: "style methods / child elements",
                        default: "Installed presentation",
                        description: "Customizes the sheet and supplies its body content.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: include_str!("sheet.rs"),
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "component-sheet-basic",
                                |_| {
                                    kinu_gallery_components::sheet::BasicSheetExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "sides-preview",
                        title: "Sides",
                        description: "",
                        source: include_str!("sheet_sides.rs"),
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "component-sheet-sides",
                                |_| {
                                    kinu_gallery_components::sheet_sides::SidesSheetExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}

pub(super) fn toast_docs() -> &'static ComponentDocs {
&ComponentDocs {
                    installation: Some("cargo kinu add toast"),
                    manual: Some("component-toast"),
                    summary: "Displays brief notifications without interrupting the current task.",
                    guidelines: &[
                        "Initialize the application theme before opening a window.",
                        "Keep interaction state in the caller and edit installed source to customize presentation.",
                    ],
                    anatomy: include_str!("toast_anatomy.rs"),
                    api: &[
                        ApiEntry {
                            name: "ToastManager::new(toast_motion(cx))",
                            value_type: "ToastManager",
                            default: "Caller controlled",
                            description: "Owns the application notification queue.",
                        },
                        ApiEntry {
                            name: "toaster(id, manager, window, cx)",
                            value_type: "ToastStack",
                            default: "Caller controlled",
                            description: "Renders the native stack with editable presentation.",
                        },
                        ApiEntry {
                            name: "ToastManager::add / update / dismiss",
                            value_type: "ToastId / ToastMessage",
                            default: "Caller controlled",
                            description: "Creates, updates, and dismisses notifications.",
                        },
                        ApiEntry {
                            name: "ToastMessage::action / priority",
                            value_type: "Action and announcement policy",
                            default: "Caller controlled",
                            description: "Configures actions and notification priority.",
                        },
                    ],
                    example: None,
                    previews: &[
                        PreviewDefinition {
                            frame: PreviewFrame::Standard,
                            id: "main-preview",
                            title: "Default",
                            description: "",
                            source: include_str!("toast.rs"),
                            max_width: 384.,
                            create: |window, cx| {
                                preview_view("component-toast-basic", kinu_gallery_components::toast::BasicToastExample::new, window, cx)
                            },
                        },
                        PreviewDefinition {
                            frame: PreviewFrame::Standard,
                            id: "toast-types-preview",
                            title: "Types",
                            description: "",
                            source: include_str!("toast_types.rs"),
                            max_width: 384.,
                            create: |window, cx| {
                                preview_view("component-toast-types", kinu_gallery_components::toast_types::TypesToastExample::new, window, cx)
                            },
                        },
                        PreviewDefinition {
                            frame: PreviewFrame::Standard,
                            id: "toast-promise-preview",
                            title: "Promise",
                            description: "",
                            source: include_str!("toast_promise.rs"),
                            max_width: 384.,
                            create: |window, cx| {
                                preview_view("component-toast-promise", kinu_gallery_components::toast_promise::PromiseToastExample::new, window, cx)
                            },
                        },
                    ],
                }
}

pub(super) fn bubble_docs() -> &'static ComponentDocs {
&ComponentDocs {
                installation: Some("cargo kinu add bubble"),
                manual: Some("component-bubble"),
                summary: "Displays conversational content in an editable message surface.",
                guidelines: &[
                    "Initialize the theme once with theme::install(cx) before opening a window.",
                    "Keep application state in the caller and use native controls for interaction.",
                    "Edit installed source and theme files to customize presentation.",
                ],
                anatomy: include_str!("bubble_anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, content)",
                        value_type: "ElementId, IntoElement",
                        default: "Required",
                        description: "Creates a conversation bubble with caller-owned content.",
                    },
                    ApiEntry {
                        name: "variant / align",
                        value_type: "BubbleVariant / BubbleAlign",
                        default: "Default / Start",
                        description: "Chooses the surface and its position within the group.",
                    },
                    ApiEntry {
                        name: "content_style / hover_style / focus_style / Styled",
                        value_type: "StyleRefinement",
                        default: "Installed presentation",
                        description: "Applies caller-owned presentation after the common presentation.",
                    },
                    ApiEntry {
                        name: "on_click / link",
                        value_type: "native button callback / URL",
                        default: "None",
                        description: "Delegates interaction to the native button or link.",
                    },
                    ApiEntry {
                        name: "reactions",
                        value_type: "BubbleReactions",
                        default: "None",
                        description: "Adds content positioned relative to its own height.",
                    },
                    ApiEntry {
                        name: "BubbleGroup::bubble",
                        value_type: "Bubble",
                        default: "Empty",
                        description: "Groups typed bubbles without stretching their surfaces.",
                    },
                    ApiEntry {
                        name: "BubbleReactions::side / align / button",
                        value_type: "Top or Bottom / Start or End / native Button",
                        default: "Bottom / End / None",
                        description: "Positions feedback and preserves native reaction button behavior.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: include_str!("bubble.rs"),
                        max_width: 480.,
                        create: |window, cx| {
                            preview_view(
                                "component-bubble-basic",
                                |_| {
                                    kinu_gallery_components::bubble::BasicBubbleExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "variants-preview",
                        title: "Variant",
                        description: "",
                        source: include_str!("bubble_variants.rs"),
                        max_width: 480.,
                        create: |window, cx| {
                            preview_view(
                                "component-bubble-variants",
                                |_| {
                                    kinu_gallery_components::bubble_variants::VariantsBubbleExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "alignment-preview",
                        title: "Alignment",
                        description: "",
                        source: include_str!("bubble_alignment.rs"),
                        max_width: 480.,
                        create: |window, cx| {
                            preview_view(
                                "component-bubble-alignment",
                                |_| {
                                    kinu_gallery_components::bubble_alignment::AlignmentBubbleExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        frame: PreviewFrame::Standard,
                        id: "reactions-preview",
                        title: "Reactions",
                        description: "",
                        source: include_str!("bubble_reactions.rs"),
                        max_width: 480.,
                        create: |window, cx| {
                            preview_view(
                                "component-bubble-reactions",
                                |_| {
                                    kinu_gallery_components::bubble_reactions::ReactionsBubbleExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }
}


pub use kinu_gallery_components::{editor, editor_compact, editor_readonly, editor_disabled, editor_language_services};

pub(super) fn editor_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add editor"),
        manual: Some("component-editor"),
        summary: "A source editor with native text selection, editing, and scrolling.",
        guidelines: &[
            "Create EditorState once and keep its Entity in the owning view.",
            "Use read-only mode to preserve selection and copying while preventing edits.",
        ],
        anatomy: include_str!("editor_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "Editor::new(state)",
                value_type: "&Entity<kinu_ui::EditorState>",
                default: "Required",
                description: "Presents an application-owned editor state using the current theme.",
            },
            ApiEntry {
                name: "size(value)",
                value_type: "ControlSize",
                default: "Theme setting",
                description: "Selects the default or compact editor density.",
            },
            ApiEntry {
                name: "EditorState::set_read_only / set_disabled",
                value_type: "bool, &mut Window, &mut Context<EditorState>",
                default: "false",
                description: "Controls whether the editor accepts changes or interaction.",
            },
            ApiEntry {
                name: "Styled",
                value_type: "GPUI style builders",
                default: "Theme setting",
                description: "Customizes the editor's dimensions and presentation.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview",
                title: "Default",
                description: "",
                source: include_str!("editor.rs"),
                max_width: 640.,
                create: |window, cx| {
                    window.use_keyed_state("component-editor", cx, |window, cx| {
                        editor::EditorPreview::new(window, cx)
                    }).into()
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "editor-compact-preview",
                title: "Compact",
                description: "",
                source: include_str!("editor_compact.rs"),
                max_width: 640.,
                create: |window, cx| {
                    window.use_keyed_state("component-editor-compact", cx, |window, cx| {
                        editor_compact::EditorCompactPreview::new(window, cx)
                    }).into()
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "editor-readonly-preview",
                title: "Read only",
                description: "",
                source: include_str!("editor_readonly.rs"),
                max_width: 640.,
                create: |window, cx| {
                    window.use_keyed_state("component-editor-readonly", cx, |window, cx| {
                        editor_readonly::EditorReadonlyPreview::new(window, cx)
                    }).into()
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "editor-disabled-preview",
                title: "Disabled",
                description: "",
                source: include_str!("editor_disabled.rs"),
                max_width: 640.,
                create: |window, cx| {
                    window.use_keyed_state("component-editor-disabled", cx, |window, cx| {
                        editor_disabled::EditorDisabledPreview::new(window, cx)
                    }).into()
                },
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "editor-language-services-preview",
                title: "Language services",
                description: "Type a period or press Ctrl+Space for completions. Hover a symbol for documentation, press F12 to select its definition, or Alt+Enter for a code action. Edit the hexadecimal color to update its swatch.",
                source: include_str!("editor_language_services.rs"),
                max_width: 640.,
                create: |window, cx| {
                    window.use_keyed_state("component-editor-language-services", cx, |window, cx| {
                        editor_language_services::EditorLanguageServicesPreview::new(window, cx)
                    }).into()
                },
            },
        ],
    }
}

pub use kinu_gallery_components::{code_block_syntax, code_block, code_block_header, code_block_lines, code_block_diff, code_block_wrap, code_block_height, code_block_compact_destructive, code_block_anatomy};

pub(super) fn code_block_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add code-block"), manual: Some("component-code-block"),
        summary: "Display source code, terminal output, and diffs with optional line numbers and copy actions.",
        guidelines: &["Keep source and wrap state in your application.", "Parse highlighted source once with the shared syntax module and reuse its snapshot."],
        anatomy: include_str!("code_block_anatomy.rs"),
        api: &[
            ApiEntry { name: "CodeBlock::new(&state)", value_type: "CodeBlock", default: "Required", description: "Displays an application-owned read-only source." },
            ApiEntry { name: "line_numbers / start_line / line_variant", value_type: "Presentation", default: "No gutter", description: "Adds decorative line numbers and line states without changing copied source." },
            ApiEntry { name: "wrap / max_content_height", value_type: "bool / Pixels", default: "Horizontal scrolling", description: "Controls wrapping and the content viewport height." },
        ], example: None, previews: &[
            PreviewDefinition { frame: PreviewFrame::Standard, id: "main-preview", title: "Basic", description: "", max_width: 640.,
                source: include_str!("code_block.rs"), create: |window, cx| {
                    window.use_keyed_state("component-code_block", cx, |_, cx| code_block::CodeBlockPreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "code-block-header", title: "Header", description: "", max_width: 640.,
                source: include_str!("code_block_header.rs"), create: |window, cx| {
                    window.use_keyed_state("component-code_block_header", cx, |_, cx| code_block_header::CodeBlockHeaderPreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "code-block-lines", title: "Line numbers and highlighted lines", description: "", max_width: 640.,
                source: include_str!("code_block_lines.rs"), create: |window, cx| {
                    window.use_keyed_state("component-code_block_lines", cx, |_, cx| code_block_lines::CodeBlockLinesPreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "code-block-diff", title: "Diff", description: "", max_width: 640.,
                source: include_str!("code_block_diff.rs"), create: |window, cx| {
                    window.use_keyed_state("component-code_block_diff", cx, |_, cx| code_block_diff::CodeBlockDiffPreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "code-block-wrap", title: "Wrap", description: "", max_width: 640.,
                source: include_str!("code_block_wrap.rs"), create: |window, cx| {
                    window.use_keyed_state("component-code_block_wrap", cx, |_, cx| code_block_wrap::CodeBlockWrapPreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "code-block-height", title: "Height", description: "", max_width: 640.,
                source: include_str!("code_block_height.rs"), create: |window, cx| {
                    window.use_keyed_state("component-code_block_height", cx, |_, cx| code_block_height::CodeBlockHeightPreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "code-block-compact-destructive", title: "Compact and destructive", description: "", max_width: 640.,
                source: include_str!("code_block_compact_destructive.rs"), create: |window, cx| {
                    window.use_keyed_state("component-code_block_compact_destructive", cx, |_, cx| code_block_compact_destructive::CodeBlockCompactDestructivePreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "code-block-syntax", title: "Syntax highlighting", description: "Enable the syntax-rust feature on kinu_ui for this Rust example.", max_width: 640.,
                source: include_str!("code_block_syntax.rs"), create: |window, cx| {
                    window.use_keyed_state("component-code-block-syntax", cx, |_, cx| code_block_syntax::CodeBlockSyntaxPreview::new(cx)).into()
                } },
        ],
    }
}

pub use kinu_gallery_components::{tree, tree_anatomy, tree_icons, tree_loading, tree_compact, tree_disabled, tree_long, tree_context_menu};

pub(super) fn tree_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add tree"), manual: Some("component-tree"),
        summary: "Navigate hierarchical data with expandable folders and virtualized rows.",
        guidelines: &["Retain TreeState between renders and provide stable, unique item ids.", "Use icon to render application-owned SVGs, images, or other elements. Load filesystem data in your application and pass it through set_items or set_children."],
        anatomy: include_str!("tree_anatomy.rs"),
        api: &[
            ApiEntry { name: "Tree::new(&state)", value_type: "Tree", default: "Required", description: "Presents the native hierarchy using the project theme." },
            ApiEntry { name: "icon", value_type: "Fn(&TreeEntry, &mut Window, &mut App) -> AnyElement", default: "File or folder icon", description: "Replaces file and folder icons with arbitrary application elements." },
            ApiEntry { name: "decorate_row", value_type: "Row decorator", default: "None", description: "Composes menus and application controls around each styled row." },
        ],
        example: None,
        previews: &[
            PreviewDefinition { frame: PreviewFrame::Standard, id: "main-preview", title: "Default", description: "", max_width: 420.,
                source: include_str!("tree.rs"), create: |window, cx| {
                    window.use_keyed_state("component-tree", cx, |_, cx| tree::TreePreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "tree-icons", title: "Custom icons", description: "", max_width: 420.,
                source: include_str!("tree_icons.rs"), create: |window, cx| {
                    window.use_keyed_state("component-tree_icons", cx, |_, cx| tree_icons::TreeIconsPreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "tree-loading", title: "Dynamic children", description: "", max_width: 420.,
                source: include_str!("tree_loading.rs"), create: |window, cx| {
                    window.use_keyed_state("component-tree_loading", cx, |_, cx| tree_loading::TreeLoadingPreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "tree-compact", title: "Compact", description: "", max_width: 420.,
                source: include_str!("tree_compact.rs"), create: |window, cx| {
                    window.use_keyed_state("component-tree_compact", cx, |_, cx| tree_compact::TreeCompactPreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "tree-disabled", title: "Disabled", description: "", max_width: 420.,
                source: include_str!("tree_disabled.rs"), create: |window, cx| {
                    window.use_keyed_state("component-tree_disabled", cx, |_, cx| tree_disabled::TreeDisabledPreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "tree-long", title: "Large tree", description: "", max_width: 420.,
                source: include_str!("tree_long.rs"), create: |window, cx| {
                    window.use_keyed_state("component-tree_long", cx, |_, cx| tree_long::TreeLongPreview::new(cx)).into()
                } },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "tree-context-menu", title: "Context menu", description: "", max_width: 420.,
                source: include_str!("tree_context_menu.rs"), create: |window, cx| {
                    window.use_keyed_state("component-tree_context_menu", cx, |_, cx| tree_context_menu::TreeContextMenuPreview::new(cx)).into()
                } },
        ],
    }
}


pub use kinu_gallery_components::{block_editor, block_editor_compact};
pub(super) fn block_editor_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add block-editor"), manual: Some("component-block-editor"),
        summary: "Edit a shared Markdown document with native text, tables, and code blocks.",
        guidelines: &["Retain one EditorSession<MarkdownDocument> and the BlockEditorState between renders.", "Read and save the session's source snapshot. Source and rich views share one edit history."],
        anatomy: include_str!("block_editor_anatomy.rs"),
        api: &[
            ApiEntry { name: "BlockEditor::new(&state)", value_type: "BlockEditor", default: "Required", description: "Presents an application-owned Markdown editing session." },
            ApiEntry { name: "viewport_height", value_type: "Pixels", default: "Natural height", description: "Keeps text, tables, and code in one scrollable document." },
            ApiEntry { name: "size", value_type: "ControlSize", default: "Theme", description: "Uses the same type scale and spacing as TextView." },
        ], example: None,
        previews: &[
            PreviewDefinition { frame: PreviewFrame::Standard, id: "main-preview", title: "Document", description: "", max_width: 640., source: include_str!("block_editor.rs"), create: |window,cx| window.use_keyed_state("component-block-editor",cx,|window,cx|block_editor::BlockEditorPreview::new(window,cx)).into() },
            PreviewDefinition { frame: PreviewFrame::Standard, id: "block-editor-compact", title: "Compact", description: "", max_width: 640., source: include_str!("block_editor_compact.rs"), create: |window,cx| window.use_keyed_state("component-block-editor-compact",cx,|window,cx|block_editor_compact::CompactBlockEditor::new(window,cx)).into() },
        ],
    }
}

pub(super) fn dock_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add dock\ncargo kinu add toggle"),
        manual: Some("component-dock"),
        summary: "Arrange retained panels in draggable tabs and nested resizable splits.",
        guidelines: &[
            "Keep DockState and panel entities in the application.",
            "Handle CloseRequested to confirm or close a panel. Save snapshots to restore placement.",
        ],
        anatomy: include_str!("dock_anatomy.rs"),
        api: &[
            ApiEntry { name: "DockState::set_collapsed / is_collapsed", value_type: "Region visibility", default: "Expanded", description: "Animates existing resizable regions while retaining panel contents, selected tabs and saved percentages. Visibility is included in layout snapshots." },
            ApiEntry { name: "dock(&state, window, cx)", value_type: "kinu_ui::Dock", default: "Required", description: "Applies the project theme and shared tab, button and separator presentation." },
            ApiEntry { name: "DockNode::Tabs / Split", value_type: "Placement tree", default: "Application owned", description: "Combines tab groups with nested horizontal or vertical splits." },
            ApiEntry { name: "select / place / resize", value_type: "DockState methods", default: "Application owned", description: "Changes active tabs, moves panels or updates split percentages." },
            ApiEntry { name: "snapshot / restore", value_type: "DockSnapshot", default: "Placement only", description: "Stores placement without serializing or recreating panel contents." },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard, id: "main-preview", title: "Workspace", description: "",
                source: include_str!("dock.rs"), max_width: 900.,
                create: |window, cx| window.use_keyed_state("component-dock", cx, |window, cx| kinu_gallery_components::dock::DockExample::new(window, cx)).into(),
            },
        ],
    }
}
