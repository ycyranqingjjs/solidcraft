//! Pocket / area clear with zigzag + optional contour (FreeCAD Path–style islands).

use solidcore_record::Vec3;
use solidcraft_geom::Mesh;

use crate::ops::{push_feed, push_rapid, zigzag_fill, zigzag_fill_clipped};
use crate::setup::OpParams;
use crate::slice::{SliceBounds, SliceRegion, offset_polygon, slice_regions};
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
    let inset = params.tool_diameter * 0.5 + params.allowance.max(0.0);

    let regions = mesh.map(|m| slice_regions(m, z)).unwrap_or_default();
    if regions.is_empty() {
        push_rapid(tp, Vec3::new(b.min_x, b.min_y, clear_z), layer, axis);
        push_feed(tp, Vec3::new(b.min_x, b.min_y, z), params.feed, layer, axis);
        zigzag_fill(tp, b, z, step, params.feed, layer, axis);
        push_rapid(tp, Vec3::new(b.min_x, b.max_y, clear_z), layer, axis);
        return;
    }

    for region in &regions {
        pocket_region(tp, region, z, params, layer, axis, clear_z, step, inset, with_contour);
    }
}

fn pocket_region(
    tp: &mut Toolpath,
    region: &SliceRegion,
    z: f64,
    params: &OpParams,
    layer: Option<u32>,
    axis: Vec3,
    clear_z: f64,
    step: f64,
    inset: f64,
    with_contour: bool,
) {
    // Tool center stays inside material: inset outer, expand holes into solid.
    let outer = offset_polygon(&region.outer, -inset, z);
    if outer.len() < 3 {
        return;
    }
    let mut holes = Vec::new();
    for hole in &region.holes {
        let h = offset_polygon(hole, inset, z);
        if h.len() >= 3 {
            holes.push(h);
        }
    }
    let fill = SliceRegion { outer: outer.clone(), holes: holes.clone(), z };
    let Some(b) = fill.bounds().and_then(|sb| sb.inset(step * 0.2)) else {
        return;
    };

    if let Some(first) = outer.first() {
        push_rapid(tp, Vec3::new(first.x, first.y, clear_z), layer, axis);
        push_feed(tp, *first, params.feed, layer, axis);
    }

    if with_contour {
        for pt in &outer {
            push_feed(tp, *pt, params.feed, layer, axis);
        }
        if let Some(first) = outer.first() {
            push_feed(tp, *first, params.feed, layer, axis);
        }
        for hole in &holes {
            if let Some(first) = hole.first() {
                push_rapid(tp, Vec3::new(first.x, first.y, clear_z), layer, axis);
                push_feed(tp, *first, params.feed, layer, axis);
            }
            for pt in hole {
                push_feed(tp, *pt, params.feed, layer, axis);
            }
            if let Some(first) = hole.first() {
                push_feed(tp, *first, params.feed, layer, axis);
            }
        }
    }

    zigzag_fill_clipped(tp, &fill, b, z, step, params.feed, layer, axis, clear_z);
    if let Some(first) = outer.first() {
        push_rapid(tp, Vec3::new(first.x, first.y, clear_z), layer, axis);
    }
}
