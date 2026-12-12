//! Removal of the http hooks the old Dev module installed in Claude Code's `settings.json`.
//!
//! The Dev module is gone, but users who installed its hooks would otherwise keep a dead
//! URL in their settings. This file only *removes*; it never adds anything.
//!
//! Rules: parse with key order preserved; refuse (never overwrite) on invalid JSON or
//! unexpected shapes; touch only entries whose url contains `/claude/hook`; back up before
//! writing; write atomically (temp file in the same dir + rename), following symlinks.
//! The path is injectable so tests never touch the real `~/.claude/settings.json`.

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const MARKER: &str = "/claude/hook";

pub fn default_settings_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".claude").join("settings.json"))
}

/// The old installer always wrote `http://127.0.0.1:<port>/claude/hook`; the port may have
/// been edited, so match loopback + marker rather than the exact url.
fn is_ours(h: &Value) -> bool {
    h.get("url").and_then(Value::as_str).is_some_and(|u| {
        (u.starts_with("http://127.0.0.1:") || u.starts_with("http://localhost:")) && u.contains(MARKER)
    })
}

/// Read settings; missing file = empty object. Invalid JSON / non-object root = error.
fn read(path: &Path) -> Result<Map<String, Value>> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(e).with_context(|| format!("cannot read {}", path.display())),
    };
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(m)) => Ok(m),
        Ok(_) => bail!("{} is not a JSON object; refusing to modify it", path.display()),
        Err(e) => bail!("{} is not valid JSON ({e}); refusing to modify it", path.display()),
    }
}

/// Remove our hooks from one event array. Returns how many entries were removed.
fn strip_ours(groups: &mut Vec<Value>) -> usize {
    let mut removed = 0;
    groups.retain_mut(|g| {
        let Some(hs) = g.get_mut("hooks").and_then(Value::as_array_mut) else { return true };
        let before = hs.len();
        hs.retain(|h| !is_ours(h));
        let n = before - hs.len();
        removed += n;
        // Drop a group only if it became empty because we emptied it.
        !(n > 0 && hs.is_empty())
    });
    removed
}

fn unix_ts() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Atomic write: temp file in the same directory, fsync, rename. Follows symlinks so a
/// dotfiles-managed settings.json stays a link.
fn write_atomic(path: &Path, root: &Map<String, Value>) -> Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = target.parent().context("settings path has no parent")?;
    let tmp = dir.join(format!(".settings.json.island-tmp-{}", std::process::id()));
    let mut text = serde_json::to_string_pretty(root)?;
    text.push('\n');
    {
        use std::io::Write;
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
        let mut f = opts.open(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    if let Ok(meta) = fs::metadata(&target) {
        let _ = fs::set_permissions(&tmp, meta.permissions());
    }
    if let Err(e) = fs::rename(&tmp, &target) {
        let _ = fs::remove_file(&tmp);
        return Err(e).context("cannot replace settings.json");
    }
    Ok(())
}

fn backup(path: &Path) -> Result<PathBuf> {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "settings.json".into());
    let ts = unix_ts();
    let mut b = path.with_file_name(format!("{name}.island-backup-{ts}"));
    let mut n = 1;
    while b.exists() {
        b = path.with_file_name(format!("{name}.island-backup-{ts}-{n}"));
        n += 1;
    }
    fs::copy(path, &b).with_context(|| format!("cannot back up to {}", b.display()))?;
    Ok(b)
}

