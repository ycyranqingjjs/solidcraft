//! Pocket / area clear with zigzag + optional contour.

use solidcore_record::Vec3;
use solidcraft_geom::Mesh;

use crate::ops::{push_feed, push_rapid, zigzag_fill};
use crate::setup::OpParams;
use crate::slice::{SliceBounds, offset_polygon, slice_contour};
use crate::toolpath::Toolpath;

pub fn pocket_clear(
    tp: &mut Toolpath,
    mesh: Option<&Mesh>,
    b: SliceBounds,
    z: f64,
    params: &OpParams,
    layer: Option<u32>,
    axis: Vec3,
    clear_z: f64,
    with_contour: bool,
) {
    let step = (params.tool_diameter * params.stepover.max(0.05)).max(0.1);
    push_rapid(tp, Vec3::new(b.min_x, b.min_y, clear_z), layer, axis);
    push_feed(tp, Vec3::new(b.min_x, b.min_y, z), params.feed, layer, axis);
    if with_contour {
        if let Some(mesh) = mesh {
            let inset = params.tool_diameter * 0.5;
            let raw = slice_contour(mesh, z);
            let contour = offset_polygon(&raw, -inset, z);
            if contour.len() >= 3 {
                for pt in &contour {
                    push_feed(tp, *pt, params.feed, layer, axis);
                }
                if let Some(first) = contour.first() {
                    push_feed(tp, *first, params.feed, layer, axis);
                }
            }
        }
    }
    zigzag_fill(tp, b, z, step, params.feed, layer, axis);
    push_rapid(tp, Vec3::new(b.min_x, b.max_y, clear_z), layer, axis);
}
