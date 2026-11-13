use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{CamError, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    LinuxCnc,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceTarget {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    /// Directory that receives `.ngc` files (share mount or drop folder).
    pub drop_dir: PathBuf,
    pub axes: u8,
}

impl DeviceTarget {
    pub fn linuxcnc(id: impl Into<String>, name: impl Into<String>, drop_dir: impl Into<PathBuf>, axes: u8) -> Self {
        DeviceTarget { id: id.into(), name: name.into(), kind: DeviceKind::LinuxCnc, drop_dir: drop_dir.into(), axes }
    }
}

/// Write `gcode` into the device drop directory as `file_name`.
pub fn send_gcode(device: &DeviceTarget, file_name: &str, gcode: &str) -> Result<PathBuf> {
    if file_name.trim().is_empty() || file_name.contains(['/', '\\']) || file_name.contains("..") {
        return Err(CamError::msg("file_name must be a plain file name"));
    }
    let dir = &device.drop_dir;
    if dir.as_os_str().is_empty() {
        return Err(CamError::msg("device drop_dir is empty"));
    }
    std::fs::create_dir_all(dir).map_err(|e| CamError::msg(format!("cannot create drop_dir: {e}")))?;
    let dest = dir.join(file_name);
    if dest.file_name().and_then(|n| n.to_str()) != Some(file_name) {
        return Err(CamError::msg("file_name must be a plain file name"));
    }
    std::fs::write(&dest, gcode).map_err(|e| CamError::msg(format!("cannot write {}: {e}", dest.display())))?;
    Ok(dest)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn writes_ngc() {
        let dir = std::env::temp_dir().join(format!("solidcraft-cam-device-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let d = DeviceTarget::linuxcnc("cnc1", "LinuxCNC", &dir, 3);
        let path = send_gcode(&d, "part.ngc", "G0 X0\nM2\n").unwrap();
        assert!(path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
