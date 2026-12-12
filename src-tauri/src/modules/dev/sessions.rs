//! Claude Code session tracking: hook event -> state mapping, GC, activity projection.

use crate::modules::activity::{ActivityInput, Priority};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Sessions without any event for this long are dropped.
pub const GC_TTL: Duration = Duration::from_secs(30 * 60);
/// How long a "done" activity stays in compact mode.
pub const DONE_ACTIVITY_TTL_MS: u64 = 10_000;
pub const ERROR_ACTIVITY_TTL_MS: u64 = 15_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Running,
    Waiting,
    Idle,
    Done,
    Paused,
    Error,
}

/// Loosely parsed hook payload: unknown/missing fields are ignored. `tool_input` and
/// `transcript_path` are deliberately not modelled (never stored, never logged).
#[derive(Debug, Default, Deserialize)]
pub struct HookPayload {
    pub session_id: Option<String>,
    pub cwd: Option<String>,
    pub hook_event_name: Option<String>,
    pub notification_type: Option<String>,
    pub message: Option<String>,
    pub background_tasks: Option<Value>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Transition {
    Set(State),
    Remove,
    Keep,
}

fn non_empty(v: &Option<Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(_)) => true,
    }
}

/// The mapping table from the plan.
pub fn map_event(p: &HookPayload) -> Transition {
    match p.hook_event_name.as_deref().unwrap_or("") {
        "UserPromptSubmit" | "PreToolUse" | "PostToolUse" | "SubagentStart" => Transition::Set(State::Running),
        "PermissionRequest" => Transition::Set(State::Waiting),
        "Notification" => match p.notification_type.as_deref() {
            Some("permission_prompt") | Some("elicitation_dialog") => Transition::Set(State::Waiting),
            Some("idle_prompt") => Transition::Set(State::Idle),
            _ => Transition::Keep,
        },
        "Stop" => {
            if non_empty(&p.background_tasks) {
                Transition::Set(State::Paused)
            } else {
                Transition::Set(State::Done)
            }
        }
        "StopFailure" => Transition::Set(State::Error),
        "Interrupt" => Transition::Set(State::Idle),
        "SessionEnd" => Transition::Remove,
        _ => Transition::Keep,
    }
}

#[derive(Clone, Debug)]
pub struct Session {
    pub id: String,
    pub cwd: String,
    pub state: State,
    pub started: Instant,
    pub state_since: Instant,
    pub updated: Instant,
    pub last_msg: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct SessionView {
    pub id: String,
    pub cwd: String,
    pub project: String,
    pub state: State,
    pub running_secs: u64,
    pub state_secs: u64,
    pub last_msg: Option<String>,
}

pub fn project_name(cwd: &str) -> String {
    cwd.trim_end_matches('/').rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or("claude").to_string()
}

impl Session {
    pub fn view(&self, now: Instant) -> SessionView {
        SessionView {
            id: self.id.clone(),
            cwd: self.cwd.clone(),
            project: project_name(&self.cwd),
            state: self.state,
            running_secs: now.saturating_duration_since(self.started).as_secs(),
            state_secs: now.saturating_duration_since(self.state_since).as_secs(),
            last_msg: self.last_msg.clone(),
        }
    }
}

pub enum Applied {
    /// Session created/updated.
    Updated(SessionView),
    Removed(String),
    Ignored,
}

#[derive(Default)]
pub struct Sessions {
    map: HashMap<String, Session>,
}

impl Sessions {
    pub fn apply(&mut self, p: &HookPayload, now: Instant) -> Applied {
        let Some(id) = p.session_id.clone().filter(|s| !s.is_empty()) else { return Applied::Ignored };
        let tr = map_event(p);
        if tr == Transition::Remove {
            return if self.map.remove(&id).is_some() { Applied::Removed(id) } else { Applied::Ignored };
        }
        let s = self.map.entry(id.clone()).or_insert_with(|| Session {
            id,
            cwd: String::new(),
            state: State::Idle,
            started: now,
            state_since: now,
            updated: now,
            last_msg: None,
        });
        s.updated = now;
        if let Some(c) = p.cwd.as_ref().filter(|c| !c.is_empty()) {
            s.cwd = c.clone();
        }
        if let Some(m) = p.message.as_ref().filter(|m| !m.is_empty()) {
            // Keep it short; the notification text is the only free text we retain.
            s.last_msg = Some(m.chars().take(200).collect());
        }
        if let Transition::Set(st) = tr {
            if s.state != st {
                s.state = st;
                s.state_since = now;
            }
            // A new prompt starts a fresh run.
            if p.hook_event_name.as_deref() == Some("UserPromptSubmit") {
                s.last_msg = None;
            }
        }
        Applied::Updated(s.view(now))
    }

    /// Drop sessions silent for longer than `ttl`; returns their ids.
    pub fn gc(&mut self, now: Instant, ttl: Duration) -> Vec<String> {
        let dead: Vec<String> =
            self.map.values().filter(|s| now.saturating_duration_since(s.updated) >= ttl).map(|s| s.id.clone()).collect();
        for id in &dead {
            self.map.remove(id);
        }
        dead
    }

    pub fn views(&self, now: Instant) -> Vec<SessionView> {
        let mut v: Vec<SessionView> = self.map.values().map(|s| s.view(now)).collect();
        v.sort_by(|a, b| a.project.cmp(&b.project).then(a.id.cmp(&b.id)));
        v
    }

