//! Calendar is macOS-only (EventKit). Other platforms: module is not registered; these
//! stubs only keep `calendar/mod.rs` compiling.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auth {
    NotDetermined,
    Granted,
    Denied,
}

#[derive(Clone, Debug)]
pub struct RawEvent {
    pub id: String,
    pub title: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub all_day: bool,
    pub location: Option<String>,
    pub notes: Option<String>,
    pub url: Option<String>,
}

pub fn auth_status() -> Auth {
    Auth::Denied
}

pub fn request_access() -> bool {
    false
}

pub fn fetch_events(_from_ms: i64, _to_ms: i64) -> Vec<RawEvent> {
    Vec::new()
}
