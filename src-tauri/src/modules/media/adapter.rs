//! mediaremote-adapter: runs `/usr/bin/perl mediaremote-adapter.pl <framework> stream`,
//! reads NDJSON, and sends one-shot commands. Paths are fixed (bundled resources only).

use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tauri::{AppHandle, Manager, path::BaseDirectory};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

const PERL: &str = "/usr/bin/perl";

/// MRMediaRemoteCommand ids.
pub const CMD_TOGGLE: u32 = 2;
pub const CMD_NEXT: u32 = 4;
pub const CMD_PREV: u32 = 5;

#[derive(Clone, Debug)]
pub struct Paths {
    script: PathBuf,
    framework: PathBuf,
    test_client: Option<PathBuf>,
}

impl Paths {
    /// Bundled resource dir first, then the source tree (dev builds).
    pub fn resolve(app: &AppHandle) -> Option<Paths> {
        let candidates = [
            app.path().resolve("resources/mediaremote", BaseDirectory::Resource).ok(),
            Some(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/resources/mediaremote"))),
        ];
        candidates.into_iter().flatten().find_map(|dir| Self::from_dir(dir))
    }

    pub fn from_dir(dir: PathBuf) -> Option<Paths> {
        let script = dir.join("mediaremote-adapter.pl");
        let framework = dir.join("MediaRemoteAdapter.framework");
        if !script.is_file() || !framework.join("MediaRemoteAdapter").exists() {
            return None;
        }
        let tc = dir.join("MediaRemoteAdapterTestClient");
        Some(Paths { script, framework, test_client: tc.is_file().then_some(tc) })
    }

    fn command(&self, rest: &[&str]) -> Command {
        let mut c = Command::new(PERL);
        c.arg(&self.script).arg(&self.framework);
        c.args(rest);
        c.stdin(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true);
        c
    }

    /// `test` returns exit code 0 when the adapter is entitled/functional.
    /// Without a bundled test client we assume it works and let the stream decide.
    pub async fn self_test(&self) -> bool {
        let Some(tc) = &self.test_client else { return true };
        let mut c = Command::new(PERL);
        c.arg(&self.script).arg(&self.framework).arg(tc).arg("test");
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true);
        matches!(tokio::time::timeout(Duration::from_secs(8), c.status()).await, Ok(Ok(s)) if s.success())
    }

    /// Run `stream` until it exits. Each stdout line goes to `on_line`.
    /// Returns whether at least one line was received. The child is killed when this future is dropped.
    pub async fn run_stream(&self, mut on_line: impl FnMut(&str)) -> anyhow::Result<bool> {
        let mut child = self
            .command(&["stream", "--debounce=100", "--micros"])
            .stdout(Stdio::piped())
            .spawn()?;
        let stdout = child.stdout.take().ok_or_else(|| anyhow::anyhow!("no stdout"))?;
        let mut lines = BufReader::new(stdout).lines();
        let mut got = false;
        while let Some(line) = lines.next_line().await? {
            got = true;
            on_line(&line);
        }
        let _ = child.wait().await;
        Ok(got)
    }

    async fn one_shot(&self, rest: &[&str]) -> anyhow::Result<()> {
        let status = tokio::time::timeout(Duration::from_secs(5), self.command(rest).stdout(Stdio::null()).status()).await??;
        anyhow::ensure!(status.success(), "adapter {:?} exited with {status}", rest.first());
        Ok(())
    }

    pub async fn send(&self, command: u32) -> anyhow::Result<()> {
        self.one_shot(&["send", &command.to_string()]).await
    }

    pub async fn seek_ms(&self, ms: u64) -> anyhow::Result<()> {
        self.one_shot(&["seek", &(ms * 1000).to_string()]).await
    }
}

/// Exponential backoff 1s -> 30s.
pub fn next_backoff(cur: Duration) -> Duration {
    (cur * 2).min(Duration::from_secs(30))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_caps_at_30s() {
        let mut d = Duration::from_secs(1);
        let mut seen = vec![];
        for _ in 0..7 {
            seen.push(d.as_secs());
            d = next_backoff(d);
        }
        assert_eq!(seen, vec![1, 2, 4, 8, 16, 30, 30]);
    }

    #[test]
    fn from_dir_missing_is_none() {
        assert!(Paths::from_dir(PathBuf::from("/nonexistent")).is_none());
    }
}
