mod app;
pub mod previews;

pub use app::run;

pub mod ui {
    pub use crate::button_group;
    pub use crate::icon;
    pub use crate::spinner;
    pub use crate::styled_button as button;
    pub use crate::styled_input as input;
    pub use crate::styled_separator as separator;
}
#[path = "../../../registry/button_group.rs"]
pub mod button_group;
#[path = "../../../registry/icon.rs"]
pub mod icon;
#[path = "../../../registry/spinner.rs"]
pub mod spinner;
pub mod styled_button {
    include!(concat!(env!("OUT_DIR"), "/styled_button.rs"));
}
pub mod styled_input {
    include!(concat!(env!("OUT_DIR"), "/styled_input.rs"));
}
#[path = "../../../registry/theme.rs"]
pub mod theme;

#[path = "../../../registry/catalog.rs"]
pub mod component_catalog;

pub use styled_button as button;

#[path = "../../../registry/separator.rs"]
pub mod styled_separator;
