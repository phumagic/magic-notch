//! Module `media`: now playing via mediaremote-adapter (perl), AppleScript fallback.
//! Emits `module://media` = `{ now: NowPlaying | null, fallback: bool }` (no artwork bytes;
//! the UI fetches artwork by `artwork_hash` through the `artwork` command).

// Non-macOS builds have no backend yet (phase 3), so the macOS-only plumbing is unused there.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

mod adapter;
mod fallback;
mod model;

use super::{Module, ModuleCtx, Permission, activity::{ActivityInput, Priority}};
use adapter::Paths;
use async_trait::async_trait;
use model::{NowPlaying, Raw, parse_line};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const ACTIVITY_KEY: &str = "now-playing";
/// Paused activity disappears from the island after this long.
const PAUSED_TTL_MS: u64 = 5 * 60 * 1000;
/// Consecutive adapter failures before switching to AppleScript.
const MAX_FAILURES: u32 = 3;

#[derive(Default)]
struct Inner {
    now: Option<NowPlaying>,
    artwork: Option<(String, String)>,
    fallback: bool,
    paths: Option<Paths>,
    icons: HashMap<String, Option<String>>,
}

#[derive(Clone, Default)]
pub struct Media {
    inner: Arc<Mutex<Inner>>,
}

impl Media {
    pub fn new() -> Self {
        Self::default()
    }

    /// Store the new state; emit + update the activity only when something visible changed.
    fn publish(&self, ctx: &ModuleCtx, now: Option<NowPlaying>, artwork: Option<(String, String)>) {
        let peek_enabled = ctx.settings.get("peek_on_change").and_then(Value::as_bool).unwrap_or(true);
        let (fallback, new_track) = {
            let mut g = self.inner.lock().unwrap();
            let unchanged = match (&g.now, &now) {
                (None, None) => true,
                (Some(a), Some(b)) => a.materially_eq(b),
                _ => false,
            };
            if unchanged {
                return;
            }
            let new_track = match (&g.now, &now) {
                (Some(a), Some(b)) => !a.same_track(b),
                (None, Some(_)) => true,
                _ => false,
            };
            g.now = now.clone();
            g.artwork = artwork;
            (g.fallback, new_track)
        };
        ctx.emit(json!({ "now": now, "fallback": fallback }));
        match now {
            None => ctx.clear_activity(ACTIVITY_KEY),
            Some(n) => ctx.push_activity(ActivityInput {
                key: ACTIVITY_KEY.into(),
                priority: if n.playing { Priority::Normal } else { Priority::Ambient },
                ttl_ms: if n.playing { None } else { Some(PAUSED_TTL_MS) },
                peek: peek_enabled && n.playing && new_track,
                compact: json!({
                    "title": n.title,
                    "artist": n.artist,
                    "artwork_hash": n.artwork_hash,
                    "playing": n.playing,
                }),
            }),
        }
    }

    async fn supervise(self, ctx: ModuleCtx) {
        let paths = Paths::resolve(&ctx.app);
        self.inner.lock().unwrap().paths = paths.clone();
        let mut failures = 0;
        match &paths {
            Some(p) if p.self_test().await => {}
            _ => failures = MAX_FAILURES,
        }
        let mut backoff = Duration::from_secs(1);
        loop {
            let Some(p) = paths.as_ref().filter(|_| failures < MAX_FAILURES) else {
                eprintln!("[module:media] adapter unavailable, using AppleScript fallback");
                return self.fallback_loop(&ctx).await;
            };
            let mut raw = Raw::default();
            let res = p
                .run_stream(|line| {
                    if let Some((diff, payload)) = parse_line(line) {
                        raw.apply(diff, payload);
                        self.publish(&ctx, raw.view(), raw.artwork_data_url());
                    }
                })
                .await;
            match res {
                Ok(true) => {
                    failures = 0;
                    backoff = Duration::from_secs(1);
                }
                Ok(false) => failures += 1,
                Err(e) => {
                    failures += 1;
                    eprintln!("[module:media] adapter error: {e:#}");
                }
            }
            tokio::time::sleep(backoff).await;
            backoff = adapter::next_backoff(backoff);
        }
    }

