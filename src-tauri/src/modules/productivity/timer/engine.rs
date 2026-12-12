//! Pure timer state machine. All times are wall-clock milliseconds passed in by the caller
//! (so it is deterministic in tests and survives machine sleep: deadlines are wall-clock).

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Pomodoro,
    Countdown,
    Stopwatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Work,
    Break,
    LongBreak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Idle,
    Running,
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub work_min: u32,
    pub break_min: u32,
    pub long_break_min: u32,
    pub cycles_before_long: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self { work_min: 25, break_min: 5, long_break_min: 15, cycles_before_long: 4 }
    }
}

/// Emitted by `tick` when a countdown/pomodoro phase ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished {
    pub mode: Mode,
    /// Phase that just finished.
    pub phase: Phase,
}

#[derive(Clone, Debug)]
pub struct Engine {
    pub cfg: Config,
    pub mode: Mode,
    pub phase: Phase,
    pub status: Status,
    /// Total length of the current countdown segment.
    pub total_ms: u64,
    /// Countdown: remaining when idle/paused. Stopwatch: elapsed when idle/paused.
    held_ms: u64,
    /// Countdown: wall-clock deadline. Stopwatch: wall-clock anchor (now - elapsed).
    anchor_ms: u64,
    pub completed_work: u32,
}

const MIN: u64 = 60_000;

impl Engine {
    pub fn new(cfg: Config) -> Self {
        let total = cfg.work_min as u64 * MIN;
        Self {
            cfg,
            mode: Mode::Pomodoro,
            phase: Phase::Work,
            status: Status::Idle,
            total_ms: total,
            held_ms: total,
            anchor_ms: 0,
            completed_work: 0,
        }
    }

    fn phase_ms(&self, phase: Phase) -> u64 {
        let m = match phase {
            Phase::Work => self.cfg.work_min,
            Phase::Break => self.cfg.break_min,
            Phase::LongBreak => self.cfg.long_break_min,
        };
        m.max(1) as u64 * MIN
    }

    fn load_idle(&mut self, total: u64) {
        self.status = Status::Idle;
        self.total_ms = total;
        self.held_ms = total;
    }

    /// Switch mode. `minutes` is only used by Countdown.
    pub fn set_mode(&mut self, mode: Mode, minutes: Option<u32>) {
        self.mode = mode;
        self.phase = Phase::Work;
        self.completed_work = 0;
        match mode {
            Mode::Pomodoro => self.load_idle(self.phase_ms(Phase::Work)),
            Mode::Countdown => self.load_idle(minutes.unwrap_or(10).clamp(1, 600) as u64 * MIN),
            Mode::Stopwatch => {
                self.load_idle(0);
                self.held_ms = 0;
            }
        }
    }

    pub fn start(&mut self, now: u64) {
        if self.status == Status::Running {
            return;
        }
        match self.mode {
            Mode::Stopwatch => self.anchor_ms = now.saturating_sub(self.held_ms),
            _ => self.anchor_ms = now + self.held_ms,
        }
        self.status = Status::Running;
    }

    pub fn pause(&mut self, now: u64) {
        if self.status != Status::Running {
            return;
        }
        self.held_ms = self.value(now);
        self.status = Status::Paused;
    }

    /// Back to the start of the current segment (Pomodoro: back to work).
    pub fn reset(&mut self) {
        match self.mode {
            Mode::Pomodoro => {
                self.phase = Phase::Work;
                self.completed_work = 0;
                self.load_idle(self.phase_ms(Phase::Work));
            }
            Mode::Countdown => self.load_idle(self.total_ms),
            Mode::Stopwatch => self.load_idle(0),
        }
    }

    /// Pomodoro: jump to the next phase without counting it as completed.
    pub fn skip(&mut self) {
        if self.mode == Mode::Pomodoro {
            self.advance_phase(false);
        }
    }

    /// Remaining (countdown) or elapsed (stopwatch) ms.
    pub fn value(&self, now: u64) -> u64 {
        match (self.status, self.mode) {
            (Status::Running, Mode::Stopwatch) => now.saturating_sub(self.anchor_ms),
            (Status::Running, _) => self.anchor_ms.saturating_sub(now),
            _ => self.held_ms,
        }
    }

    fn advance_phase(&mut self, count_work: bool) {
        let next = match self.phase {
            Phase::Work => {
                if count_work {
                    self.completed_work += 1;
                }
                let n = self.cfg.cycles_before_long.max(1);
                if self.completed_work > 0 && self.completed_work % n == 0 {
                    Phase::LongBreak
                } else {
                    Phase::Break
                }
            }
            Phase::Break | Phase::LongBreak => Phase::Work,
        };
        self.phase = next;
        self.load_idle(self.phase_ms(next));
    }

