pub mod anatomy;
pub mod notification_schedule;
pub mod notifications;

pub const NOTIFICATIONS_SOURCE: &str = include_str!("notifications.rs");
pub const SCHEDULE_SOURCE: &str = include_str!("notification_schedule.rs");
