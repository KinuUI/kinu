pub mod anatomy;
pub mod disabled;
pub mod invalid;
pub mod placeholder;

pub const PLACEHOLDER_SOURCE: &str = include_str!("placeholder.rs");
pub const DISABLED_SOURCE: &str = include_str!("disabled.rs");
pub const INVALID_SOURCE: &str = include_str!("invalid.rs");
