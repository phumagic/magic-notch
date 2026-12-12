//! sysinfo wrapper with selective refresh (no process list).

use serde::Serialize;
use sysinfo::{Disks, Networks, System};
use std::time::Instant;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Stats {
    pub cpu: f32,
    pub mem_pct: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    /// bytes/s
    pub net_down: u64,
    pub net_up: u64,
    pub disk_pct: f32,
    pub disk_used: u64,
    pub disk_total: u64,
}

/// Bytes/s from two cumulative counters. Counter resets (interface restart) give 0, not underflow.
pub fn rate(prev: u64, cur: u64, elapsed_secs: f64) -> u64 {
    if elapsed_secs <= 0.0 {
        return 0;
    }
    (cur.saturating_sub(prev) as f64 / elapsed_secs).round() as u64
}

pub fn percent(used: u64, total: u64) -> f32 {
    if total == 0 { 0.0 } else { (used as f64 / total as f64 * 100.0) as f32 }
}

pub struct Sampler {
    sys: System,
    nets: Networks,
    disks: Disks,
    last_net: (u64, u64),
    last_at: Instant,
}

fn net_totals(n: &Networks) -> (u64, u64) {
    n.iter().fold((0, 0), |(d, u), (_, i)| (d + i.total_received(), u + i.total_transmitted()))
}

impl Sampler {
    pub fn new() -> anyhow::Result<Self> {
        let mut sys = System::new().map_err(|e| anyhow::anyhow!("sysinfo: {e}"))?;
        sys.refresh_cpu_usage(); // baseline; usage is a delta between two refreshes
        let nets = Networks::new_with_refreshed_list().map_err(|e| anyhow::anyhow!("sysinfo net: {e}"))?;
        let disks = Disks::new_with_refreshed_list().map_err(|e| anyhow::anyhow!("sysinfo disk: {e}"))?;
        let last_net = net_totals(&nets);
        Ok(Self { sys, nets, disks, last_net, last_at: Instant::now() })
    }

    pub fn sample(&mut self) -> Stats {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.nets.refresh(true);
        self.disks.refresh(true);

        let now = Instant::now();
        let secs = now.duration_since(self.last_at).as_secs_f64();
        let cur = net_totals(&self.nets);
        let (net_down, net_up) = (rate(self.last_net.0, cur.0, secs), rate(self.last_net.1, cur.1, secs));
        self.last_net = cur;
        self.last_at = now;

        let mem_total = self.sys.total_memory();
        let mem_used = self.sys.used_memory();
        let root = self
            .disks
            .iter()
            .find(|d| d.mount_point() == std::path::Path::new("/"))
            .or_else(|| self.disks.first());
        let (disk_total, disk_used) = root
            .map(|d| (d.total_space(), d.total_space().saturating_sub(d.available_space())))
            .unwrap_or((0, 0));

        Stats {
            cpu: self.sys.global_cpu_usage(),
            mem_pct: percent(mem_used, mem_total),
            mem_used,
            mem_total,
            net_down,
            net_up,
            disk_pct: percent(disk_used, disk_total),
            disk_used,
            disk_total,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_basic_and_reset() {
        assert_eq!(rate(1000, 5000, 2.0), 2000);
        assert_eq!(rate(5000, 1000, 2.0), 0);
        assert_eq!(rate(0, 100, 0.0), 0);
    }

    #[test]
    fn percent_handles_zero() {
        assert_eq!(percent(1, 0), 0.0);
        assert_eq!(percent(50, 200), 25.0);
    }
}
