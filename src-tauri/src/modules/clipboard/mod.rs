//! Module `clipboard`: text/link/image history with search, pin and privacy filters.
//! macOS has no clipboard event, so `NSPasteboard.changeCount` is polled every 500ms.
//! Privacy: concealed/transient pasteboard types and ignored source apps are never stored;
//! clipboard content is never logged; data lives under the app data dir (files 0600).

pub mod pasteboard;
pub mod store;

use super::{Module, ModuleCtx, activity::{ActivityInput, Priority}};
use async_trait::async_trait;
use base64::Engine;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use store::{Item, Kind, NewItem, Store};
use tauri::Manager;

const POLL_MS: u64 = 500;
const MAX_TEXT_BYTES: usize = 1_000_000;
const PREVIEW_CHARS: usize = 300;
const THUMB_PX: u32 = 160;

#[derive(Clone)]
struct Config {
    limit: usize,
    max_image_bytes: usize,
    ignore_apps: Vec<String>,
    peek: bool,
}

impl Config {
    fn from_settings(s: &Value) -> Self {
        let mut ignore_apps: Vec<String> = pasteboard::DEFAULT_IGNORE_APPS.iter().map(|x| x.to_string()).collect();
        if let Some(extra) = s.get("ignoreApps").and_then(Value::as_array) {
            ignore_apps.extend(extra.iter().filter_map(|v| v.as_str().map(str::to_string)));
        }
        Self {
            limit: s.get("limit").and_then(Value::as_u64).unwrap_or(200).clamp(10, 1000) as usize,
            max_image_bytes: (s.get("maxImageMb").and_then(Value::as_u64).unwrap_or(10).clamp(1, 50) as usize) * 1024 * 1024,
            ignore_apps,
            peek: s.get("peek").and_then(Value::as_bool).unwrap_or(false),
        }
    }
}

#[derive(Default)]
struct Inner {
    store: Mutex<Option<Arc<Store>>>,
    last_cc: AtomicIsize,
    /// Store id of what the system clipboard currently holds (0 = unknown / not in history).
    current_id: AtomicI64,
    /// Unix millis until which capturing is paused.
    paused_until: AtomicI64,
}

