//! Module `calendar`: upcoming events (next 24h) from EventKit, read-only.
//! Activity appears when an event starts within 10 minutes, with a one-click meeting link.

#[cfg(target_os = "macos")]
pub mod eventkit;
#[cfg(not(target_os = "macos"))]
#[path = "eventkit_stub.rs"]
pub mod eventkit;

use super::super::{Module, ModuleCtx, Permission, activity::{ActivityInput, Priority}};
use async_trait::async_trait;
use eventkit::{Auth, RawEvent};
use regex::Regex;
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

pub const ACTIVITY_WINDOW_MIN: i64 = 10;
/// Keep showing the activity this long after the start time.
const GRACE_AFTER_START_MS: i64 = 5 * 60_000;
const DAY_MS: i64 = 24 * 3_600_000;

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

// ---------- pure logic ----------

fn link_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"https?://[^\s<>"')\]]+"#).unwrap())
}

fn is_meeting_host(url: &str) -> bool {
    let rest = url.split_once("://").map(|x| x.1).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").split(':').next().unwrap_or("").to_lowercase();
    let ends = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    ends("zoom.us") || ends("zoomgov.com") || host == "meet.google.com" || host == "teams.microsoft.com" || host == "teams.live.com"
}

/// First Zoom / Google Meet / Teams URL found in the given texts (priority: in order).
pub fn extract_meeting_link(texts: &[Option<&str>]) -> Option<String> {
    for t in texts.iter().flatten() {
        for m in link_re().find_iter(t) {
            let u = m.as_str().trim_end_matches(['.', ',', ';']);
            if is_meeting_host(u) {
                return Some(u.to_string());
            }
        }
    }
    None
}

/// Whole minutes until start, rounded up (8m01s → 9). Negative once started.
pub fn minutes_until(start_ms: i64, now: i64) -> i64 {
    let d = start_ms - now;
    if d >= 0 { (d + 59_999) / 60_000 } else { -((-d) / 60_000) }
}

pub fn starts_label(start_ms: i64, now: i64) -> String {
    let m = minutes_until(start_ms, now);
    if m > 0 { format!("sau {m} phút") } else { "đang bắt đầu".to_string() }
}

/// Should this event drive the compact activity right now?
pub fn in_activity_window(start_ms: i64, end_ms: i64, now: i64, all_day: bool) -> bool {
    !all_day && now < end_ms && start_ms - now <= ACTIVITY_WINDOW_MIN * 60_000 && now <= start_ms + GRACE_AFTER_START_MS
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct EventView {
    pub id: String,
    pub title: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub all_day: bool,
    pub location: Option<String>,
    pub link: Option<String>,
}

pub fn to_view(e: RawEvent) -> EventView {
    let link = extract_meeting_link(&[e.url.as_deref(), e.location.as_deref(), e.notes.as_deref()]);
    EventView { id: e.id, title: e.title, start_ms: e.start_ms, end_ms: e.end_ms, all_day: e.all_day, location: e.location.filter(|l| !l.is_empty()), link }
}

/// Upcoming (not yet ended) events sorted by start.
pub fn upcoming(mut v: Vec<EventView>, now: i64) -> Vec<EventView> {
    v.retain(|e| e.end_ms > now);
    v.sort_by_key(|e| (e.start_ms, e.id.clone()));
    v
}

/// Only http(s) URLs may be opened from the UI.
pub fn is_openable_url(u: &str) -> bool {
    (u.starts_with("https://") || u.starts_with("http://")) && !u.contains(char::is_whitespace)
}

// ---------- module ----------

#[derive(Clone)]
struct Snapshot {
    permission: &'static str,
    events: Vec<EventView>,
}

impl Snapshot {
    fn json(&self, now: i64) -> Value {
        json!({ "permission": self.permission, "events": self.events, "now_ms": now })
    }
}

#[derive(Clone)]
pub struct Calendar {
    snap: Arc<Mutex<Snapshot>>,
}

impl Default for Calendar {
    fn default() -> Self {
        Self { snap: Arc::new(Mutex::new(Snapshot { permission: "unknown", events: vec![] })) }
    }
}

fn perm_str(a: Auth) -> &'static str {
    match a {
        Auth::Granted => "granted",
        Auth::NotDetermined => "undetermined",
        Auth::Denied => "denied",
    }
}

fn sync_activity(ctx: &ModuleCtx, snap: &Snapshot, now: i64) {
    let next = snap.events.iter().find(|e| in_activity_window(e.start_ms, e.end_ms, now, e.all_day));
    match next {
        Some(e) => ctx.push_activity(ActivityInput {
            key: "next-event".into(),
            priority: Priority::High,
            ttl_ms: None,
            peek: false,
            compact: json!({ "title": e.title, "label": starts_label(e.start_ms, now), "link": e.link }),
        }),
        None => ctx.clear_activity("next-event"),
    }
}

