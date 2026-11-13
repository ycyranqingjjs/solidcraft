//! Sidecar `.cam.json` next to a design file (avoids upstream format collisions).

use std::path::{Path, PathBuf};

use crate::setup::CamSession;
use crate::{CamError, Result};

pub fn sidecar_path(design_path: &Path) -> PathBuf {
    let stem = design_path.file_stem().and_then(|s| s.to_str()).unwrap_or("design");
    if let Some(parent) = design_path.parent() {
        parent.join(format!("{stem}.cam.json"))
    } else {
        PathBuf::from(format!("{stem}.cam.json"))
    }
}

pub fn save(design_path: &Path, cam: &CamSession) -> Result<PathBuf> {
    let path = sidecar_path(design_path);
    let text = serde_json::to_string_pretty(cam).map_err(|e| CamError::msg(format!("serialize CAM: {e}")))?;
    std::fs::write(&path, text).map_err(|e| CamError::msg(format!("write {}: {e}", path.display())))?;
    Ok(path)
}

pub fn load(design_path: &Path) -> Result<CamSession> {
    let path = sidecar_path(design_path);
    let text = std::fs::read_to_string(&path).map_err(|e| CamError::msg(format!("read {}: {e}", path.display())))?;
    serde_json::from_str(&text).map_err(|e| CamError::msg(format!("parse CAM sidecar: {e}")))
}

pub fn try_load(design_path: &Path) -> Option<CamSession> {
    load(design_path).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::setup::{OpKind, OpParams};

    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join(format!("sc-cam-persist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let design = dir.join("part.solidcraft");
        std::fs::write(&design, "{}").unwrap();
        let mut cam = CamSession::default();
        // Avoid Aabb3::EMPTY (inf) which serde_json cannot round-trip as f64.
        cam.as_built = crate::stock::AsBuiltStock::from_aabb(
            solidcraft_geom::Aabb3 {
                min: solidcore_record::Vec3::new(0.0, 0.0, 0.0),
                max: solidcore_record::Vec3::new(10.0, 10.0, 5.0),
            },
            2.0,
        );
        cam.machine.work_volume = solidcraft_geom::Aabb3 {
            min: solidcore_record::Vec3::new(-100.0, -100.0, 0.0),
            max: solidcore_record::Vec3::new(100.0, 100.0, 100.0),
        };
        cam.next_op_id = 1;
        let _ = cam.add_op(OpKind::Prepare, Some("P".into()), OpParams::default());
        let path = save(&design, &cam).unwrap();
        assert!(path.ends_with("part.cam.json"));
        let loaded = load(&design).unwrap();
        assert_eq!(loaded.ops.len(), 1);
        assert_eq!(loaded.schema_version, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