    /// Call periodically. Returns `Some` once when a countdown segment reaches zero.
    pub fn tick(&mut self, now: u64) -> Option<Finished> {
        if self.status != Status::Running || self.mode == Mode::Stopwatch {
            return None;
        }
        if now < self.anchor_ms {
            return None;
        }
        let fin = Finished { mode: self.mode, phase: self.phase };
        match self.mode {
            Mode::Pomodoro => self.advance_phase(true),
            _ => self.load_idle(self.total_ms),
        }
        Some(fin)
    }

    pub fn is_running(&self) -> bool {
        self.status == Status::Running
    }
}

pub fn fmt_clock(ms: u64, round_up: bool) -> String {
    let s = if round_up { ms.div_ceil(1000) } else { ms / 1000 };
    let (h, m, sec) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{sec:02}") } else { format!("{m:02}:{sec:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eng() -> Engine {
        Engine::new(Config { work_min: 25, break_min: 5, long_break_min: 15, cycles_before_long: 2 })
    }

    #[test]
    fn pomodoro_runs_and_finishes_into_break() {
        let mut e = eng();
        e.start(1_000);
        assert_eq!(e.value(1_000), 25 * MIN);
        assert_eq!(e.value(1_000 + 60_000), 24 * MIN);
        assert!(e.tick(1_000 + 25 * MIN - 1).is_none());
        let f = e.tick(1_000 + 25 * MIN).unwrap();
        assert_eq!(f, Finished { mode: Mode::Pomodoro, phase: Phase::Work });
        assert_eq!(e.phase, Phase::Break);
        assert_eq!(e.status, Status::Idle);
        assert_eq!(e.value(0), 5 * MIN);
        assert_eq!(e.completed_work, 1);
    }

    #[test]
    fn long_break_every_n_cycles() {
        let mut e = eng();
        let mut t = 0;
        for i in 1..=2 {
            e.start(t);
            t += 25 * MIN;
            e.tick(t);
            if i == 1 {
                assert_eq!(e.phase, Phase::Break);
                e.start(t);
                t += 5 * MIN;
                e.tick(t);
                assert_eq!(e.phase, Phase::Work);
            }
        }
        assert_eq!(e.phase, Phase::LongBreak);
        assert_eq!(e.value(t), 15 * MIN);
    }

    #[test]
    fn pause_resume_keeps_remaining() {
        let mut e = eng();
        e.start(0);
        e.pause(10 * MIN);
        assert_eq!(e.status, Status::Paused);
        assert_eq!(e.value(99 * MIN), 15 * MIN);
        e.start(50 * MIN);
        assert_eq!(e.value(51 * MIN), 14 * MIN);
        assert!(e.tick(50 * MIN + 15 * MIN).is_some());
    }

    #[test]
    fn countdown_finish_resets_to_idle() {
        let mut e = eng();
        e.set_mode(Mode::Countdown, Some(3));
        assert_eq!(e.value(0), 3 * MIN);
        e.start(0);
        assert!(e.tick(3 * MIN - 1).is_none());
        let f = e.tick(3 * MIN + 5).unwrap();
        assert_eq!(f.mode, Mode::Countdown);
        assert_eq!(e.status, Status::Idle);
        assert_eq!(e.value(0), 3 * MIN);
    }

    #[test]
    fn countdown_clamps_minutes() {
        let mut e = eng();
        e.set_mode(Mode::Countdown, Some(0));
        assert_eq!(e.value(0), MIN);
        e.set_mode(Mode::Countdown, Some(100_000));
        assert_eq!(e.value(0), 600 * MIN);
    }

    #[test]
    fn stopwatch_counts_up_and_pauses() {
        let mut e = eng();
        e.set_mode(Mode::Stopwatch, None);
        e.start(1_000);
        assert_eq!(e.value(4_000), 3_000);
        assert!(e.tick(10_000_000).is_none());
        e.pause(6_000);
        assert_eq!(e.value(100_000), 5_000);
        e.start(200_000);
        assert_eq!(e.value(201_000), 6_000);
        e.reset();
        assert_eq!(e.value(0), 0);
        assert_eq!(e.status, Status::Idle);
    }

    #[test]
    fn wall_clock_jump_after_sleep_finishes() {
        let mut e = eng();
        e.start(0);
        // machine slept for an hour
        assert!(e.tick(60 * MIN).is_some());
    }

    #[test]
    fn reset_and_skip() {
        let mut e = eng();
        e.start(0);
        e.skip();
        assert_eq!(e.phase, Phase::Break);
        assert_eq!(e.completed_work, 0);
        e.reset();
        assert_eq!(e.phase, Phase::Work);
        assert_eq!(e.value(0), 25 * MIN);
    }

    #[test]
    fn formats() {
        assert_eq!(fmt_clock(25 * MIN, false), "25:00");
        assert_eq!(fmt_clock(1_500, true), "00:02");
        assert_eq!(fmt_clock(3_661_000, false), "1:01:01");
    }
}
