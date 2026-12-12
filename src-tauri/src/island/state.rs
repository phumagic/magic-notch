//! Island state machine. Pure logic (no Tauri/AppKit) so it can be unit tested.
//! Rust is the source of truth; the frontend only renders `Mode`.

use serde::Serialize;
use std::time::{Duration, Instant};

pub const HOVER_OPEN: Duration = Duration::from_millis(150);
pub const LEAVE_CLOSE: Duration = Duration::from_millis(300);
pub const PEEK_FOR: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Idle,
    Compact,
    Expanded,
    Peek,
}

#[derive(Debug)]
pub struct IslandState {
    expanded: bool,
    has_activity: bool,
    dnd: bool,
    paused: bool,
    /// Mouse has been inside since this instant (None = currently outside).
    inside_since: Option<Instant>,
    outside_since: Option<Instant>,
    /// Mouse entered the island at least once since the island expanded.
    /// Shortcut-opened islands stay open until the mouse enters and leaves.
    armed: bool,
    peek_until: Option<Instant>,
    last: Mode,
}

impl Default for IslandState {
    fn default() -> Self {
        Self {
            expanded: false,
            has_activity: false,
            dnd: false,
            paused: false,
            inside_since: None,
            outside_since: None,
            armed: false,
            peek_until: None,
            last: Mode::Idle,
        }
    }
}

impl IslandState {
    pub fn mode(&self, now: Instant) -> Mode {
        if self.paused {
            return Mode::Idle;
        }
        if self.expanded {
            Mode::Expanded
        } else if self.peek_until.is_some_and(|t| now < t) && !self.dnd {
            Mode::Peek
        } else if self.has_activity {
            Mode::Compact
        } else {
            Mode::Idle
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn set_activity(&mut self, has: bool) {
        self.has_activity = has;
    }

    pub fn set_dnd(&mut self, dnd: bool) {
        self.dnd = dnd;
        if dnd {
            self.peek_until = None;
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if paused {
            self.expanded = false;
        }
    }

    /// A live event wants attention for a few seconds. Ignored under DND.
    pub fn peek(&mut self, now: Instant) {
        if !self.dnd && !self.paused {
            self.peek_until = Some(now + PEEK_FOR);
        }
    }

    pub fn expand(&mut self, now: Instant, by_pointer: bool) {
        if self.paused {
            return;
        }
        self.expanded = true;
        self.peek_until = None;
        self.armed = by_pointer;
        self.outside_since = if by_pointer { None } else { Some(now) };
    }

    pub fn collapse(&mut self) {
        self.expanded = false;
        self.armed = false;
        self.inside_since = None;
        self.outside_since = None;
    }

    pub fn toggle(&mut self, now: Instant) {
        if self.expanded {
            self.collapse();
        } else {
            self.expand(now, false);
        }
    }

    /// Click inside the island opens it immediately.
    pub fn click(&mut self, now: Instant) {
        if !self.expanded {
            self.expand(now, true);
        }
    }

    /// Advance timers with the current pointer position. Returns the new mode if it changed.
    pub fn tick(&mut self, inside: bool, now: Instant) -> Option<Mode> {
        if inside {
            self.outside_since = None;
            let since = *self.inside_since.get_or_insert(now);
            if self.expanded {
                self.armed = true;
            } else if now.duration_since(since) >= HOVER_OPEN && !self.paused {
                self.expand(now, true);
            }
        } else {
            self.inside_since = None;
            if self.expanded {
                let since = *self.outside_since.get_or_insert(now);
                if self.armed && now.duration_since(since) >= LEAVE_CLOSE {
                    self.collapse();
                }
            }
        }
        self.changed(now)
    }

    pub fn changed(&mut self, now: Instant) -> Option<Mode> {
        let m = self.mode(now);
        if m != self.last {
            self.last = m;
            Some(m)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> Instant {
        Instant::now()
    }

    #[test]
    fn hover_expands_after_delay_and_collapses_after_leave() {
        let mut s = IslandState::default();
        let t = t0();
        assert_eq!(s.tick(true, t), None);
        assert_eq!(s.tick(true, t + Duration::from_millis(160)), Some(Mode::Expanded));
        assert_eq!(s.tick(false, t + Duration::from_millis(200)), None);
        assert_eq!(s.tick(false, t + Duration::from_millis(520)), Some(Mode::Idle));
    }

    #[test]
    fn activity_gives_compact() {
        let mut s = IslandState::default();
        s.set_activity(true);
        assert_eq!(s.changed(t0()), Some(Mode::Compact));
    }

    #[test]
    fn shortcut_open_stays_until_pointer_enters_and_leaves() {
        let mut s = IslandState::default();
        let t = t0();
        s.toggle(t);
        assert_eq!(s.changed(t), Some(Mode::Expanded));
        assert_eq!(s.tick(false, t + Duration::from_secs(5)), None);
        assert_eq!(s.tick(true, t + Duration::from_secs(6)), None);
        s.tick(false, t + Duration::from_secs(7));
        assert_eq!(s.tick(false, t + Duration::from_millis(7400)), Some(Mode::Idle));
    }

    #[test]
    fn peek_expires_and_dnd_blocks_it() {
        let mut s = IslandState::default();
        let t = t0();
        s.peek(t);
        assert_eq!(s.mode(t), Mode::Peek);
        assert_eq!(s.mode(t + Duration::from_secs(4)), Mode::Idle);
        s.set_dnd(true);
        s.peek(t);
        assert_eq!(s.mode(t), Mode::Idle);
    }

    #[test]
    fn paused_forces_idle() {
        let mut s = IslandState::default();
        s.set_activity(true);
        s.set_paused(true);
        assert_eq!(s.mode(t0()), Mode::Idle);
    }
}
