//! Contour / profile finish pass.

use solidcore_record::Vec3;
use solidcraft_geom::Mesh;

use crate::ops::{push_feed, push_rapid};
use crate::setup::OpParams;
use crate::slice::{offset_polygon, slice_contour};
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
    let contour = if let Some(mesh) = mesh {
        let raw = slice_contour(mesh, z);
        if raw.len() >= 3 {
            offset_polygon(&raw, -inset, z)
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };
    push_rapid(tp, Vec3::new(bounds.min_x, bounds.min_y, clear_z), layer, axis);
    if contour.len() >= 3 {
        if let Some(first) = contour.first() {
            push_rapid(tp, Vec3::new(first.x, first.y, clear_z), layer, axis);
            push_feed(tp, *first, params.feed, layer, axis);
        }
        for pt in contour.iter().skip(1) {
            push_feed(tp, *pt, params.feed, layer, axis);
        }
        if let Some(first) = contour.first() {
            push_feed(tp, *first, params.feed, layer, axis);
        }
        push_rapid(tp, Vec3::new(contour[0].x, contour[0].y, clear_z), layer, axis);
    } else {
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
    }
}
