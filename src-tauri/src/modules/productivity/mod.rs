//! Productivity lite: two independent modules, `timer` and `calendar`.

pub mod calendar;
pub mod timer;

#[cfg(target_os = "macos")]
pub use calendar::Calendar;
pub use timer::Timer;