    pub fn has_cwd(&self, cwd: &str) -> bool {
        self.map.values().any(|s| s.cwd == cwd)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }
}

pub fn activity_key(session_id: &str) -> String {
    format!("claude:{session_id}")
}

/// Compact-mode activity for a session; `None` = nothing to show (clear the key).
pub fn activity_for(v: &SessionView) -> Option<ActivityInput> {
    let (priority, ttl_ms, peek) = match v.state {
        State::Waiting => (Priority::Critical, None, true),
        State::Running => (Priority::Normal, None, false),
        State::Paused => (Priority::Normal, None, false),
        State::Done => (Priority::High, Some(DONE_ACTIVITY_TTL_MS), true),
        State::Error => (Priority::High, Some(ERROR_ACTIVITY_TTL_MS), true),
        State::Idle => return None,
    };
    Some(ActivityInput {
        key: activity_key(&v.id),
        priority,
        ttl_ms,
        peek,
        compact: json!({ "state": v.state, "project": v.project, "session_id": v.id }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(name: &str) -> HookPayload {
        HookPayload {
            session_id: Some("s1".into()),
            cwd: Some("/Users/a/proj".into()),
            hook_event_name: Some(name.into()),
            ..Default::default()
        }
    }
    fn state_of(p: &HookPayload) -> Transition {
        map_event(p)
    }

    #[test]
    fn mapping_table() {
        for n in ["UserPromptSubmit", "PreToolUse", "PostToolUse", "SubagentStart"] {
            assert_eq!(state_of(&ev(n)), Transition::Set(State::Running), "{n}");
        }
        assert_eq!(state_of(&ev("PermissionRequest")), Transition::Set(State::Waiting));
        assert_eq!(state_of(&ev("StopFailure")), Transition::Set(State::Error));
        assert_eq!(state_of(&ev("Interrupt")), Transition::Set(State::Idle));
        assert_eq!(state_of(&ev("SessionEnd")), Transition::Remove);
        assert_eq!(state_of(&ev("Whatever")), Transition::Keep);
    }

    #[test]
    fn notification_types() {
        let mut p = ev("Notification");
        p.notification_type = Some("permission_prompt".into());
        assert_eq!(map_event(&p), Transition::Set(State::Waiting));
        p.notification_type = Some("elicitation_dialog".into());
        assert_eq!(map_event(&p), Transition::Set(State::Waiting));
        p.notification_type = Some("idle_prompt".into());
        assert_eq!(map_event(&p), Transition::Set(State::Idle));
        p.notification_type = Some("auth_success".into());
        assert_eq!(map_event(&p), Transition::Keep);
    }

    #[test]
    fn stop_with_background_tasks_is_paused() {
        let mut p = ev("Stop");
        assert_eq!(map_event(&p), Transition::Set(State::Done));
        p.background_tasks = Some(json!([]));
        assert_eq!(map_event(&p), Transition::Set(State::Done));
        p.background_tasks = Some(json!([{"id": "bg1"}]));
        assert_eq!(map_event(&p), Transition::Set(State::Paused));
    }

    #[test]
    fn apply_and_remove() {
        let mut s = Sessions::default();
        let t = Instant::now();
        let Applied::Updated(v) = s.apply(&ev("PermissionRequest"), t) else { panic!() };
        assert_eq!(v.state, State::Waiting);
        assert_eq!(v.project, "proj");
        assert!(matches!(s.apply(&ev("SessionEnd"), t), Applied::Removed(_)));
        assert!(matches!(s.apply(&ev("SessionEnd"), t), Applied::Ignored));
        assert_eq!(s.len(), 0);
    }

    #[test]
    fn missing_session_id_ignored() {
        let mut s = Sessions::default();
        let p = HookPayload { hook_event_name: Some("Stop".into()), ..Default::default() };
        assert!(matches!(s.apply(&p, Instant::now()), Applied::Ignored));
    }

    #[test]
    fn gc_after_30_minutes() {
        let mut s = Sessions::default();
        let t = Instant::now();
        s.apply(&ev("PreToolUse"), t);
        assert!(s.gc(t + Duration::from_secs(29 * 60), GC_TTL).is_empty());
        assert_eq!(s.gc(t + Duration::from_secs(30 * 60), GC_TTL), vec!["s1".to_string()]);
        assert_eq!(s.len(), 0);
    }

    #[test]
    fn activity_projection() {
        let t = Instant::now();
        let mut s = Sessions::default();
        let Applied::Updated(v) = s.apply(&ev("PermissionRequest"), t) else { panic!() };
        let a = activity_for(&v).unwrap();
        assert_eq!(a.priority, Priority::Critical);
        assert!(a.ttl_ms.is_none());
        let Applied::Updated(v) = s.apply(&ev("Stop"), t) else { panic!() };
        let a = activity_for(&v).unwrap();
        assert_eq!(a.ttl_ms, Some(DONE_ACTIVITY_TTL_MS));
        let Applied::Updated(v) = s.apply(&ev("Interrupt"), t) else { panic!() };
        assert!(activity_for(&v).is_none());
    }

    #[test]
    fn lenient_parse_ignores_unknown_fields() {
        let p: HookPayload = serde_json::from_str(
            r#"{"session_id":"x","hook_event_name":"PreToolUse","tool_input":{"a":1},"new_field":[1],"message":null}"#,
        )
        .unwrap();
        assert_eq!(p.session_id.as_deref(), Some("x"));
    }
}
