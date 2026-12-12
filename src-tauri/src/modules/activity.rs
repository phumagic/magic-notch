//! ActivityHub: modules push "activities"; the hub picks the one shown in compact mode.
//! Priority `critical > high > normal > ambient`; ties → newest. TTL auto-expires.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    Ambient,
    Normal,
    High,
    Critical,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ActivityInput {
    pub key: String,
    pub priority: Priority,
    pub ttl_ms: Option<u64>,
    /// Briefly expand the island (3s) when this activity is pushed.
    #[serde(default)]
    pub peek: bool,
    pub compact: Value,
}

#[derive(Clone, Debug)]
pub struct Activity {
    pub module: String,
    pub key: String,
    pub priority: Priority,
    pub peek: bool,
    pub compact: Value,
    pub created: Instant,
    pub expires: Option<Instant>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ActivityView {
    pub module: String,
    pub key: String,
    pub priority: Priority,
    pub compact: Value,
}

#[derive(Default, Debug)]
pub struct HubInner {
    items: Vec<Activity>,
    dnd: bool,
}

impl HubInner {
    pub fn push(&mut self, module: &str, a: ActivityInput, now: Instant) {
        self.items.retain(|x| !(x.module == module && x.key == a.key));
        self.items.push(Activity {
            module: module.to_string(),
            key: a.key,
            priority: a.priority,
            peek: a.peek,
            compact: a.compact,
            created: now,
            expires: a.ttl_ms.map(|ms| now + Duration::from_millis(ms)),
        });
    }

    pub fn remove(&mut self, module: &str, key: &str) {
        self.items.retain(|x| !(x.module == module && x.key == key));
    }

    pub fn remove_module(&mut self, module: &str) {
        self.items.retain(|x| x.module != module);
    }

    pub fn prune(&mut self, now: Instant) -> bool {
        let before = self.items.len();
        self.items.retain(|x| x.expires.is_none_or(|e| now < e));
        before != self.items.len()
    }

    pub fn set_dnd(&mut self, dnd: bool) {
        self.dnd = dnd;
    }

    /// Highest priority, newest wins ties. DND only lets `critical` through.
    pub fn top(&self, now: Instant) -> Option<&Activity> {
        self.items
            .iter()
            .filter(|x| x.expires.is_none_or(|e| now < e))
            .filter(|x| !self.dnd || x.priority == Priority::Critical)
            .max_by_key(|x| (x.priority, x.created))
    }
}

/// Handle shared with modules. `on_change` is invoked after each mutation (set by the island).
#[derive(Clone)]
pub struct ActivityHub {
    pub inner: Arc<Mutex<HubInner>>,
    on_change: Arc<dyn Fn(Option<ActivityView>, bool) + Send + Sync>,
}

impl ActivityHub {
    pub fn new(on_change: impl Fn(Option<ActivityView>, bool) + Send + Sync + 'static) -> Self {
        Self { inner: Arc::default(), on_change: Arc::new(on_change) }
    }

    fn notify(&self, peek: bool) {
        let now = Instant::now();
        let top = self.inner.lock().unwrap().top(now).map(|a| ActivityView {
            module: a.module.clone(),
            key: a.key.clone(),
            priority: a.priority,
            compact: a.compact.clone(),
        });
        (self.on_change)(top, peek);
    }

    pub fn push(&self, module: &str, a: ActivityInput) {
        let peek = a.peek;
        self.inner.lock().unwrap().push(module, a, Instant::now());
        self.notify(peek);
    }

    pub fn remove(&self, module: &str, key: &str) {
        self.inner.lock().unwrap().remove(module, key);
        self.notify(false);
    }

    pub fn remove_module(&self, module: &str) {
        self.inner.lock().unwrap().remove_module(module);
        self.notify(false);
    }

    pub fn set_dnd(&self, dnd: bool) {
        self.inner.lock().unwrap().set_dnd(dnd);
        self.notify(false);
    }

    /// Called periodically by the island loop to expire TTLs.
    pub fn prune(&self) {
        let changed = self.inner.lock().unwrap().prune(Instant::now());
        if changed {
            self.notify(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn input(key: &str, p: Priority, ttl: Option<u64>) -> ActivityInput {
        ActivityInput { key: key.into(), priority: p, ttl_ms: ttl, peek: false, compact: json!({}) }
    }

    #[test]
    fn highest_priority_wins_then_newest() {
        let mut h = HubInner::default();
        let t = Instant::now();
        h.push("a", input("1", Priority::Normal, None), t);
        h.push("b", input("2", Priority::High, None), t);
        h.push("c", input("3", Priority::High, None), t + Duration::from_millis(5));
        assert_eq!(h.top(t).unwrap().module, "c");
    }

    #[test]
    fn ttl_expires() {
        let mut h = HubInner::default();
        let t = Instant::now();
        h.push("a", input("1", Priority::Normal, Some(100)), t);
        assert!(h.top(t).is_some());
        assert!(h.top(t + Duration::from_millis(200)).is_none());
        assert!(h.prune(t + Duration::from_millis(200)));
    }

    #[test]
    fn dnd_only_critical() {
        let mut h = HubInner::default();
        let t = Instant::now();
        h.push("a", input("1", Priority::High, None), t);
        h.set_dnd(true);
        assert!(h.top(t).is_none());
        h.push("b", input("2", Priority::Critical, None), t);
        assert_eq!(h.top(t).unwrap().module, "b");
    }

    #[test]
    fn same_key_replaces() {
        let mut h = HubInner::default();
        let t = Instant::now();
        h.push("a", input("1", Priority::Normal, None), t);
        h.push("a", input("1", Priority::Ambient, None), t);
        assert_eq!(h.top(t).unwrap().priority, Priority::Ambient);
    }
}
