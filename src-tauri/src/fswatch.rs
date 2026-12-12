//! Shared non-recursive directory watcher (FSEvents on macOS via `notify`).
//! Each change sends `()` on the channel; consumers rescan the directory themselves, so
//! bursts of events only need to be coalesced, not interpreted.

use notify::{RecursiveMode, Watcher};
use std::path::Path;
use tokio::sync::mpsc::UnboundedSender;

/// Keep the returned watcher alive for as long as events are wanted; dropping it stops
/// watching (so a watcher owned by a module task stops when the task is aborted).
pub fn watch_dir(dir: &Path, tx: UnboundedSender<()>) -> notify::Result<notify::RecommendedWatcher> {
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if res.is_ok() {
            let _ = tx.send(());
        }
    })?;
    w.watch(dir, RecursiveMode::NonRecursive)?;
    Ok(w)
}
