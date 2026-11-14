//! Contour / profile finish pass (FreeCAD Path Profile — all walls including holes).

use solidcore_record::Vec3;
use solidcraft_geom::Mesh;

use crate::ops::{push_feed, push_rapid};
use crate::setup::OpParams;
use crate::slice::{offset_polygon, slice_regions};
use crate::toolpath::Toolpath;

pub fn profile_contour(
    tp: &mut Toolpath,
    mesh: Option<&Mesh>,
    bounds: crate::slice::SliceBounds,
    z: f64,
    params: &OpParams,
    layer: Option<u32>,
    axis: Vec3,
    clear_z: f64,
) {
    let inset = params.tool_diameter * 0.5 + params.allowance.max(0.0);
    let regions = mesh.map(|m| slice_regions(m, z)).unwrap_or_default();

    if regions.is_empty() {
        push_rapid(tp, Vec3::new(bounds.min_x, bounds.min_y, clear_z), layer, axis);
        push_feed(tp, Vec3::new(bounds.min_x, bounds.min_y, z), params.feed, layer, axis);
        for (x, y) in [
            (bounds.max_x, bounds.min_y),
            (bounds.max_x, bounds.max_y),
            (bounds.min_x, bounds.max_y),
            (bounds.min_x, bounds.min_y),
        ] {
            push_feed(tp, Vec3::new(x, y, z), params.feed, layer, axis);
        }
        push_rapid(tp, Vec3::new(bounds.min_x, bounds.min_y, clear_z), layer, axis);
        return;
    }

    for region in &regions {
        // Outer wall: tool center inside material.
        let outer = offset_polygon(&region.outer, -inset, z);
        emit_closed_profile(tp, &outer, params.feed, layer, axis, clear_z);
        // Hole walls: expand CCW hole ring into solid (tool center in material).
        for hole in &region.holes {
            let wall = offset_polygon(hole, inset, z);
            emit_closed_profile(tp, &wall, params.feed, layer, axis, clear_z);
        }
    }
}

fn emit_closed_profile(tp: &mut Toolpath, contour: &[Vec3], feed: f64, layer: Option<u32>, axis: Vec3, clear_z: f64) {
    if contour.len() < 3 {
        return;
    }
    let Some(first) = contour.first() else { return };
    push_rapid(tp, Vec3::new(first.x, first.y, clear_z), layer, axis);
    push_feed(tp, *first, feed, layer, axis);
    for pt in contour.iter().skip(1) {
        push_feed(tp, *pt, feed, layer, axis);
    }
    push_feed(tp, *first, feed, layer, axis);
    push_rapid(tp, Vec3::new(first.x, first.y, clear_z), layer, axis);
}
