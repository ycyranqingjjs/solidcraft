//! G-code post-processors (LinuxCNC first).

use solidcore_record::Vec3;
use solidcraft_geom::Vec3Geom;

use crate::toolpath::{MoveKind, Toolpath};
use crate::{CamError, Result};

#[derive(Clone, Debug)]
pub struct PostOptions {
    pub program_name: String,
    pub safe_z: f64,
    pub spindle_default: f64,
    /// Emit A/C from tool axis (3+2 style) when axis is not +Z.
    pub emit_rotary: bool,
    /// Emit M0 between distinct op tags (WAAM ↔ mill handoff).
    pub pause_between_ops: bool,
    /// Emit T/M6 on tool_number changes.
    pub emit_tool_change: bool,
    /// WAAM dialect: M67 deposit on/off vs comment-only.
    pub waam_m67: bool,
    pub header_extra: Vec<String>,
    pub footer_extra: Vec<String>,
}

impl Default for PostOptions {
    fn default() -> Self {
        PostOptions {
            program_name: "solidcraft".into(),
            safe_z: 0.0,
            spindle_default: 6000.0,
            emit_rotary: true,
            pause_between_ops: true,
            emit_tool_change: true,
            waam_m67: true,
            header_extra: Vec::new(),
            footer_extra: Vec::new(),
        }
    }
}

pub trait PostProcessor {
    fn name(&self) -> &str;
    fn export(&self, tp: &Toolpath, opts: &PostOptions) -> Result<String>;
}

pub struct LinuxCncPost;

impl PostProcessor for LinuxCncPost {
    fn name(&self) -> &str {
        "linuxcnc"
    }

    fn export(&self, tp: &Toolpath, opts: &PostOptions) -> Result<String> {
        if tp.is_empty() {
            return Err(CamError::msg("toolpath is empty"));
        }
        let mut out = String::new();
        out.push_str(&format!("({} — SolidCraft hybrid CAM / {})\n", opts.program_name, self.name()));
        out.push_str("G21 G90 G17 G94\n");
        out.push_str(&format!("G0 Z{:.4}\n", opts.safe_z));
        for line in &opts.header_extra {
            out.push_str(line);
            if !line.ends_with('\n') {
                out.push('\n');
            }
        }
        let mut spindle_on = false;
        let mut last_feed: Option<f64> = None;
        let mut last_layer: Option<u32> = None;
        let mut last_ac: Option<(f64, f64)> = None;
        let mut last_tag: Option<String> = None;
        let mut last_spindle: Option<f64> = None;
        let mut last_tool: Option<u32> = None;
        let mut deposit_on = false;
        for w in &tp.points {
            if w.tag != last_tag {
                if let Some(prev) = &last_tag {
                    if deposit_on {
                        if opts.waam_m67 {
                            out.push_str("M67 E0 Q0 (deposit off)\n");
                        }
                        deposit_on = false;
                    }
                    if spindle_on {
                        out.push_str("M5\n");
                        spindle_on = false;
                        last_spindle = None;
                    }
                    if opts.pause_between_ops {
                        out.push_str(&format!("M0 (end {prev})\n"));
                    }
                }
                if let Some(tag) = &w.tag {
                    out.push_str(&format!("(--- op {tag} ---)\n"));
                }
                last_tag = w.tag.clone();
            }
            if opts.emit_tool_change && w.tool_number > 0 && last_tool != Some(w.tool_number) {
                if spindle_on {
                    out.push_str("M5\n");
                    spindle_on = false;
                    last_spindle = None;
                }
                out.push_str(&format!("T{} M6\n", w.tool_number));
                last_tool = Some(w.tool_number);
            }
            if w.layer != last_layer {
                if let Some(layer) = w.layer {
                    out.push_str(&format!("(WAAM layer {layer})\n"));
                }
                last_layer = w.layer;
            }
            if opts.emit_rotary {
                let (a, c) = axis_to_ac(w.axis);
                if last_ac != Some((a, c)) {
                    out.push_str(&format!("G0 A{a:.3} C{c:.3}\n"));
                    last_ac = Some((a, c));
                }
            }
            match w.kind {
                MoveKind::Rapid => {
                    if deposit_on {
                        if opts.waam_m67 {
                            out.push_str("M67 E0 Q0 (deposit off)\n");
                        }
                        deposit_on = false;
                    }
                    out.push_str(&format!("G0 X{:.4} Y{:.4} Z{:.4}\n", w.p.x, w.p.y, w.p.z));
                }
                MoveKind::Feed | MoveKind::Deposit => {
                    if w.kind == MoveKind::Feed {
                        let s = if w.spindle > 0.0 { w.spindle } else { opts.spindle_default };
                        if s > 0.0 && (!spindle_on || last_spindle != Some(s)) {
                            out.push_str(&format!("M3 S{:.0}\n", s));
                            spindle_on = true;
                            last_spindle = Some(s);
                        }
                    }
                    if w.kind == MoveKind::Deposit {
                        if !deposit_on {
                            if opts.waam_m67 {
                                out.push_str("M67 E0 Q1 (deposit on)\n");
                            } else {
                                out.push_str("(arc on)\n");
                            }
                            deposit_on = true;
                        }
                    } else if deposit_on {
                        if opts.waam_m67 {
                            out.push_str("M67 E0 Q0 (deposit off)\n");
                        }
                        deposit_on = false;
                    }
                    if last_feed != Some(w.feed) && w.feed.is_finite() && w.feed > 0.0 {
                        out.push_str(&format!("F{:.1}\n", w.feed));
                        last_feed = Some(w.feed);
                    }
                    out.push_str(&format!("G1 X{:.4} Y{:.4} Z{:.4}\n", w.p.x, w.p.y, w.p.z));
                }
            }
        }
        if deposit_on && opts.waam_m67 {
            out.push_str("M67 E0 Q0 (deposit off)\n");
        }
        if spindle_on {
            out.push_str("M5\n");
        }
        for line in &opts.footer_extra {
            out.push_str(line);
            if !line.ends_with('\n') {
                out.push('\n');
            }
        }
        out.push_str("M2\n");
        Ok(out)
    }
}

