//! Machine envelope and travel preflight.

use serde::{Deserialize, Serialize};
use solidcore_record::Vec3;
use solidcraft_geom::Vec3Geom;
use solidcraft_geom::Aabb3;

use crate::toolpath::Toolpath;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MachineEnvelope {
    pub name: String,
    pub work_volume: Aabb3,
    pub a_min: f64,
    pub a_max: f64,
    pub c_min: f64,
    pub c_max: f64,
}

impl Default for MachineEnvelope {
    fn default() -> Self {
        MachineEnvelope {
            name: "generic-3axis".into(),
            work_volume: Aabb3 { min: Vec3::new(-500.0, -500.0, 0.0), max: Vec3::new(500.0, 500.0, 400.0) },
            a_min: -120.0,
            a_max: 120.0,
            c_min: -360.0,
            c_max: 360.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PreflightIssue {
    pub kind: String,
    pub message: String,
    pub index: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PreflightReport {
    pub ok: bool,
    pub issues: Vec<PreflightIssue>,
}

pub fn preflight(tp: &Toolpath, envelope: &MachineEnvelope, require_nonempty: bool) -> PreflightReport {
    preflight_ex(tp, envelope, require_nonempty, false)
}

/// Travel (+ optional A/C rotary) preflight against [`MachineEnvelope`].
pub fn preflight_ex(tp: &Toolpath, envelope: &MachineEnvelope, require_nonempty: bool, check_rotary: bool) -> PreflightReport {
    let mut issues = Vec::new();
    if require_nonempty && tp.is_empty() {
        issues.push(PreflightIssue { kind: "empty".into(), message: "toolpath is empty".into(), index: None });
    }
    for (index, w) in tp.points.iter().enumerate() {
        if !envelope.work_volume.contains(w.p) {
            issues.push(PreflightIssue {
                kind: "travel".into(),
                message: format!("point outside work volume at index {index}"),
                index: Some(index),
            });
        }
        if check_rotary {
            let n = w.axis.normalized().unwrap_or(Vec3::new(0.0, 0.0, 1.0));
            let a = n.z.clamp(-1.0, 1.0).acos().to_degrees();
            let c = n.y.atan2(n.x).to_degrees();
            if a < envelope.a_min || a > envelope.a_max {
                issues.push(PreflightIssue {
                    kind: "rotary_a".into(),
                    message: format!("A={a:.2} outside [{}, {}] at index {index}", envelope.a_min, envelope.a_max),
                    index: Some(index),
                });
            }
            if c < envelope.c_min || c > envelope.c_max {
                issues.push(PreflightIssue {
                    kind: "rotary_c".into(),
                    message: format!("C={c:.2} outside [{}, {}] at index {index}", envelope.c_min, envelope.c_max),
                    index: Some(index),
                });
            }
        }
        if issues.len() > 48 {
            break;
        }
    }
    PreflightReport { ok: issues.is_empty(), issues }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::toolpath::MoveKind;

    #[test]
    fn rotary_out_of_range() {
        let mut tp = Toolpath::default();
        tp.push_axis(Vec3::new(0.0, 0.0, 10.0), MoveKind::Feed, 100.0, None, Vec3::new(1.0, 0.0, 0.0));
        let env = MachineEnvelope { a_max: 45.0, ..MachineEnvelope::default() };
        let r = preflight_ex(&tp, &env, true, true);
        assert!(!r.ok);
        assert!(r.issues.iter().any(|i| i.kind == "rotary_a"));
    }
}