#[derive(Default)]
pub struct Clipboard {
    inner: Arc<Inner>,
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Returns (png, thumbnail png) or None if too large / undecodable.
fn process_image(is_tiff: bool, raw: Vec<u8>, max: usize) -> Option<(Vec<u8>, Vec<u8>)> {
    if raw.len() > max {
        return None;
    }
    let img = image::load_from_memory(&raw).ok()?;
    let enc = |im: &image::DynamicImage| {
        let mut out = std::io::Cursor::new(Vec::new());
        im.write_to(&mut out, image::ImageFormat::Png).ok().map(|_| out.into_inner())
    };
    let png = if is_tiff { enc(&img)? } else { raw };
    let thumb = enc(&img.thumbnail(THUMB_PX, THUMB_PX))?;
    Some((png, thumb))
}

fn capture(inner: &Inner, ctx: &ModuleCtx, cfg: &Config, store: &Store) {
    if now_ms() < inner.paused_until.load(Ordering::Relaxed) {
        return;
    }
    let snap = pasteboard::read(|types, src| !pasteboard::should_skip(types, src, &cfg.ignore_apps), true);
    let Some(snap) = snap else { return };
    let new = if let Some(t) = snap.text {
        if t.trim().is_empty() || t.len() > MAX_TEXT_BYTES {
            return;
        }
        NewItem { kind: pasteboard::classify_text(&t), text: Some(t), image: None, thumb: None, source_app: snap.source_app }
    } else if let Some((is_tiff, raw)) = snap.image {
        let Some((png, thumb)) = process_image(is_tiff, raw, cfg.max_image_bytes) else { return };
        NewItem { kind: Kind::Image, text: None, image: Some(png), thumb: Some(thumb), source_app: snap.source_app }
    } else {
        return;
    };
    if let Ok(id) = store.insert(new, cfg.limit) {
        inner.current_id.store(id, Ordering::Relaxed);
        ctx.emit(json!({ "type": "changed" }));
        if cfg.peek {
            ctx.push_activity(ActivityInput {
                key: "copied".into(),
                priority: Priority::Normal,
                ttl_ms: Some(2500),
                peek: true,
                compact: json!({ "copied": true }),
            });
        }
    }
}

fn item_json(it: &Item) -> Value {
    let (text, truncated) = match &it.text {
        Some(t) if t.chars().count() > PREVIEW_CHARS => (Some(t.chars().take(PREVIEW_CHARS).collect::<String>()), true),
        other => (other.clone(), false),
    };
    json!({
        "id": it.id, "kind": it.kind, "text": text, "truncated": truncated,
        "hasImage": it.image_path.is_some(), "sourceApp": it.source_app,
        "pinned": it.pinned, "createdAt": it.created_at,
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Args {
    query: Option<String>,
    kind: Option<String>,
    id: i64,
    pinned: bool,
    minutes: u64,
    all: bool,
}

impl Clipboard {
    /// If the item the system clipboard currently holds was just deleted from history, empty the
    /// clipboard too, otherwise Cmd+V would still paste it.
    fn wipe_clipboard_if_deleted(&self, store: &Store) {
        let id = self.inner.current_id.load(Ordering::Relaxed);
        if id != 0 && store.get(id).ok().flatten().is_none() {
            self.inner.last_cc.store(pasteboard::clear(), Ordering::Relaxed);
            self.inner.current_id.store(0, Ordering::Relaxed);
        }
    }

    fn store(&self) -> anyhow::Result<Arc<Store>> {
        self.inner.store.lock().unwrap().clone().ok_or_else(|| anyhow::anyhow!("clipboard store not ready"))
    }
}

#[async_trait]
impl Module for Clipboard {
    fn id(&self) -> &'static str {
        "clipboard"
    }
    fn label(&self) -> &'static str {
        "Clipboard"
    }
    fn default_enabled(&self) -> bool {
        false
    }

    async fn start(&self, ctx: ModuleCtx) -> anyhow::Result<()> {
        let dir: PathBuf = ctx.app.path().app_data_dir()?.join("clipboard");
        let store = Arc::new(Store::open(&dir)?);
        *self.inner.store.lock().unwrap() = Some(store.clone());
        let cfg = Config::from_settings(&ctx.settings);
        let inner = self.inner.clone();
        // Existing clipboard content at startup is not captured.
        inner.last_cc.store(pasteboard::change_count(), Ordering::Relaxed);
        let c = ctx.clone();
        ctx.spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(POLL_MS)).await;
                let cc = pasteboard::change_count();
                if cc != inner.last_cc.swap(cc, Ordering::Relaxed) {
                    inner.current_id.store(0, Ordering::Relaxed);
                    capture(&inner, &c, &cfg, &store);
                }
            }
        });
        Ok(())
    }

    async fn stop(&self) {
        *self.inner.store.lock().unwrap() = None;
    }

    async fn command(&self, name: &str, args: Value) -> anyhow::Result<Value> {
        let a: Args = serde_json::from_value(args).unwrap_or_default();
        let store = self.store()?;
        match name {
            "list" => {
                let kind = a.kind.as_deref().map(|k| match k {
                    "link" => Kind::Link,
                    "image" => Kind::Image,
                    _ => Kind::Text,
                });
                let items = store.list(a.query.as_deref(), kind, 500)?;
                Ok(json!(items.iter().map(item_json).collect::<Vec<_>>()))
            }
            "copy" => {
                let it = store.get(a.id)?.ok_or_else(|| anyhow::anyhow!("item not found"))?;
                let cc = match (&it.text, &it.image_path) {
                    (Some(t), _) => pasteboard::write_text(t),
                    (None, Some(p)) => pasteboard::write_png(&std::fs::read(p)?),
                    _ => anyhow::bail!("empty item"),
                };
                // Our own write must not be re-captured; just move it to the top.
                self.inner.last_cc.store(cc, Ordering::Relaxed);
                self.inner.current_id.store(it.id, Ordering::Relaxed);
                store.touch(it.id)?;
                Ok(json!(true))
            }
            "pin" => {
                store.set_pinned(a.id, a.pinned)?;
                Ok(json!(true))
            }
            "delete" => {
                store.delete(a.id)?;
                self.wipe_clipboard_if_deleted(&store);
                Ok(json!(true))
            }
            "clear" => {
                let n = if a.all { store.clear_all()?; 0 } else { store.clear_unpinned()? };
                self.wipe_clipboard_if_deleted(&store);
                Ok(json!(n))
            }
            "thumb" => {
                let it = store.get(a.id)?.ok_or_else(|| anyhow::anyhow!("item not found"))?;
                let path = it.thumb_path.or(it.image_path).ok_or_else(|| anyhow::anyhow!("no image"))?;
                let b64 = base64::engine::general_purpose::STANDARD.encode(std::fs::read(path)?);
                Ok(json!(format!("data:image/png;base64,{b64}")))
            }
            "pause" => {
                let until = if a.minutes == 0 { 0 } else { now_ms() + (a.minutes as i64) * 60_000 };
                self.inner.paused_until.store(until, Ordering::Relaxed);
                Ok(json!({ "pausedUntil": until }))
            }
            "status" => Ok(json!({ "pausedUntil": self.inner.paused_until.load(Ordering::Relaxed) })),
            _ => anyhow::bail!("unknown command: {name}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_defaults_and_clamps() {
        let c = Config::from_settings(&Value::Null);
        assert_eq!(c.limit, 200);
        assert_eq!(c.max_image_bytes, 10 * 1024 * 1024);
        assert!(c.ignore_apps.iter().any(|a| a == "com.apple.keychainaccess"));
        let c = Config::from_settings(&json!({ "limit": 1, "ignoreApps": ["x.y"] }));
        assert_eq!(c.limit, 10);
        assert!(c.ignore_apps.iter().any(|a| a == "x.y"));
    }

    #[test]
    fn image_over_limit_rejected() {
        assert!(process_image(false, vec![0; 100], 10).is_none());
        assert!(process_image(false, vec![0; 5], 10).is_none()); // not an image
    }

    #[test]
    fn png_roundtrip_makes_thumbnail() {
        let img = image::DynamicImage::new_rgba8(400, 300);
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
        let (png, thumb) = process_image(false, buf.into_inner(), 10_000_000).unwrap();
        let t = image::load_from_memory(&thumb).unwrap();
        assert!(t.width() <= THUMB_PX && !png.is_empty());
    }
}