    async fn fallback_loop(&self, ctx: &ModuleCtx) {
        self.inner.lock().unwrap().fallback = true;
        loop {
            let np = fallback::poll().await;
            // Force the `fallback` flag out even when the track is unchanged.
            self.publish(ctx, np, None);
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    }

    fn snapshot(&self) -> (Option<NowPlaying>, bool, Option<Paths>) {
        let g = self.inner.lock().unwrap();
        (g.now.clone(), g.fallback, g.paths.clone())
    }

    async fn control(&self, action: &str) -> anyhow::Result<()> {
        let (now, fb, paths) = self.snapshot();
        if fb || paths.is_none() {
            let bundle = now.map(|n| n.app_bundle).unwrap_or_default();
            return fallback::control(&bundle, action).await;
        }
        let id = match action {
            "toggle" => adapter::CMD_TOGGLE,
            "next" => adapter::CMD_NEXT,
            _ => adapter::CMD_PREV,
        };
        paths.unwrap().send(id).await
    }
}

#[async_trait]
impl Module for Media {
    fn id(&self) -> &'static str {
        "media"
    }
    fn label(&self) -> &'static str {
        "Nhạc"
    }
    fn permissions(&self) -> &'static [Permission] {
        // Only requested if the AppleScript fallback kicks in.
        &[Permission::Automation]
    }

    async fn start(&self, ctx: ModuleCtx) -> anyhow::Result<()> {
        *self.inner.lock().unwrap() = Inner::default();
        // TODO(phase 3): SMTC (Windows) / MPRIS (Linux) backends.
        #[cfg(target_os = "macos")]
        {
            let me = self.clone();
            let c = ctx.clone();
            ctx.spawn(async move { me.supervise(c).await });
        }
        #[cfg(not(target_os = "macos"))]
        let _ = ctx;
        Ok(())
    }

    async fn stop(&self) {
        // The adapter child is `kill_on_drop` and its task was aborted by the registry.
        *self.inner.lock().unwrap() = Inner::default();
    }

    async fn command(&self, name: &str, args: Value) -> anyhow::Result<Value> {
        match name {
            "state" => {
                let (now, fallback, _) = self.snapshot();
                Ok(json!({ "now": now, "fallback": fallback }))
            }
            "artwork" => Ok(match &self.inner.lock().unwrap().artwork {
                Some((hash, url)) => json!({ "hash": hash, "url": url }),
                None => Value::Null,
            }),
            "toggle" | "next" | "prev" => {
                self.control(name).await?;
                Ok(Value::Null)
            }
            "seek" => {
                let ms = args.get("ms").and_then(Value::as_f64).filter(|m| *m >= 0.0).ok_or_else(|| anyhow::anyhow!("seek needs {{ms}}"))? as u64;
                let (now, fb, paths) = self.snapshot();
                match paths {
                    Some(p) if !fb => p.seek_ms(ms).await?,
                    _ => fallback::seek(&now.map(|n| n.app_bundle).unwrap_or_default(), ms).await?,
                }
                Ok(Value::Null)
            }
            "app_icon" => {
                let bundle = args.get("bundle").and_then(Value::as_str).unwrap_or_default().to_string();
                if bundle.is_empty() {
                    return Ok(Value::Null);
                }
                if let Some(hit) = self.inner.lock().unwrap().icons.get(&bundle) {
                    return Ok(json!(hit));
                }
                let b = bundle.clone();
                let icon = tokio::task::spawn_blocking(move || app_icon_png_b64(&b)).await?;
                self.inner.lock().unwrap().icons.insert(bundle, icon.clone());
                Ok(json!(icon))
            }
            _ => anyhow::bail!("unknown command: {name}"),
        }
    }
}

/// Source-app icon as a `data:image/png` URL, resized to 64x64 to keep the payload small.
#[cfg(target_os = "macos")]
#[allow(deprecated)] // lockFocus: simplest way to get a small raster
fn app_icon_png_b64(bundle: &str) -> Option<String> {
    use objc2::AllocAnyThread;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSWorkspace};
    use objc2_foundation::{NSDataBase64EncodingOptions, NSDictionary, NSSize, NSString};

    let ws = NSWorkspace::sharedWorkspace();
    let url = ws.URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle))?;
    let path = url.path()?;
    let big: objc2::rc::Retained<NSImage> = ws.iconForFile(&path);
    // Re-render at a small size so the TIFF holds one small representation.
    let small = NSImage::initWithSize(NSImage::alloc(), NSSize::new(64.0, 64.0));
    small.lockFocus();
    big.drawInRect(objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), NSSize::new(64.0, 64.0)));
    small.unlockFocus();
    let tiff = small.TIFFRepresentation()?;
    let rep = NSBitmapImageRep::imageRepWithData(&tiff)?;
    let png = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    let b64 = png.base64EncodedStringWithOptions(NSDataBase64EncodingOptions::empty());
    Some(format!("data:image/png;base64,{b64}"))
}

#[cfg(not(target_os = "macos"))]
fn app_icon_png_b64(_bundle: &str) -> Option<String> {
    None
}
