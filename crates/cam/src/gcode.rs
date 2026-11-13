use crate::post::{PostOptions, export_with_post};
use crate::toolpath::Toolpath;
use crate::Result;

/// Export via the LinuxCNC post (default).
pub fn export_ngc(tp: &Toolpath, program_name: &str) -> Result<String> {
    export_with_post(
        tp,
        "linuxcnc",
        PostOptions { program_name: program_name.into(), safe_z: tp.points.first().map(|w| w.p.z.max(0.0)).unwrap_or(0.0), ..PostOptions::default() },
    )
}

pub fn export_ngc_post(tp: &Toolpath, program_name: &str, post: &str, spindle: f64, emit_rotary: bool) -> Result<String> {
    export_with_post(
        tp,
        post,
        PostOptions {
            program_name: program_name.into(),
            spindle_default: spindle,
            emit_rotary,
            pause_between_ops: true,
            emit_tool_change: true,
            waam_m67: true,
            safe_z: tp.points.first().map(|w| w.p.z.max(0.0)).unwrap_or(0.0),
            ..PostOptions::default()
        },
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::toolpath::MoveKind;
    use solidcore_record::Vec3;

    #[test]
    fn ngc_contains_moves() {
        let mut tp = Toolpath::default();
        tp.push(Vec3::new(0.0, 0.0, 5.0), MoveKind::Rapid, 0.0, None);
        tp.push(Vec3::new(10.0, 0.0, 0.0), MoveKind::Feed, 300.0, None);
        let s = export_ngc(&tp, "test").unwrap();
        assert!(s.contains("G0 "));
        assert!(s.contains("G1 "));
        assert!(s.contains("M2"));
    }
}
