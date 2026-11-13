//! Creality-like build plate: textured bed quad + plate naming helpers for Manufacture / Simulation.

use std::sync::{Arc, OnceLock};

use solidcore_record::Vec3;

use crate::SolveApp;
use crate::gpu::GpuImage;

/// Bundled Creality build-plate texture (K1 PEI style).
const BUILDPLATE_PNG: &[u8] = include_bytes!("../../../assets/cam/buildplate_texture.png");

static PLATE_RGBA: OnceLock<Option<( [u32; 2], Arc<Vec<u8>> )>> = OnceLock::new();

fn plate_pixels() -> Option<([u32; 2], Arc<Vec<u8>>)> {
    PLATE_RGBA
        .get_or_init(|| {
            let img = image::load_from_memory(BUILDPLATE_PNG).ok()?.to_rgba8();
            Some(([img.width(), img.height()], Arc::new(img.into_raw())))
        })
        .clone()
}

/// Default plate display name when the CAM setup has none.
pub fn default_plate_name() -> &'static str {
    "A Plate"
}

pub fn plate_name(app: &SolveApp) -> String {
    app.session
        .cam
        .setup
        .as_ref()
        .map(|s| s.name.trim())
        .filter(|n| !n.is_empty())
        .unwrap_or(default_plate_name())
        .to_string()
}

/// World-space textured bed for the Manufacture / Simulation plate view.
pub fn gpu_image(app: &SolveApp) -> Option<GpuImage> {
    if !crate::cam_workspace::active(app) {
        return None;
    }
    let (size, rgba) = plate_pixels()?;
    let (min, max, z) = plate_bounds(app);
    // Slightly below stock min so the model sits on top without z-fighting.
    let z = (z - 0.05) as f32;
    let corners = [
        [min.x as f32, min.y as f32, z], // bottom-left
        [max.x as f32, min.y as f32, z], // bottom-right
        [max.x as f32, max.y as f32, z], // top-right
        [min.x as f32, max.y as f32, z], // top-left
    ];
    Some(GpuImage {
        id: 0xC4E1_A7E5_u64, // stable synthetic id for the CAM plate
        version: 2,
        size,
        rgba,
        corners,
        opacity: 1.0,
    })
}

/// Creality Smooth PEI tray size (≈25×25 cm).
pub const PLATE_SIZE_MM: f64 = 250.0;

fn plate_bounds(app: &SolveApp) -> (Vec3, Vec3, f64) {
    // Fixed square bed — do not inflate to machine work volume (that was ~1 m and broke proportions).
    let half = PLATE_SIZE_MM * 0.5;
    let mut cx = 0.0;
    let mut cy = 0.0;
    let mut z = 0.0;

    if let Some(setup) = app.session.cam.setup.as_ref() {
        let s = &setup.stock;
        if !s.is_empty() {
            cx = (s.min.x + s.max.x) * 0.5;
            cy = (s.min.y + s.max.y) * 0.5;
            z = s.min.z;
        }
    } else {
        let m = &app.session.cam.machine.work_volume;
        if !m.is_empty() {
            cx = (m.min.x + m.max.x) * 0.5;
            cy = (m.min.y + m.max.y) * 0.5;
            z = m.min.z;
        }
    }

    (
        Vec3::new(cx - half, cy - half, z),
        Vec3::new(cx + half, cy + half, z),
        z,
    )
}
