//! Download progress in ~/Downloads, inferred from browser temp files:
//! Chrome `*.crdownload`, Safari `*.download` (a bundle with an Info.plist that has real
//! progress), Firefox `*.part`. Only Safari gives a percentage; others show the size so far.

use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

const SUFFIXES: &[&str] = &[".crdownload", ".download", ".part"];

/// `a.zip.crdownload` → `a.zip`. `None` for anything that is not a browser temp file.
pub fn target_name(temp: &str) -> Option<&str> {
    if temp.starts_with('.') {
        return None;
    }
    SUFFIXES.iter().find_map(|s| temp.strip_suffix(s)).filter(|n| !n.is_empty())
}

/// Temp files present in a directory listing.
pub fn temp_set<'a>(names: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    names.into_iter().filter(|n| target_name(n).is_some()).map(str::to_string).collect()
}

fn modified(p: &Path) -> Option<std::time::SystemTime> {
    let m = std::fs::metadata(p).ok()?;
    let own = m.modified().ok();
    if !m.is_dir() {
        return own;
    }
    // Safari bundle: the partial file inside is what changes.
    std::fs::read_dir(p).ok()?.flatten().filter_map(|e| e.metadata().ok()?.modified().ok()).chain(own).max()
}

/// Temp files in `dir` that were written to within `stale`.
pub fn active_temps<'a>(dir: &Path, names: impl IntoIterator<Item = &'a str>, stale: std::time::Duration) -> BTreeSet<String> {
    let now = std::time::SystemTime::now();
    temp_set(names)
        .into_iter()
        .filter(|n| modified(&dir.join(n)).and_then(|t| now.duration_since(t).ok()).is_none_or(|age| age < stale))
        .collect()
}

#[derive(Debug, Default, PartialEq)]
pub struct Diff {
    pub started: Vec<String>,
    /// Final file names whose temp file disappeared and the final file exists.
    pub finished: Vec<String>,
}

/// Compare two listings. `exists(final_name)` tells whether the finished file is there
/// (a temp file that vanished without it was cancelled or renamed, e.g. Chrome's
/// "Unconfirmed 123.crdownload").
pub fn diff(prev: &BTreeSet<String>, now: &BTreeSet<String>, exists: impl Fn(&str) -> bool) -> Diff {
    let mut d = Diff::default();
    for n in now.difference(prev) {
        d.started.push(n.clone());
    }
    for n in prev.difference(now) {
        if let Some(t) = target_name(n).filter(|t| exists(t)) {
            d.finished.push(t.to_string());
        }
    }
    d
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Progress {
    pub name: String,
    pub bytes: u64,
    /// 0..=100, Safari only.
    pub percent: Option<u8>,
}

fn dir_size(p: &Path) -> u64 {
    std::fs::read_dir(p)
        .map(|rd| rd.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum())
        .unwrap_or(0)
}

fn safari_percent(bundle: &Path) -> Option<u8> {
    let v: plist::Value = plist::from_file(bundle.join("Info.plist")).ok()?;
    let d = v.as_dictionary()?;
    let num = |k: &str| d.get(k).and_then(|x| x.as_unsigned_integer().or_else(|| x.as_real().map(|r| r as u64)));
    let (so_far, total) = (num("DownloadEntryProgressBytesSoFar")?, num("DownloadEntryProgressTotalToLoad")?);
    (total > 0).then(|| (so_far.min(total) * 100 / total) as u8)
}

/// Current progress of one temp file in `dir`.
pub fn progress(dir: &Path, temp: &str) -> Progress {
    let p = dir.join(temp);
    let name = target_name(temp).unwrap_or(temp).to_string();
    if p.is_dir() {
        return Progress { name, bytes: dir_size(&p), percent: safari_percent(&p) };
    }
    Progress { name, bytes: std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0), percent: None }
}

/// Names in `dir` (empty on error).
pub fn list(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(v: &[&str]) -> BTreeSet<String> {
        temp_set(v.iter().copied())
    }

    #[test]
    fn names() {
        assert_eq!(target_name("a.zip.crdownload"), Some("a.zip"));
        assert_eq!(target_name("a b.dmg.download"), Some("a b.dmg"));
        assert_eq!(target_name("x.tar.gz.part"), Some("x.tar.gz"));
        assert_eq!(target_name("a.zip"), None);
        assert_eq!(target_name(".crdownload"), None);
        assert_eq!(target_name(".hidden.part"), None);
    }

    #[test]
    fn diff_start_finish_cancel() {
        let prev = set(&[]);
        let now = set(&["a.zip.crdownload", "b.pdf", "c.dmg.part"]);
        let d = diff(&prev, &now, |_| false);
        assert_eq!(d.started, ["a.zip.crdownload", "c.dmg.part"]);
        assert!(d.finished.is_empty());

        // a finished (final file exists), c cancelled (no final file).
        let later = set(&["b.pdf"]);
        let d = diff(&now, &later, |n| n == "a.zip");
        assert!(d.started.is_empty());
        assert_eq!(d.finished, ["a.zip"]);
    }

    #[test]
    fn stale_temps_are_ignored() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.zip.crdownload"), b"x").unwrap();
        let names = ["a.zip.crdownload"];
        assert_eq!(active_temps(d.path(), names, std::time::Duration::from_secs(600)).len(), 1);
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert!(active_temps(d.path(), names, std::time::Duration::from_millis(10)).is_empty());
    }

    #[test]
    fn progress_reads_size_and_safari_plist() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.zip.crdownload"), vec![0u8; 10]).unwrap();
        assert_eq!(progress(d.path(), "a.zip.crdownload"), Progress { name: "a.zip".into(), bytes: 10, percent: None });

        let b = d.path().join("s.dmg.download");
        std::fs::create_dir(&b).unwrap();
        let mut dict = plist::Dictionary::new();
        dict.insert("DownloadEntryProgressBytesSoFar".into(), plist::Value::Integer(25.into()));
        dict.insert("DownloadEntryProgressTotalToLoad".into(), plist::Value::Integer(100.into()));
        plist::Value::Dictionary(dict).to_file_xml(b.join("Info.plist")).unwrap();
        assert_eq!(progress(d.path(), "s.dmg.download").percent, Some(25));
    }
}
