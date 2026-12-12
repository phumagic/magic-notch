//! Now-playing model: NDJSON line parsing, diff merging, conversion to the UI view.

use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// What the UI renders. Artwork is NOT included (fetched on demand by `artwork_hash`).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app_bundle: String,
    pub playing: bool,
    /// Elapsed position at `ts_ms`.
    pub elapsed_ms: u64,
    /// `None` for livestreams / unknown (UI hides progress).
    pub duration_ms: Option<u64>,
    pub rate: f64,
    /// Epoch ms when `elapsed_ms` was sampled; UI extrapolates `elapsed + (now - ts) * rate`.
    pub ts_ms: u64,
    pub artwork_hash: Option<String>,
}

impl NowPlaying {
    /// Position extrapolated to epoch `t_ms` (what the UI shows).
    pub fn elapsed_at(&self, t_ms: u64) -> f64 {
        self.elapsed_ms as f64 + (t_ms as f64 - self.ts_ms as f64) * self.rate
    }

    /// Equal for UI purposes: ignores `elapsed_ms`/`ts_ms` unless the position drifted > 1.5s
    /// from what the UI would already extrapolate (seek, restart, pause/resume).
    pub fn materially_eq(&self, o: &NowPlaying) -> bool {
        let mut a = self.clone();
        a.elapsed_ms = o.elapsed_ms;
        a.ts_ms = o.ts_ms;
        a == *o && (self.elapsed_at(o.ts_ms) - o.elapsed_ms as f64).abs() < 1500.0
    }

    /// Same track (ignores position/play state).
    pub fn same_track(&self, o: &NowPlaying) -> bool {
        self.title == o.title && self.artist == o.artist && self.app_bundle == o.app_bundle
    }
}

/// Raw adapter state: merged payload keys (including artwork base64).
#[derive(Default, Debug)]
pub struct Raw(pub Map<String, Value>);

/// Parse one NDJSON line from `adapter stream`. Returns `(diff, payload)`.
/// Tolerates non-standard `Infinity`/`NaN` literals (livestream durations).
pub fn parse_line(line: &str) -> Option<(bool, Map<String, Value>)> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let v: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => {
            let fixed = line.replace(":-Infinity", ":null").replace(":Infinity", ":null").replace(":NaN", ":null");
            serde_json::from_str(&fixed).ok()?
        }
    };
    if v.get("type")?.as_str()? != "data" {
        return None;
    }
    let diff = v.get("diff").and_then(Value::as_bool).unwrap_or(false);
    match v.get("payload")? {
        Value::Object(m) => Some((diff, m.clone())),
        _ => None,
    }
}

impl Raw {
    /// Non-diff replaces the state; diff merges (null = key removed).
    pub fn apply(&mut self, diff: bool, payload: Map<String, Value>) {
        if !diff {
            self.0 = payload;
            return;
        }
        for (k, v) in payload {
            if v.is_null() {
                self.0.remove(&k);
            } else {
                self.0.insert(k, v);
            }
        }
    }

    pub fn artwork_data_url(&self) -> Option<(String, String)> {
        let data = self.0.get("artworkData")?.as_str()?;
        if data.is_empty() {
            return None;
        }
        let mime = self.0.get("artworkMimeType").and_then(Value::as_str).unwrap_or("image/png");
        Some((hash_str(data), format!("data:{mime};base64,{data}")))
    }

    pub fn view(&self) -> Option<NowPlaying> {
        let m = &self.0;
        let s = |k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let title = s("title");
        if title.is_empty() {
            return None;
        }
        let micros = |k: &str| m.get(k).and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0);
        let playing = m.get("playing").and_then(Value::as_bool).unwrap_or(false);
        let rate_raw = m.get("playbackRate").and_then(Value::as_f64).unwrap_or(0.0);
        // Some players report rate 0 while playing; treat as realtime.
        let rate = if playing { if rate_raw > 0.0 { rate_raw } else { 1.0 } } else { 0.0 };
        // Durations beyond ~10 days are bogus (livestream sentinel values).
        let duration_ms = micros("durationMicros").map(|x| x / 1000.0).filter(|d| *d > 0.0 && *d < 8.64e8).map(|d| d as u64);
        Some(NowPlaying {
            title,
            artist: s("artist"),
            album: s("album"),
            app_bundle: s("bundleIdentifier"),
            playing,
            elapsed_ms: micros("elapsedTimeMicros").map(|x| (x / 1000.0) as u64).unwrap_or(0),
            duration_ms,
            rate,
            ts_ms: micros("timestampEpochMicros").map(|x| (x / 1000.0) as u64).unwrap_or_else(now_ms),
            artwork_hash: self.artwork_data_url().map(|(h, _)| h),
        })
    }
}

