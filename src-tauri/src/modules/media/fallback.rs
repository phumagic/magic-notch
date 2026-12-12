//! AppleScript fallback (Music / Spotify) used when the adapter fails repeatedly.
//! Needs Automation permission; only touches apps that are already running.

use super::model::{NowPlaying, now_ms};
use std::time::Duration;
use tokio::process::Command;

const SEP: &str = "|||";

/// (bundle id, AppleScript app name, duration is already milliseconds)
const PLAYERS: &[(&str, &str, bool)] = &[("com.apple.Music", "Music", false), ("com.spotify.client", "Spotify", true)];

async fn osascript(script: &str) -> Option<String> {
    let mut c = Command::new("/usr/bin/osascript");
    c.arg("-e").arg(script).kill_on_drop(true);
    let out = tokio::time::timeout(Duration::from_secs(3), c.output()).await.ok()?.ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn query_script(app: &str) -> String {
    format!(
        r#"if application "{app}" is running then
  tell application "{app}"
    if player state is stopped then return ""
    set s to (player state as string)
    return s & "{SEP}" & (name of current track) & "{SEP}" & (artist of current track) & "{SEP}" & (album of current track) & "{SEP}" & (player position as string) & "{SEP}" & (duration of current track as string)
  end tell
end if
return """#
    )
}

/// Parse `state|||title|||artist|||album|||position_s|||duration`. AppleScript may format
/// decimals with a comma depending on locale, so both separators are accepted.
pub fn parse_output(out: &str, bundle: &str, duration_is_ms: bool, now: u64) -> Option<NowPlaying> {
    let p: Vec<&str> = out.split(SEP).collect();
    if p.len() < 6 || p[1].is_empty() {
        return None;
    }
    let num = |s: &str| s.trim().replace(',', ".").parse::<f64>().ok();
    let dur = num(p[5]).map(|d| if duration_is_ms { d } else { d * 1000.0 }).filter(|d| *d > 0.0).map(|d| d as u64);
    let playing = p[0].trim() == "playing";
    Some(NowPlaying {
        title: p[1].into(),
        artist: p[2].into(),
        album: p[3].into(),
        app_bundle: bundle.into(),
        playing,
        elapsed_ms: num(p[4]).map(|s| (s * 1000.0) as u64).unwrap_or(0),
        duration_ms: dur,
        rate: if playing { 1.0 } else { 0.0 },
        ts_ms: now,
        artwork_hash: None,
    })
}

/// Playing player wins over a paused one.
pub async fn poll() -> Option<NowPlaying> {
    let mut best: Option<NowPlaying> = None;
    for (bundle, app, ms) in PLAYERS {
        let Some(out) = osascript(&query_script(app)).await else { continue };
        if let Some(np) = parse_output(&out, bundle, *ms, now_ms()) {
            if np.playing {
                return Some(np);
            }
            best.get_or_insert(np);
        }
    }
    best
}

fn app_for(bundle: &str) -> Option<&'static str> {
    PLAYERS.iter().find(|(b, _, _)| *b == bundle).map(|(_, a, _)| *a)
}

pub async fn control(bundle: &str, action: &str) -> anyhow::Result<()> {
    let app = app_for(bundle).ok_or_else(|| anyhow::anyhow!("no fallback player for {bundle:?}"))?;
    let verb = match action {
        "toggle" => "playpause",
        "next" => "next track",
        "prev" => "previous track",
        _ => anyhow::bail!("bad action {action}"),
    };
    osascript(&format!(r#"tell application "{app}" to {verb}"#)).await.ok_or_else(|| anyhow::anyhow!("osascript failed"))?;
    Ok(())
}

pub async fn seek(bundle: &str, ms: u64) -> anyhow::Result<()> {
    let app = app_for(bundle).ok_or_else(|| anyhow::anyhow!("no fallback player for {bundle:?}"))?;
    let secs = ms as f64 / 1000.0;
    osascript(&format!(r#"tell application "{app}" to set player position to {secs:.1}"#)).await.ok_or_else(|| anyhow::anyhow!("osascript failed"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_music_output() {
        let np = parse_output("playing|||T|||A|||Al|||12,5|||240.0", "com.apple.Music", false, 7).unwrap();
        assert_eq!((np.elapsed_ms, np.duration_ms, np.playing, np.ts_ms), (12_500, Some(240_000), true, 7));
    }

    #[test]
    fn parses_spotify_ms_duration_and_paused() {
        let np = parse_output("paused|||T|||A|||Al|||3.0|||180000", "com.spotify.client", true, 1).unwrap();
        assert_eq!((np.duration_ms, np.playing, np.rate), (Some(180_000), false, 0.0));
    }

    #[test]
    fn empty_or_short_output_is_none() {
        assert!(parse_output("", "x", false, 0).is_none());
        assert!(parse_output("playing|||", "x", false, 0).is_none());
    }
}