#[async_trait]
impl Module for Calendar {
    fn id(&self) -> &'static str {
        "calendar"
    }
    fn label(&self) -> &'static str {
        "Lịch"
    }
    fn permissions(&self) -> &'static [Permission] {
        &[Permission::Calendar]
    }
    fn default_enabled(&self) -> bool {
        false
    }

    async fn start(&self, ctx: ModuleCtx) -> anyhow::Result<()> {
        let state = self.snap.clone();
        let owner = ctx.clone();
        owner.spawn(async move {
            let mut ticks = 0u32;
            loop {
                let mut auth = tokio::task::spawn_blocking(eventkit::auth_status).await.unwrap_or(Auth::Denied);
                if auth == Auth::NotDetermined {
                    let ok = tokio::task::spawn_blocking(eventkit::request_access).await.unwrap_or(false);
                    auth = if ok { Auth::Granted } else { Auth::Denied };
                }
                let now = now_ms();
                if auth == Auth::Granted && (ticks % 2 == 0 || state.lock().unwrap().permission != "granted") {
                    let raw = tokio::task::spawn_blocking(move || eventkit::fetch_events(now, now + DAY_MS)).await.unwrap_or_default();
                    let events = upcoming(raw.into_iter().map(to_view).collect(), now);
                    *state.lock().unwrap() = Snapshot { permission: "granted", events };
                } else if auth != Auth::Granted {
                    *state.lock().unwrap() = Snapshot { permission: perm_str(auth), events: vec![] };
                }
                let snap = state.lock().unwrap().clone();
                // Drop events that ended between refreshes.
                let snap = Snapshot { events: upcoming(snap.events, now), ..snap };
                sync_activity(&ctx, &snap, now);
                ctx.emit(snap.json(now));
                ticks = ticks.wrapping_add(1);
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
        });
        Ok(())
    }

    async fn command(&self, name: &str, args: Value) -> anyhow::Result<Value> {
        match name {
            "events" => {
                let now = now_ms();
                let s = self.snap.lock().unwrap().clone();
                Ok(Snapshot { events: upcoming(s.events, now), ..s }.json(now))
            }
            "open_url" => {
                let url = args["url"].as_str().unwrap_or_default();
                if !is_openable_url(url) {
                    anyhow::bail!("refusing to open non-http url");
                }
                crate::platform::open_url(url)?;
                Ok(Value::Null)
            }
            "open_settings" => {
                crate::platform::open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars")?;
                Ok(Value::Null)
            }
            _ => anyhow::bail!("unknown command: {name}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_zoom_meet_teams() {
        let z = extract_meeting_link(&[None, Some("Join: https://us02web.zoom.us/j/123456?pwd=abc. Thanks")]);
        assert_eq!(z.as_deref(), Some("https://us02web.zoom.us/j/123456?pwd=abc"));
        let m = extract_meeting_link(&[Some("https://meet.google.com/abc-defg-hij")]);
        assert_eq!(m.as_deref(), Some("https://meet.google.com/abc-defg-hij"));
        let t = extract_meeting_link(&[Some("<https://teams.microsoft.com/l/meetup-join/19%3a...>")]);
        assert!(t.unwrap().starts_with("https://teams.microsoft.com/l/meetup-join/"));
    }

    #[test]
    fn ignores_other_and_lookalike_hosts() {
        assert!(extract_meeting_link(&[Some("see https://example.com/zoom.us")]).is_none());
        assert!(extract_meeting_link(&[Some("https://notzoom.us/j/1")]).is_none());
        assert!(extract_meeting_link(&[Some("https://evil.com/?u=meet.google.com")]).is_none());
        assert!(extract_meeting_link(&[None, None]).is_none());
    }

    #[test]
    fn skips_non_meeting_url_to_find_later() {
        let r = extract_meeting_link(&[Some("doc https://docs.example.com/x then https://meet.google.com/a-b-c")]);
        assert_eq!(r.as_deref(), Some("https://meet.google.com/a-b-c"));
    }

    #[test]
    fn minutes_rounding() {
        let now = 1_000_000;
        assert_eq!(minutes_until(now + 8 * 60_000, now), 8);
        assert_eq!(minutes_until(now + 7 * 60_000 + 1, now), 8);
        assert_eq!(minutes_until(now, now), 0);
        assert_eq!(minutes_until(now - 90_000, now), -1);
        assert_eq!(starts_label(now + 8 * 60_000, now), "sau 8 phút");
        assert_eq!(starts_label(now - 30_000, now), "đang bắt đầu");
    }

    #[test]
    fn activity_window() {
        let now = 10_000_000;
        let m = 60_000;
        assert!(in_activity_window(now + 10 * m, now + 40 * m, now, false));
        assert!(!in_activity_window(now + 11 * m, now + 40 * m, now, false));
        assert!(in_activity_window(now - 3 * m, now + 30 * m, now, false));
        assert!(!in_activity_window(now - 6 * m, now + 30 * m, now, false));
        assert!(!in_activity_window(now - m, now - 1, now, false));
        assert!(!in_activity_window(now + m, now + 2 * m, now, true));
    }

    #[test]
    fn upcoming_sorts_and_drops_ended() {
        let ev = |id: &str, s: i64, e: i64| EventView { id: id.into(), title: id.into(), start_ms: s, end_ms: e, all_day: false, location: None, link: None };
        let v = upcoming(vec![ev("b", 20, 30), ev("old", 1, 5), ev("a", 10, 15)], 8);
        assert_eq!(v.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn url_guard() {
        assert!(is_openable_url("https://zoom.us/j/1"));
        assert!(!is_openable_url("file:///etc/passwd"));
        assert!(!is_openable_url("https://a.com -a"));
    }
}
