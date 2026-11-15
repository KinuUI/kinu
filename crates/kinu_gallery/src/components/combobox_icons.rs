use crate::ui::combobox::{ComboboxStyle, combobox};
use crate::ui::utils::motion::AnimatedArtwork;
use crate::ui::utils::presentation::{CapTrimmed, ThemeScheme, ControlSize, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};
use kinu_ui::{ColorScheme, ComboboxItem, Selection};

pub struct ComboboxIconsPreview {
    selected: Selection<String>,
    query: SharedString,
    open: bool,
}
impl ComboboxIconsPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            selected: Selection::Single(None),
            query: "".into(),
            open: false,
        }
    }
}
impl Render for ComboboxIconsPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = cx.listener(|this, value: &SharedString, _, cx| {
            this.query = value.clone();
            cx.notify();
        });
        let selected = cx.listener(|this, value: &Selection<String>, _, cx| {
            this.selected = value.clone();
            cx.notify();
        });
        let open = cx.listener(|this, value: &bool, _, cx| {
            this.open = *value;
            cx.notify();
        });
        let tokens = ComponentTheme::current(cx);
        let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        };
        let icon_size = if tokens.size == ControlSize::Compact {
            14.
        } else {
            16.
        };
        let style = ComboboxStyle::new(tokens.clone()).icon(IconName::Search);
        combobox(
            "view",
            self.selected.clone(),
            self.query.clone(),
            self.open,
            style,
            window,
            cx,
        )
        .placeholder("Jump to view…")
        .empty("No view matches.")
        .items(
            [
                ("shared", "Shared with me", IconName::Users),
                ("starred", "Starred", IconName::Star),
                ("recent", "Recent", IconName::Clock),
                ("private", "Private", IconName::Lock),
                ("inbox", "Inbox", IconName::Mail),
            ]
            .map(|(value, label, icon)| {
                let tokens = tokens.clone();
                let icon_id = gpui::ElementId::from((gpui::ElementId::from("view"), value));
                ComboboxItem::new(value, value.to_string(), label).content_with_state(
                    move |state| {
                        let colors = tokens.extras(scheme);
                        let emphasized = state.selected || state.highlighted;
                        div()
                            .child(AnimatedArtwork::new(
                                icon_id.clone(),
                                if emphasized {
                                    gpui::Hsla::from(colors.foreground)
                                } else {
                                    gpui::Hsla::from(colors.muted_foreground)
                                },
                                if emphasized { 2. } else { 1.5 },
                                std::time::Duration::from_millis(
                                    tokens.motion.animations.color.duration_ms,
                                ),
                                tokens.motion.animations.color.easing,
                                move |color, stroke| {
                                    Icon::new(icon)
                                        .size(icon_size)
                                        .stroke_width(stroke)
                                        .text_color(color)
                                        .into_any_element()
                                },
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .truncate()
                                    .py(px(4.))
                                    .my(px(-4.))
                                    .child(CapTrimmed::new(label, label)),
                            )
                    },
                )
            }),
        )
        .on_query_change(move |value, _, window, cx| query(value, window, cx))
        .on_selection_change(move |value, _, window, cx| selected(value, window, cx))
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
    }
}
