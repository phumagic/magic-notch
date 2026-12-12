//! `git -C <cwd> status --porcelain=v2 --branch` parsing.

use serde::Serialize;
use std::time::Duration;
use tokio::process::Command;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct GitInfo {
    pub branch: String,
    pub ahead: u32,
    pub behind: u32,
    /// Tracked files with staged or unstaged changes (incl. conflicts).
    pub changed: u32,
    pub untracked: u32,
}

pub fn parse_status(out: &str) -> GitInfo {
    let mut g = GitInfo::default();
    let mut oid = String::new();
    for line in out.lines() {
        if let Some(h) = line.strip_prefix("# branch.head ") {
            g.branch = h.to_string();
        } else if let Some(o) = line.strip_prefix("# branch.oid ") {
            oid = o.chars().take(7).collect();
        } else if let Some(ab) = line.strip_prefix("# branch.ab ") {
            for part in ab.split_whitespace() {
                if let Some(n) = part.strip_prefix('+') {
                    g.ahead = n.parse().unwrap_or(0);
                } else if let Some(n) = part.strip_prefix('-') {
                    g.behind = n.parse().unwrap_or(0);
                }
            }
        } else if line.starts_with("1 ") || line.starts_with("2 ") || line.starts_with("u ") {
            g.changed += 1;
        } else if line.starts_with("? ") {
            g.untracked += 1;
        }
    }
    if g.branch == "(detached)" && !oid.is_empty() {
        g.branch = format!("@{oid}");
    }
    g
}

/// `None` when `cwd` is not a git work tree, git is missing, or it takes > 3s.
pub async fn status(cwd: &str) -> Option<GitInfo> {
    let fut = Command::new("git")
        .args(["-c", "core.fsmonitor=false", "-C", cwd, "status", "--porcelain=v2", "--branch"])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(Duration::from_secs(3), fut).await.ok()?.ok()?;
    if !out.status.success() {
        return None;
    }
    Some(parse_status(&String::from_utf8_lossy(&out.stdout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_branch_and_counts() {
        let out = "# branch.oid abcdef1234\n# branch.head main\n# branch.upstream origin/main\n# branch.ab +2 -1\n1 .M N... 100644 100644 100644 a b src/a.rs\n2 R. N... 100644 100644 100644 a b R100 x\ty\nu UU N... 1 2 3 4 a b c f\n? new.txt\n? other.txt\n";
        let g = parse_status(out);
        assert_eq!(g, GitInfo { branch: "main".into(), ahead: 2, behind: 1, changed: 3, untracked: 2 });
    }

    #[test]
    fn detached_and_no_upstream() {
        let g = parse_status("# branch.oid 1234567890\n# branch.head (detached)\n");
        assert_eq!(g.branch, "@1234567");
        assert_eq!((g.ahead, g.behind), (0, 0));
    }
}
