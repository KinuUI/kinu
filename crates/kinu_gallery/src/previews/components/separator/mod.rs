pub mod anatomy;
pub mod horizontal;
pub mod in_list;
pub mod vertical;
pub mod vertical_menu;

pub const HORIZONTAL_SOURCE: &str = include_str!("horizontal.rs");
pub const VERTICAL_SOURCE: &str = include_str!("vertical.rs");
pub const VERTICAL_MENU_SOURCE: &str = include_str!("vertical_menu.rs");
pub const IN_LIST_SOURCE: &str = include_str!("in_list.rs");
