//! Thin EventKit wrapper. EventKit objects are not `Send`, so every call creates its own
//! store and returns plain data. Calendar data is read-only and never written to disk.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_event_kit::{EKAuthorizationStatus, EKEntityType, EKEventStore};
use objc2_foundation::{NSDate, NSError};
use std::sync::mpsc;
use std::time::Duration;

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
    let s = unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Event) };
    if s == EKAuthorizationStatus::FullAccess {
        Auth::Granted
    } else if s == EKAuthorizationStatus::NotDetermined {
        Auth::NotDetermined
    } else {
        // Denied, Restricted, WriteOnly (we need to read) → treat as denied.
        Auth::Denied
    }
}

/// Show the system permission prompt (blocks until the user answers, max 2 minutes).
pub fn request_access() -> bool {
    let (tx, rx) = mpsc::channel::<bool>();
    let store: Retained<EKEventStore> = unsafe { EKEventStore::new() };
    let block = RcBlock::new(move |granted: Bool, _err: *mut NSError| {
        let _ = tx.send(granted.as_bool());
    });
    unsafe { store.requestFullAccessToEventsWithCompletion(RcBlock::as_ptr(&block)) };
    rx.recv_timeout(Duration::from_secs(120)).unwrap_or(false)
}

/// Events overlapping `[from_ms, to_ms]` (unix ms), unsorted.
pub fn fetch_events(from_ms: i64, to_ms: i64) -> Vec<RawEvent> {
    let store: Retained<EKEventStore> = unsafe { EKEventStore::new() };
    let start = NSDate::dateWithTimeIntervalSince1970(from_ms as f64 / 1000.0);
    let end = NSDate::dateWithTimeIntervalSince1970(to_ms as f64 / 1000.0);
    let pred = unsafe { store.predicateForEventsWithStartDate_endDate_calendars(&start, &end, None) };
    let events = unsafe { store.eventsMatchingPredicate(&pred) };
    events
        .iter()
        .map(|e| unsafe {
            RawEvent {
                id: e.eventIdentifier().map(|s| s.to_string()).unwrap_or_default(),
                title: e.title().to_string(),
                start_ms: (e.startDate().timeIntervalSince1970() * 1000.0) as i64,
                end_ms: (e.endDate().timeIntervalSince1970() * 1000.0) as i64,
                all_day: e.isAllDay(),
                location: e.location().map(|s| s.to_string()),
                notes: e.notes().map(|s| s.to_string()),
                url: e.URL().and_then(|u| u.absoluteString()).map(|s| s.to_string()),
            }
        })
        .collect()
}
