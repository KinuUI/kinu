use crate::{
    Combobox, ComboboxItem, ComboboxOpenChangeReason, ComboboxQueryChangeReason, Input,
    popup::{PopupAlign, PopupDismissReason, PopupSide},
};
use gpui::{
    App, Div, ElementId, IntoElement, Pixels, RenderOnce, SharedString, StyleRefinement, Window,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutocompleteItemState {
    pub highlighted: bool,
    pub disabled: bool,
}

/// A text suggestion with an explicit label and optional visual content.
pub struct AutocompleteItem {
    item: ComboboxItem<ElementId>,
}
impl AutocompleteItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            item: ComboboxItem::new(id.clone(), id, label),
        }
    }
    pub fn content(mut self, content: Div) -> Self {
        self.item = self.item.content(content);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.item = self.item.disabled(disabled);
        self
    }
    pub fn state_style(
        mut self,
        style: impl Fn(AutocompleteItemState) -> StyleRefinement + 'static,
    ) -> Self {
        self.item = self.item.state_style(move |state| {
            style(AutocompleteItemState {
                highlighted: state.highlighted,
                disabled: state.disabled,
            })
        });
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutocompleteValueChangeReason {
    Input,
    Clear,
    ItemPress,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutocompleteOpenChangeReason {
    Input,
    TriggerPress,
    Keyboard,
    Dismiss(PopupDismissReason),
}

/// An editable text value with filtered suggestions and application-owned visibility.
#[derive(IntoElement)]
pub struct Autocomplete {
    combobox: Combobox<ElementId>,
}
impl Autocomplete {
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>, open: bool) -> Self {
        Self {
            combobox: Combobox::text_suggestions(id, value, open),
        }
    }
    pub fn input(mut self, input: Input) -> Self {
        self.combobox = self.combobox.input(input);
        self
    }
    pub fn content(mut self, content: Div) -> Self {
        self.combobox = self.combobox.content(content);
        self
    }
    pub fn item(mut self, item: AutocompleteItem) -> Self {
        self.combobox = self.combobox.item(item.item);
        self
    }
    pub fn items(mut self, items: impl IntoIterator<Item = AutocompleteItem>) -> Self {
        self.combobox = self.combobox.items(items.into_iter().map(|item| item.item));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.combobox = self.combobox.disabled(disabled);
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.combobox = self.combobox.read_only(read_only);
        self
    }
    pub fn side(mut self, side: PopupSide) -> Self {
        self.combobox = self.combobox.side(side);
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.combobox = self.combobox.align(align);
        self
    }
    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.combobox = self.combobox.side_offset(offset);
        self
    }
    pub fn filter(mut self, filter: impl Fn(&str, &str) -> bool + 'static) -> Self {
        self.combobox = self
            .combobox
            .filter(move |_, label, query| filter(label, query));
        self
    }
    pub fn on_value_change(
        mut self,
        change: impl Fn(&SharedString, AutocompleteValueChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.combobox = self
            .combobox
            .on_query_change(move |value, reason, window, cx| {
                let reason = match reason {
                    ComboboxQueryChangeReason::Input => AutocompleteValueChangeReason::Input,
                    ComboboxQueryChangeReason::Clear => AutocompleteValueChangeReason::Clear,
                    ComboboxQueryChangeReason::Selection => {
                        AutocompleteValueChangeReason::ItemPress
                    }
                    ComboboxQueryChangeReason::Dismiss => {
                        unreachable!("text suggestions preserve their value on dismissal")
                    }
                };
                change(value, reason, window, cx);
            });
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, AutocompleteOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.combobox = self
            .combobox
            .on_open_change(move |open, reason, window, cx| {
                let reason = match reason {
                    ComboboxOpenChangeReason::Input => AutocompleteOpenChangeReason::Input,
                    ComboboxOpenChangeReason::TriggerPress => {
                        AutocompleteOpenChangeReason::TriggerPress
                    }
                    ComboboxOpenChangeReason::Keyboard => AutocompleteOpenChangeReason::Keyboard,
                    ComboboxOpenChangeReason::Dismiss(reason) => {
                        AutocompleteOpenChangeReason::Dismiss(reason)
                    }
                };
                change(open, reason, window, cx);
            });
        self
    }
}
impl RenderOnce for Autocomplete {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.combobox
    }
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