/// Remove only our entries. Returns number of hook entries removed. No write (and no
/// backup) when nothing of ours is there.
pub fn uninstall(path: &Path) -> Result<usize> {
    if !path.exists() {
        return Ok(0);
    }
    let mut root = read(path)?;
    let mut removed = 0;
    if let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) {
        for arr in hooks.values_mut() {
            if let Some(groups) = arr.as_array_mut() {
                let n = strip_ours(groups);
                removed += n;
                // Mark events we emptied so only those keys are dropped below.
                if n > 0 && groups.is_empty() {
                    *arr = Value::Null;
                }
            }
        }
        hooks.retain(|_, v| !v.is_null());
    }
    if removed == 0 {
        return Ok(0);
    }
    if root.get("hooks").and_then(Value::as_object).is_some_and(|h| h.is_empty()) {
        root.remove("hooks");
    }
    backup(path)?;
    write_atomic(path, &root)?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    const URL: &str = "http://127.0.0.1:47821/claude/hook";

    fn read_json(p: &Path) -> Value {
        serde_json::from_str(&fs::read_to_string(p).unwrap()).unwrap()
    }

    fn ours() -> Value {
        json!({ "type": "http", "url": URL, "headers": { "X-Island-Token": "t" }, "timeout": 2 })
    }

    fn user_settings() -> Value {
        json!({
            "model": "opus",
            "permissions": { "allow": ["Bash(ls)"] },
            "hooks": {
                "PreToolUse": [ { "matcher": "Bash", "hooks": [ { "type": "command", "command": "echo hi" } ] } ],
                "Stop": [ { "hooks": [ { "type": "http", "url": "http://example.com/other" } ] } ],
                "PostToolUse": [ { "hooks": [ { "type": "command", "command": "fmt" } ] } ]
            },
            "zzz": 1
        })
    }

    /// `user_settings` with our hook appended the way the old installer did it.
    fn with_ours() -> Value {
        let mut v = user_settings();
        for ev in ["PreToolUse", "Stop", "Notification"] {
            let arr = v["hooks"].as_object_mut().unwrap().entry(ev).or_insert(json!([]));
            arr.as_array_mut().unwrap().push(json!({ "hooks": [ours()] }));
        }
        v
    }

    fn backups(dir: &Path) -> usize {
        fs::read_dir(dir).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains("island-backup")).count()
    }

    #[test]
    fn removes_only_ours_and_restores_original() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        fs::write(&p, serde_json::to_string_pretty(&with_ours()).unwrap()).unwrap();
        assert_eq!(uninstall(&p).unwrap(), 3);
        let now = read_json(&p);
        assert_eq!(now, user_settings());
        let keys: Vec<_> = now.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["model", "permissions", "hooks", "zzz"], "key order preserved");
        assert_eq!(backups(d.path()), 1);
    }

    #[test]
    fn ours_inside_shared_group_keeps_the_group() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        let v = json!({ "hooks": { "Stop": [ { "hooks": [ { "type": "command", "command": "x" }, ours() ] } ] } });
        fs::write(&p, v.to_string()).unwrap();
        assert_eq!(uninstall(&p).unwrap(), 1);
        assert_eq!(read_json(&p), json!({ "hooks": { "Stop": [ { "hooks": [ { "type": "command", "command": "x" } ] } ] } }));
    }

    #[test]
    fn only_ours_drops_hooks_key() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        fs::write(&p, json!({ "a": 1, "hooks": { "Stop": [ { "hooks": [ours()] } ] } }).to_string()).unwrap();
        assert_eq!(uninstall(&p).unwrap(), 1);
        assert_eq!(read_json(&p), json!({ "a": 1 }));
    }

    #[test]
    fn foreign_empty_event_array_is_left_alone() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        fs::write(&p, json!({ "hooks": { "Empty": [], "Stop": [ { "hooks": [ours()] } ] } }).to_string()).unwrap();
        assert_eq!(uninstall(&p).unwrap(), 1);
        assert_eq!(read_json(&p), json!({ "hooks": { "Empty": [] } }));
    }

    #[test]
    fn nothing_ours_means_no_write_and_no_backup() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        let body = serde_json::to_string(&user_settings()).unwrap();
        fs::write(&p, &body).unwrap();
        assert_eq!(uninstall(&p).unwrap(), 0);
        assert_eq!(fs::read_to_string(&p).unwrap(), body);
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1);
    }

    #[test]
    fn foreign_claude_hook_url_is_kept() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        let body = json!({ "hooks": { "Stop": [ { "hooks": [ { "type": "http", "url": "https://example.com/claude/hook" } ] } ] } }).to_string();
        fs::write(&p, &body).unwrap();
        assert_eq!(uninstall(&p).unwrap(), 0);
        assert_eq!(fs::read_to_string(&p).unwrap(), body);
    }

    #[test]
    fn missing_file_is_noop() {
        let d = tempdir().unwrap();
        let p = d.path().join("nope.json");
        assert_eq!(uninstall(&p).unwrap(), 0);
        assert!(!p.exists());
    }

    #[test]
    fn refuses_invalid_json_without_touching_file() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        for body in ["{ not json,", "[1]"] {
            fs::write(&p, body).unwrap();
            assert!(uninstall(&p).is_err(), "{body}");
            assert_eq!(fs::read_to_string(&p).unwrap(), body);
            assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1, "no backup/tmp left behind");
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlink_stays_a_symlink() {
        let d = tempdir().unwrap();
        let real = d.path().join("dotfiles-settings.json");
        let link = d.path().join("settings.json");
        fs::write(&real, with_ours().to_string()).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(uninstall(&link).unwrap(), 3);
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(read_json(&real), user_settings());
    }
}
