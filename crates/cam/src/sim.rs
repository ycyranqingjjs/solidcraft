use serde::{Deserialize, Serialize};
use solidcraft_geom::Vec3Geom;

use crate::toolpath::{MoveKind, Toolpath};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimStatus {
    Idle,
    Playing,
    Paused,
}

impl Default for SimStatus {
    fn default() -> Self {
        SimStatus::Idle
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimState {
    pub status: SimStatus,
    pub cursor: f64,
    pub speed: f64,
}

impl Default for SimState {
    fn default() -> Self {
        SimState { status: SimStatus::Idle, cursor: 0.0, speed: 1.0 }
    }
}

impl SimState {
    pub fn play(&mut self) {
        self.status = SimStatus::Playing;
    }

    pub fn pause(&mut self) {
        if self.status == SimStatus::Playing {
            self.status = SimStatus::Paused;
        }
    }

    pub fn seek(&mut self, s: f64, path: &Toolpath) {
        let total = path.length();
        self.cursor = if total <= 0.0 { 0.0 } else { s.clamp(0.0, total) };
    }

    /// Advance using the feed of the segment under the cursor (mm/min).
    pub fn tick(&mut self, dt: f64, path: &Toolpath) {
        if self.status != SimStatus::Playing || dt <= 0.0 || !dt.is_finite() || path.points.len() < 2 {
            return;
        }
        let feed = feed_at(path, self.cursor).max(1.0);
        let feed_mm_s = (feed / 60.0) * self.speed.max(0.01);
        self.cursor += feed_mm_s * dt;
        let total = path.length();
        if self.cursor >= total {
            self.cursor = total;
            self.status = SimStatus::Paused;
        }
    }
}

fn feed_at(path: &Toolpath, s: f64) -> f64 {
    let cum = path.cumulative_lengths();
    for i in 1..path.points.len() {
        if cum[i] >= s {
            let f = path.points[i].feed;
            if f.is_finite() && f > 0.0 {
                return f;
            }
            if path.points[i].kind == MoveKind::Rapid {
                return 5000.0;
            }
            return 1000.0;
        }
    }
    1000.0
}

/// Aggregate metrics for the Results panel.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SimResults {
    pub path_length_mm: f64,
    pub deposit_length_mm: f64,
    pub feed_length_mm: f64,
    pub rapid_length_mm: f64,
    pub est_time_min: f64,
    pub deposit_layers: u32,
    pub stock_volume_mm3: f64,
    pub collision_hits: usize,
}

pub fn compute_results(path: &Toolpath, stock_volume: f64, collision_hits: usize) -> SimResults {
    let deposit = path.length_by_kind(MoveKind::Deposit);
    let feed = path.length_by_kind(MoveKind::Feed);
    let rapid = path.length_by_kind(MoveKind::Rapid);
    let mut time_min = 0.0;
    for w in path.points.windows(2) {
        let len = (w[1].p - w[0].p).len();
        let feed_mm_min = if w[1].feed.is_finite() && w[1].feed > 0.0 {
            w[1].feed
        } else if w[1].kind == MoveKind::Rapid {
            5000.0
        } else {
            1000.0
        };
        time_min += len / feed_mm_min;
    }
    let layers = path.points.iter().filter_map(|w| w.layer).max().map(|l| l + 1).unwrap_or(0);
    SimResults {
        path_length_mm: path.length(),
        deposit_length_mm: deposit,
        feed_length_mm: feed,
        rapid_length_mm: rapid,
        est_time_min: time_min,
        deposit_layers: layers,
        stock_volume_mm3: stock_volume,
        collision_hits,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use solidcore_record::Vec3;

    #[test]
    fn results_sum_lengths() {
        let mut tp = Toolpath::default();
        tp.push(Vec3::new(0.0, 0.0, 0.0), MoveKind::Deposit, 300.0, Some(0));
        tp.push(Vec3::new(10.0, 0.0, 0.0), MoveKind::Deposit, 300.0, Some(0));
        let r = compute_results(&tp, 100.0, 0);
        assert!((r.deposit_length_mm - 10.0).abs() < 1e-6);
        assert!(r.est_time_min > 0.0);
    }
}