pub fn hash_str(s: &str) -> String {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FULL: &str = r#"{"type":"data","diff":false,"payload":{"title":"Song","artist":"A","album":"B","bundleIdentifier":"com.apple.Music","playing":true,"playbackRate":1,"elapsedTimeMicros":10500000,"timestampEpochMicros":1700000000000000,"durationMicros":200000000,"artworkData":"AAAA","artworkMimeType":"image/jpeg"}}"#;

    fn raw_full() -> Raw {
        let (d, p) = parse_line(FULL).unwrap();
        let mut r = Raw::default();
        r.apply(d, p);
        r
    }

    #[test]
    fn parses_full_line() {
        let v = raw_full().view().unwrap();
        assert_eq!(v.title, "Song");
        assert_eq!(v.elapsed_ms, 10_500);
        assert_eq!(v.duration_ms, Some(200_000));
        assert_eq!(v.ts_ms, 1_700_000_000_000);
        assert!(v.playing && v.rate == 1.0);
        assert!(v.artwork_hash.is_some());
    }

    #[test]
    fn diff_merges_and_null_removes() {
        let mut r = raw_full();
        let (d, p) = parse_line(r#"{"type":"data","diff":true,"payload":{"playing":false,"artworkData":null,"elapsedTimeMicros":20000000}}"#).unwrap();
        assert!(d);
        r.apply(d, p);
        let v = r.view().unwrap();
        assert!(!v.playing);
        assert_eq!(v.rate, 0.0);
        assert_eq!(v.elapsed_ms, 20_000);
        assert_eq!(v.title, "Song"); // untouched key survives
        assert!(v.artwork_hash.is_none());
        assert!(r.artwork_data_url().is_none());
    }

    #[test]
    fn full_payload_replaces_and_empty_means_nothing_playing() {
        let mut r = raw_full();
        let (d, p) = parse_line(r#"{"type":"data","diff":false,"payload":{}}"#).unwrap();
        r.apply(d, p);
        assert!(r.view().is_none());
    }

    #[test]
    fn infinity_duration_hides_progress() {
        let (d, p) = parse_line(r#"{"type":"data","diff":false,"payload":{"title":"Live","playing":true,"durationMicros":Infinity}}"#).unwrap();
        let mut r = Raw::default();
        r.apply(d, p);
        assert_eq!(r.view().unwrap().duration_ms, None);
        let mut r2 = Raw::default();
        r2.0.insert("title".into(), json!("x"));
        r2.0.insert("durationMicros".into(), json!(1e18));
        assert_eq!(r2.view().unwrap().duration_ms, None);
    }

    #[test]
    fn materially_eq_tolerates_drift_but_not_seek() {
        let a = raw_full().view().unwrap();
        let mut b = a.clone();
        b.ts_ms += 2000;
        b.elapsed_ms += 2100; // ~realtime
        assert!(a.materially_eq(&b));
        b.elapsed_ms += 30_000; // seek
        assert!(!a.materially_eq(&b));
        let mut c = a.clone();
        c.playing = false;
        assert!(!a.materially_eq(&c));
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_line("").is_none());
        assert!(parse_line("not json").is_none());
        assert!(parse_line(r#"{"type":"other","payload":{}}"#).is_none());
    }

    #[test]
    fn artwork_hash_stable_and_data_url() {
        let (h, url) = raw_full().artwork_data_url().unwrap();
        assert_eq!(h, hash_str("AAAA"));
        assert_eq!(url, "data:image/jpeg;base64,AAAA");
    }
}
