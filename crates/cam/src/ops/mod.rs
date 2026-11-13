//! 2.5D mill strategies (FreeCAD Path–inspired).

mod face;
mod pocket;
mod profile;
mod rest;

pub use face::face_clear;
pub use pocket::pocket_clear;
pub use profile::profile_contour;
pub use rest::rest_rough;

use solidcore_record::Vec3;

use crate::slice::SliceBounds;
use crate::toolpath::{MoveKind, Toolpath};

pub(crate) fn push_feed(tp: &mut Toolpath, p: Vec3, feed: f64, layer: Option<u32>, axis: Vec3) {
    tp.push_axis(p, MoveKind::Feed, feed, layer, axis);
}

pub(crate) fn push_rapid(tp: &mut Toolpath, p: Vec3, layer: Option<u32>, axis: Vec3) {
    tp.push_axis(p, MoveKind::Rapid, 0.0, layer, axis);
}

pub(crate) fn zigzag_fill(tp: &mut Toolpath, b: SliceBounds, z: f64, step: f64, feed: f64, layer: Option<u32>, axis: Vec3) {
    let mut y = b.min_y;
    let mut flip = false;
    while y <= b.max_y + 1e-9 {
        let (x0, x1) = if flip { (b.max_x, b.min_x) } else { (b.min_x, b.max_x) };
        push_feed(tp, Vec3::new(x0, y, z), feed, layer, axis);
        push_feed(tp, Vec3::new(x1, y, z), feed, layer, axis);
        y += step;
        flip = !flip;
    }
}
