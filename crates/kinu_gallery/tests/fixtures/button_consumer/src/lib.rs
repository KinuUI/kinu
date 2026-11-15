#[path = "../../../../../../registry/icon.rs"]
pub mod icon;
pub mod ui {
    pub use crate::icon;
}

#[path = "../../../../src/previews/accordion/anatomy.rs"]
pub mod accordion_anatomy;
#[path = "../../../../src/previews/accordion/basic.rs"]
pub mod accordion_basic;
#[path = "../../../../src/previews/accordion/multiple.rs"]
pub mod accordion_multiple;
#[path = "../../../../src/previews/autocomplete/basic.rs"]
pub mod autocomplete_basic;
#[path = "../../../../src/previews/avatar/anatomy.rs"]
pub mod avatar_anatomy;
#[path = "../../../../src/previews/avatar/basic.rs"]
pub mod avatar_basic;
#[path = "../../../../src/previews/button/basic.rs"]
mod basic;
#[path = "../../../../src/previews/checkbox/anatomy.rs"]
pub mod checkbox_anatomy;
#[path = "../../../../src/previews/checkbox/basic.rs"]
pub mod checkbox_basic;
#[path = "../../../../src/previews/checkbox_group/anatomy.rs"]
pub mod checkbox_group_anatomy;
#[path = "../../../../src/previews/checkbox_group/basic.rs"]
pub mod checkbox_group_basic;
#[path = "../../../../src/previews/checkbox_group/parent.rs"]
pub mod checkbox_group_parent;
#[path = "../../../../src/previews/checkbox/mixed.rs"]
pub mod checkbox_mixed;
#[path = "../../../../src/previews/collapsible/anatomy.rs"]
pub mod collapsible_anatomy;
#[path = "../../../../src/previews/collapsible/basic.rs"]
pub mod collapsible_basic;
#[path = "../../../../src/previews/combobox/multiple.rs"]
pub mod combobox_multiple;
#[path = "../../../../src/previews/fieldset/anatomy.rs"]
pub mod fieldset_anatomy;
#[path = "../../../../src/previews/fieldset/basic.rs"]
pub mod fieldset_basic;
#[path = "../../../../src/previews/input/anatomy.rs"]
pub mod input_anatomy;
#[path = "../../../../src/previews/input/basic.rs"]
pub mod input_basic;
#[path = "../../../../src/previews/button/loading.rs"]
mod loading;
#[path = "../../../../src/previews/menu/long_list.rs"]
pub mod menu_long_list;
#[path = "../../../../src/previews/meter/anatomy.rs"]
pub mod meter_anatomy;
#[path = "../../../../src/previews/meter/basic.rs"]
pub mod meter_basic;
#[path = "../../../../src/previews/progress/anatomy.rs"]
pub mod progress_anatomy;
#[path = "../../../../src/previews/progress/basic.rs"]
pub mod progress_basic;
#[path = "../../../../src/previews/radio_group/anatomy.rs"]
pub mod radio_group_anatomy;
#[path = "../../../../src/previews/radio_group/basic.rs"]
pub mod radio_group_basic;
#[path = "../../../../src/previews/scroll_area/anatomy.rs"]
pub mod scroll_area_anatomy;
#[path = "../../../../src/previews/scroll_area/basic.rs"]
pub mod scroll_area_basic;
#[path = "../../../../src/previews/scroll_area/both.rs"]
pub mod scroll_area_both;
#[path = "../../../../src/previews/scroll_area/fade.rs"]
pub mod scroll_area_fade;
#[path = "../../../../src/previews/separator/anatomy.rs"]
pub mod separator_anatomy;
#[path = "../../../../src/previews/separator/basic.rs"]
pub mod separator_basic;
#[path = "../../../../src/previews/slider/anatomy.rs"]
pub mod slider_anatomy;
#[path = "../../../../src/previews/slider/basic.rs"]
pub mod slider_basic;
#[path = "../../../../src/previews/slider/range.rs"]
pub mod slider_range;
#[path = "../../../../src/previews/slider/steps.rs"]
pub mod slider_steps;
#[path = "../../../../src/previews/slider/vertical.rs"]
pub mod slider_vertical;
#[path = "../../../../src/previews/switch/anatomy.rs"]
pub mod switch_anatomy;
#[path = "../../../../src/previews/switch/basic.rs"]
pub mod switch_basic;
#[path = "../../../../src/previews/tabs/anatomy.rs"]
pub mod tabs_anatomy;
#[path = "../../../../src/previews/tabs/automatic.rs"]
pub mod tabs_automatic;
#[path = "../../../../src/previews/tabs/basic.rs"]
pub mod tabs_basic;
#[path = "../../../../src/previews/tabs/vertical.rs"]
pub mod tabs_vertical;
#[path = "../../../../src/previews/toggle/anatomy.rs"]
pub mod toggle_anatomy;
#[path = "../../../../src/previews/toggle/basic.rs"]
pub mod toggle_basic;
#[path = "../../../../src/previews/toggle_group/anatomy.rs"]
pub mod toggle_group_anatomy;
#[path = "../../../../src/previews/toggle_group/basic.rs"]
pub mod toggle_group_basic;
#[path = "../../../../src/previews/toggle_group/multiple.rs"]
pub mod toggle_group_multiple;
use gpui::{App, Context, Entity, Window, WindowOptions, div, prelude::*, px, rgb};
struct Examples {
    basic: Entity<basic::BasicButton>,
    loading: Entity<loading::LoadingButton>,
}
impl Render for Examples {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark;
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(32.))
            .bg(rgb(if dark { 0x0a0a0a } else { 0xffffff }))
            .child(self.basic.clone())
            .child(self.loading.clone())
    }
}
pub fn run() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.open_window(WindowOptions::default(), |window, cx| {
            cx.new(|cx| {
                cx.observe_window_appearance(window, |_, _, cx| cx.notify())
                    .detach();
                Examples {
                    basic: cx.new(|_| basic::BasicButton::new()),
                    loading: cx.new(|_| loading::LoadingButton::new()),
                }
            })
        })
        .expect("Button consumer window opens");
        cx.activate(true);
    });
}

