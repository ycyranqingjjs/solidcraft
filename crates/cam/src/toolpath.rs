use serde::{Deserialize, Serialize};
use solidcore_record::Vec3;
use solidcraft_geom::Vec3Geom;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveKind {
    Rapid,
    Feed,
    /// Deposition (WAAM) along the segment.
    Deposit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waypoint {
    pub p: Vec3,
    pub kind: MoveKind,
    /// Feed mm/min for feed/deposit; ignored for rapid.
    pub feed: f64,
    /// Optional layer index for WAAM visualisation.
    pub layer: Option<u32>,
    /// Tool / torch axis (unit). Default +Z for 3-axis.
    #[serde(default = "default_axis")]
    pub axis: Vec3,
    /// Operation id that produced this point (for post boundaries / UI).
    #[serde(default)]
    pub op_id: Option<u64>,
    /// Human tag e.g. `waam_deposit:2` for G-code comments.
    #[serde(default)]
    pub tag: Option<String>,
    /// Spindle RPM for mill feed moves; 0 = leave unchanged / off.
    #[serde(default)]
    pub spindle: f64,
    /// Arc / deposit process on (Cura-like segment flag).
    #[serde(default)]
    pub arc_on: bool,
    /// LinuxCNC tool number for T/M6 at op start.
    #[serde(default)]
    pub tool_number: u32,
}

fn default_axis() -> Vec3 {
    Vec3::new(0.0, 0.0, 1.0)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Toolpath {
    pub points: Vec<Waypoint>,
}

impl Toolpath {
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn push(&mut self, p: Vec3, kind: MoveKind, feed: f64, layer: Option<u32>) {
        self.push_axis(p, kind, feed, layer, default_axis());
    }

    pub fn push_axis(&mut self, p: Vec3, kind: MoveKind, feed: f64, layer: Option<u32>, axis: Vec3) {
        let axis = axis.normalized().unwrap_or_else(default_axis);
        self.points.push(Waypoint {
            p,
            kind,
            feed,
            layer,
            axis,
            op_id: None,
            tag: None,
            spindle: 0.0,
            arc_on: kind == MoveKind::Deposit,
            tool_number: 0,
        });
    }

    pub fn append(&mut self, other: &Toolpath) {
        self.points.extend(other.points.iter().cloned());
    }

    /// Stamp all waypoints with op metadata (post / sim).
    pub fn stamp(&mut self, op_id: u64, tag: impl Into<String>, spindle: f64) {
        self.stamp_ex(op_id, tag, spindle, 0);
    }

    pub fn stamp_ex(&mut self, op_id: u64, tag: impl Into<String>, spindle: f64, tool_number: u32) {
        let tag = tag.into();
        for w in &mut self.points {
            w.op_id = Some(op_id);
            w.tag = Some(tag.clone());
            w.tool_number = tool_number;
            if w.kind == MoveKind::Feed && spindle > 0.0 {
                w.spindle = spindle;
            }
            if w.kind == MoveKind::Deposit {
                w.arc_on = true;
            }
        }
    }

    /// Approximate path length in mm (polyline).
    pub fn length(&self) -> f64 {
        self.points.windows(2).map(|w| (w[1].p - w[0].p).len()).sum()
    }

    pub fn length_by_kind(&self, kind: MoveKind) -> f64 {
        self.points.windows(2).filter(|w| w[1].kind == kind).map(|w| (w[1].p - w[0].p).len()).sum()
    }

    /// Cumulative lengths at each point (same length as `points`).
    pub fn cumulative_lengths(&self) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.points.len());
        let mut acc = 0.0;
        for i in 0..self.points.len() {
            if i > 0 {
                acc += (self.points[i].p - self.points[i - 1].p).len();
            }
            out.push(acc);
        }
        out
    }

    /// Interpolate a point at arc-length `s` along the path: position, kind, layer, tool axis.
    pub fn at_length(&self, s: f64) -> Option<(Vec3, MoveKind, Option<u32>, Vec3)> {
        if self.points.is_empty() {
            return None;
        }
        if self.points.len() == 1 || s <= 0.0 {
            let w = &self.points[0];
            return Some((w.p, w.kind, w.layer, w.axis));
        }
        let cum = self.cumulative_lengths();
        let total = *cum.last()?;
        let s = s.clamp(0.0, total);
        for i in 1..self.points.len() {
            if cum[i] >= s {
                let a = &self.points[i - 1];
                let b = &self.points[i];
                let seg = cum[i] - cum[i - 1];
                let t = if seg <= 1e-12 { 0.0 } else { (s - cum[i - 1]) / seg };
                let p = a.p + (b.p - a.p) * t;
                return Some((p, b.kind, b.layer, b.axis));
            }
        }
        let w = self.points.last()?;
        Some((w.p, w.kind, w.layer, w.axis))
    }

    /// Prefix of the path up to arc-length `s` (inclusive), with an interpolated end point.
    pub fn prefix_until(&self, s: f64) -> Toolpath {
        if self.points.is_empty() || s < 0.0 {
            return Toolpath::default();
        }
        if self.points.len() == 1 {
            return Toolpath { points: self.points.clone() };
        }
        let cum = self.cumulative_lengths();
        let total = *cum.last().unwrap_or(&0.0);
        if s >= total - 1e-12 {
            return Toolpath { points: self.points.clone() };
        }
        let mut out = Vec::new();
        for i in 0..self.points.len() {
            if cum[i] <= s + 1e-12 {
                out.push(self.points[i].clone());
            } else {
                if i > 0 {
                    let a = &self.points[i - 1];
                    let b = &self.points[i];
                    let seg = cum[i] - cum[i - 1];
                    let t = if seg <= 1e-12 { 0.0 } else { ((s - cum[i - 1]) / seg).clamp(0.0, 1.0) };
                    let mut w = b.clone();
                    w.p = a.p + (b.p - a.p) * t;
                    out.push(w);
                }
                break;
            }
        }
        Toolpath { points: out }
    }
}
