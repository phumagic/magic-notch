//! Safe install/uninstall of our http hooks in Claude Code's `settings.json`.
//!
//! Rules: parse with key order preserved; refuse (never overwrite) on invalid JSON or
//! unexpected shapes; touch only entries whose url contains `/claude/hook`; back up before
//! writing; write atomically (temp file in the same dir + rename). The path is injectable so
//! tests never touch the real `~/.claude/settings.json`.

use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// Events we subscribe to. PostToolUse is skipped on purpose (very chatty; PreToolUse
/// already tells us the session is running).
pub const EVENTS: &[&str] = &[
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "Notification",
    "SubagentStart",
    "Stop",
    "StopFailure",
    "SessionEnd",
];
pub const MARKER: &str = "/claude/hook";
const TOKEN_HEADER: &str = "X-Island-Token";

pub fn default_settings_path() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|h| PathBuf::from(h).join(".claude").join("settings.json"))
}

pub fn hook_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}{MARKER}")
}

fn our_entry(url: &str, token: &str) -> Value {
    json!({ "type": "http", "url": url, "headers": { TOKEN_HEADER: token }, "timeout": 2 })
}

fn is_ours(h: &Value) -> bool {
    h.get("url").and_then(Value::as_str).is_some_and(|u| u.contains(MARKER))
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

fn hooks_obj(root: &mut Map<String, Value>) -> Result<&mut Map<String, Value>> {
    let v = root.entry("hooks").or_insert_with(|| Value::Object(Map::new()));
    v.as_object_mut().context("settings.json: \"hooks\" is not an object; refusing to modify it")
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

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Plan {
    pub added: Vec<String>,
    pub updated: Vec<String>,
    pub unchanged: Vec<String>,
}

impl Plan {
    pub fn changes(&self) -> bool {
        !self.added.is_empty() || !self.updated.is_empty()
    }
}

/// Compute the new settings object (pure; no writes).
fn merged(path: &Path, url: &str, token: &str) -> Result<(Map<String, Value>, Plan)> {
    let mut root = read(path)?;
    let hooks = hooks_obj(&mut root)?;
    let desired = our_entry(url, token);
    let mut plan = Plan::default();
    for ev in EVENTS {
        let arr = hooks.entry(*ev).or_insert_with(|| Value::Array(vec![]));
        let groups = arr.as_array_mut().with_context(|| format!("settings.json: hooks.{ev} is not an array; refusing to modify it"))?;
        let ours: Vec<&Value> = groups.iter().filter_map(|g| g.get("hooks")?.as_array()).flatten().filter(|h| is_ours(h)).collect();
        if ours.len() == 1 && *ours[0] == desired {
            plan.unchanged.push(ev.to_string());
            continue;
        }
        let had = strip_ours(groups) > 0;
        groups.push(json!({ "hooks": [desired.clone()] }));
        if had { plan.updated.push(ev.to_string()) } else { plan.added.push(ev.to_string()) }
    }
    Ok((root, plan))
}

/// Human-readable diff for the confirm dialog. The token is never shown.
pub fn preview(path: &Path, url: &str, token: &str) -> Result<Value> {
    let (_, plan) = merged(path, url, token)?;
    let mut lines = Vec::new();
    for ev in &plan.added {
        lines.push(format!("+ {ev}: POST {url} (header {TOKEN_HEADER}, timeout 2s)"));
    }
    for ev in &plan.updated {
        lines.push(format!("~ {ev}: cập nhật mục hook của Island sang {url}"));
    }
    Ok(json!({ "path": path.display().to_string(), "exists": path.exists(), "lines": lines, "plan": plan }))
}

fn unix_ts() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Atomic write: temp file in the same directory, fsync, rename. Follows symlinks so a
/// dotfiles-managed settings.json stays a link.
fn write_atomic(path: &Path, root: &Map<String, Value>) -> Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = target.parent().context("settings path has no parent")?;
    fs::create_dir_all(dir)?;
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

fn backup(path: &Path) -> Result<Option<PathBuf>> {
    if !path.exists() {
        return Ok(None);
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "settings.json".into());
    let mut b = path.with_file_name(format!("{name}.island-backup-{}", unix_ts()));
    let mut n = 1;
    while b.exists() {
        b = path.with_file_name(format!("{name}.island-backup-{}-{n}", unix_ts()));
        n += 1;
    }
    fs::copy(path, &b).with_context(|| format!("cannot back up to {}", b.display()))?;
    Ok(Some(b))
}

#[derive(Debug, Serialize)]
pub struct InstallResult {
    pub backup: Option<String>,
    pub plan: Plan,
}

/// Install (or refresh) our hooks. `confirm` must be true (explicit user consent).
pub fn install(path: &Path, url: &str, token: &str, confirm: bool) -> Result<InstallResult> {
    if !confirm {
        bail!("hooks_install requires confirm=true");
    }
    let (root, plan) = merged(path, url, token)?;
    if !plan.changes() {
        return Ok(InstallResult { backup: None, plan });
    }
    let b = backup(path)?;
    write_atomic(path, &root)?;
    Ok(InstallResult { backup: b.map(|p| p.display().to_string()), plan })
}

/// Remove only our entries. Returns number of hook entries removed.
pub fn uninstall(path: &Path) -> Result<usize> {
    let mut root = read(path)?;
    if !path.exists() {
        return Ok(0);
    }
    let mut removed = 0;
    if let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) {
        for (_, arr) in hooks.iter_mut() {
            if let Some(groups) = arr.as_array_mut() {
                removed += strip_ours(groups);
            }
        }
        hooks.retain(|_, v| !v.as_array().is_some_and(|a| a.is_empty()));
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

#[derive(Debug, Serialize, PartialEq)]
pub struct Status {
    pub path: String,
    pub installed_events: Vec<String>,
    pub missing_events: Vec<String>,
    pub installed_port: Option<u16>,
    /// Installed but url/token differ from the current ones (port changed, token regenerated).
    pub stale: bool,
    pub error: Option<String>,
}

pub fn status(path: &Path, url: &str, token: &str) -> Status {
    let mut st = Status {
        path: path.display().to_string(),
        installed_events: vec![],
        missing_events: vec![],
        installed_port: None,
        stale: false,
        error: None,
    };
    let root = match read(path) {
        Ok(r) => r,
        Err(e) => {
            st.error = Some(format!("{e:#}"));
            return st;
        }
    };
    let desired = our_entry(url, token);
    let hooks = root.get("hooks").and_then(Value::as_object);
    for ev in EVENTS {
        let found: Vec<&Value> = hooks
            .and_then(|h| h.get(*ev))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|g| g.get("hooks").and_then(Value::as_array))
            .flatten()
            .filter(|h| is_ours(h))
            .collect();
        match found.first() {
            Some(h) => {
                st.installed_events.push(ev.to_string());
                if **h != desired {
                    st.stale = true;
                }
                if st.installed_port.is_none() {
                    st.installed_port = h.get("url").and_then(Value::as_str).and_then(|u| u.rsplit_once(':')).and_then(|(_, r)| r.split('/').next()).and_then(|p| p.parse().ok());
                }
            }
            None => st.missing_events.push(ev.to_string()),
        }
    }
    st
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const URL: &str = "http://127.0.0.1:47821/claude/hook";

    fn read_json(p: &Path) -> Value {
        serde_json::from_str(&fs::read_to_string(p).unwrap()).unwrap()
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

    #[test]
    fn install_creates_missing_file_and_uninstall_removes_it_cleanly() {
        let d = tempdir().unwrap();
        let p = d.path().join(".claude").join("settings.json");
        let r = install(&p, URL, "tok", true).unwrap();
        assert!(r.backup.is_none());
        assert_eq!(r.plan.added.len(), EVENTS.len());
        assert_eq!(uninstall(&p).unwrap(), EVENTS.len());
        assert_eq!(read_json(&p), json!({}));
    }

    #[test]
    fn requires_confirm() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        assert!(install(&p, URL, "tok", false).is_err());
        assert!(!p.exists());
    }

    #[test]
    fn install_is_idempotent() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        fs::write(&p, serde_json::to_string(&user_settings()).unwrap()).unwrap();
        install(&p, URL, "tok", true).unwrap();
        let first = fs::read_to_string(&p).unwrap();
        let r2 = install(&p, URL, "tok", true).unwrap();
        assert!(!r2.plan.changes());
        assert!(r2.backup.is_none());
        assert_eq!(fs::read_to_string(&p).unwrap(), first);
    }

    #[test]
    fn preserves_foreign_keys_and_hooks_and_uninstall_restores() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        let orig = user_settings();
        fs::write(&p, serde_json::to_string_pretty(&orig).unwrap()).unwrap();
        let r = install(&p, URL, "tok", true).unwrap();
        let b = r.backup.expect("backup of existing file");
        assert!(b.contains("settings.json.island-backup-"));
        assert_eq!(read_json(Path::new(&b)), orig);

        let now = read_json(&p);
        assert_eq!(now["model"], "opus");
        assert_eq!(now["zzz"], 1);
        // Foreign groups for the same events are still there, ours appended.
        assert_eq!(now["hooks"]["PreToolUse"][0]["hooks"][0]["command"], "echo hi");
        assert_eq!(now["hooks"]["PreToolUse"].as_array().unwrap().len(), 2);
        assert_eq!(now["hooks"]["Stop"][0]["hooks"][0]["url"], "http://example.com/other");
        assert_eq!(now["hooks"]["PostToolUse"], orig["hooks"]["PostToolUse"]);
        // Key order preserved.
        let keys: Vec<_> = now.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["model", "permissions", "hooks", "zzz"]);

        uninstall(&p).unwrap();
        assert_eq!(read_json(&p), orig);
    }

    #[test]
    fn reinstall_with_new_port_updates_in_place() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        install(&p, URL, "tok", true).unwrap();
        let r = install(&p, "http://127.0.0.1:47822/claude/hook", "tok2", true).unwrap();
        assert_eq!(r.plan.updated.len(), EVENTS.len());
        let now = read_json(&p);
        assert_eq!(now["hooks"]["Stop"].as_array().unwrap().len(), 1);
        assert_eq!(now["hooks"]["Stop"][0]["hooks"][0]["headers"]["X-Island-Token"], "tok2");
    }

    #[test]
    fn refuses_invalid_json_without_touching_file() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        fs::write(&p, "{ not json,").unwrap();
        assert!(install(&p, URL, "t", true).is_err());
        assert!(uninstall(&p).is_err());
        assert!(preview(&p, URL, "t").is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "{ not json,");
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1, "no backup/tmp left behind");
    }

    #[test]
    fn refuses_unexpected_shapes() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        for body in [r#"[1]"#, r#"{"hooks": 3}"#, r#"{"hooks": {"Stop": {}}}"#] {
            fs::write(&p, body).unwrap();
            assert!(install(&p, URL, "t", true).is_err(), "{body}");
            assert_eq!(fs::read_to_string(&p).unwrap(), body);
        }
    }

    #[test]
    fn uninstall_missing_file_is_noop() {
        let d = tempdir().unwrap();
        let p = d.path().join("nope.json");
        assert_eq!(uninstall(&p).unwrap(), 0);
        assert!(!p.exists());
    }

    #[test]
    fn preview_hides_token_and_does_not_write() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        let v = preview(&p, URL, "supersecret").unwrap();
        assert!(!v.to_string().contains("supersecret"));
        assert_eq!(v["lines"].as_array().unwrap().len(), EVENTS.len());
        assert!(!p.exists());
    }

    #[test]
    fn status_reports_install_state() {
        let d = tempdir().unwrap();
        let p = d.path().join("settings.json");
        let s = status(&p, URL, "t");
        assert!(s.installed_events.is_empty() && !s.stale);
        install(&p, URL, "t", true).unwrap();
        let s = status(&p, URL, "t");
        assert_eq!(s.installed_events.len(), EVENTS.len());
        assert_eq!(s.installed_port, Some(47821));
        assert!(!s.stale);
        assert!(status(&p, URL, "other-token").stale);
    }
}
