//! Facing / planar clear across XY bounds.

use solidcore_record::Vec3;

use crate::ops::{push_feed, push_rapid, zigzag_fill};
use crate::setup::OpParams;
use crate::slice::SliceBounds;
use crate::toolpath::Toolpath;

pub fn face_clear(tp: &mut Toolpath, b: SliceBounds, z: f64, params: &OpParams, layer: Option<u32>, axis: Vec3, clear_z: f64) {
    let step = (params.tool_diameter * params.stepover.max(0.05)).max(0.1);
    push_rapid(tp, Vec3::new(b.min_x, b.min_y, clear_z), layer, axis);
    push_feed(tp, Vec3::new(b.min_x, b.min_y, z), params.feed, layer, axis);
    zigzag_fill(tp, b, z, step, params.feed, layer, axis);
    push_rapid(tp, Vec3::new(b.max_x, b.max_y, clear_z), layer, axis);
}