#[path = "../../../../src/previews/field/basic.rs"]
pub mod field_basic;

#[path = "../../../../src/previews/field/on_blur.rs"]
pub mod field_on_blur;

#[path = "../../../../src/previews/field/anatomy.rs"]
pub mod field_anatomy;

#[path = "../../../../src/previews/number_field/basic.rs"]
pub mod number_field_basic;

#[path = "../../../../src/previews/number_field/anatomy.rs"]
pub mod number_field_anatomy;

#[path = "../../../../src/previews/form/validation.rs"]
pub mod form_validation;

#[path = "../../../../src/previews/form/anatomy.rs"]
pub mod form_anatomy;

#[path = "../../../../src/previews/toolbar/basic.rs"]
pub mod toolbar_basic;

#[path = "../../../../src/previews/toolbar/anatomy.rs"]
pub mod toolbar_anatomy;

#[path = "../../../../src/previews/select/basic.rs"]
pub mod select_basic;

#[path = "../../../../src/previews/select/anatomy.rs"]
pub mod select_anatomy;

#[path = "../../../../src/previews/select/multiple.rs"]
pub mod select_multiple;

#[path = "../../../../src/previews/select/grouped.rs"]
pub mod select_grouped;

#[path = "../../../../src/previews/select/object_values.rs"]
pub mod select_object_values;

#[path = "../../../../src/previews/popover/notifications.rs"]
pub mod popover_notifications;

#[path = "../../../../src/previews/popover/notification_schedule.rs"]
pub mod popover_schedule;

#[path = "../../../../src/previews/popover/anatomy.rs"]
pub mod popover_anatomy;
