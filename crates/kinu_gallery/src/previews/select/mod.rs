pub mod anatomy;
pub mod basic;

pub const BASIC_SOURCE: &str = include_str!("basic.rs");

pub mod grouped;
pub mod multiple;

pub const GROUPED_SOURCE: &str = include_str!("grouped.rs");
pub const MULTIPLE_SOURCE: &str = include_str!("multiple.rs");

pub mod object_values;
pub const OBJECT_VALUES_SOURCE: &str = include_str!("object_values.rs");