/// Map a unit tool axis to approximate A (tilt from Z) and C (around Z) degrees.
pub fn axis_to_ac(axis: Vec3) -> (f64, f64) {
    let n = axis.normalized().unwrap_or(Vec3::new(0.0, 0.0, 1.0));
    let a = n.z.clamp(-1.0, 1.0).acos().to_degrees();
    let c = n.y.atan2(n.x).to_degrees();
    (a, c)
}

pub fn export_with_post(tp: &Toolpath, post: &str, opts: PostOptions) -> Result<String> {
    match post {
        "linuxcnc" | "" => LinuxCncPost.export(tp, &opts),
        other => Err(CamError::msg(format!("unknown post `{other}`"))),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::toolpath::MoveKind;

    #[test]
    fn emits_ac_when_tilted() {
        let mut tp = Toolpath::default();
        tp.push_axis(Vec3::new(0.0, 0.0, 5.0), MoveKind::Rapid, 0.0, None, Vec3::new(0.0, 0.5, 0.866));
        tp.push_axis(Vec3::new(10.0, 0.0, 0.0), MoveKind::Feed, 300.0, None, Vec3::new(0.0, 0.5, 0.866));
        let s = LinuxCncPost.export(&tp, &PostOptions::default()).unwrap();
        assert!(s.contains("A"));
        assert!(s.contains("C"));
        assert!(s.contains("G1 "));
    }

    #[test]
    fn emits_op_boundaries() {
        let mut tp = Toolpath::default();
        tp.push(Vec3::new(0.0, 0.0, 5.0), MoveKind::Rapid, 0.0, None);
        tp.stamp(1, "waam_deposit:1", 0.0);
        let mut mill = Toolpath::default();
        mill.push(Vec3::new(1.0, 0.0, 0.0), MoveKind::Feed, 400.0, None);
        mill.stamp_ex(2, "mill_rough:2", 8000.0, 1);
        tp.append(&mill);
        let s = LinuxCncPost.export(&tp, &PostOptions::default()).unwrap();
        assert!(s.contains("op waam_deposit:1"));
        assert!(s.contains("M0 "));
        assert!(s.contains("op mill_rough:2"));
        assert!(s.contains("T1 M6"));
        assert!(s.contains("M3 S8000"));
    }

    #[test]
    fn deposit_m67_latched() {
        let mut tp = Toolpath::default();
        tp.push(Vec3::new(0.0, 0.0, 2.0), MoveKind::Deposit, 300.0, Some(0));
        tp.push(Vec3::new(10.0, 0.0, 2.0), MoveKind::Deposit, 300.0, Some(0));
        tp.push(Vec3::new(10.0, 0.0, 8.0), MoveKind::Rapid, 0.0, Some(0));
        let s = LinuxCncPost.export(&tp, &PostOptions::default()).unwrap();
        assert_eq!(s.matches("deposit on").count(), 1);
        assert!(s.contains("deposit off"));
    }
}
