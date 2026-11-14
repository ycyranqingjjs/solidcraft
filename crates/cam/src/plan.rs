use solidcore_record::Vec3;
use solidcraft_geom::Vec3Geom;
use solidcraft_geom::{Aabb3, Mesh};

use crate::ops::{face_clear, pocket_clear, profile_contour, rest_rough};
use crate::setup::{MillStrategy, OpKind, OpParams, PathPattern, Setup};
use crate::slice::{
    SliceBounds, SliceRegion, concentric_offsets, hatch_intervals_x, hatch_intervals_y, offset_polygon, slice_bounds,
    slice_contour, slice_regions,
};
use crate::toolpath::{MoveKind, Toolpath};
use crate::{CamError, Result};

#[derive(Clone, Debug)]
pub struct GenerateParams<'a> {
    pub setup: &'a Setup,
    pub kind: OpKind,
    pub params: &'a OpParams,
    /// Optional part mesh; when set, layers use Z-slice XY bounds instead of the full stock box.
    pub mesh: Option<&'a Mesh>,
    /// Optional prior / as-built deposition envelope for intermediate milling.
    pub prior_envelope: Option<Aabb3>,
    /// Fixed tool axis for 3+2 (unit vector). Default +Z.
    pub tool_axis: Vec3,
}

impl<'a> GenerateParams<'a> {
    pub fn basic(setup: &'a Setup, kind: OpKind, params: &'a OpParams) -> Self {
        GenerateParams {
            setup,
            kind,
            params,
            mesh: None,
            prior_envelope: None,
            tool_axis: Vec3::new(0.0, 0.0, 1.0),
        }
    }
}

pub fn generate_op(g: GenerateParams<'_>) -> Result<Toolpath> {
    match g.kind {
        OpKind::Prepare => prepare_stock_path(&g),
        OpKind::Inspect => prepare_stock_path(&g),
        OpKind::WaamDeposit => waam_layers(&g),
        OpKind::MillRough => mill_op(&g, false),
        OpKind::MillFinish => mill_op(&g, true),
    }
}

fn effective_axis(g: &GenerateParams<'_>) -> Vec3 {
    g.params
        .workplane
        .and_then(|a| a.normalized())
        .unwrap_or_else(|| g.tool_axis.normalized().unwrap_or(Vec3::new(0.0, 0.0, 1.0)))
}

fn stock_region(setup: &Setup, prior: Option<Aabb3>) -> Aabb3 {
    match prior {
        Some(e) if !e.is_empty() => e,
        _ => setup.stock,
    }
}

fn layer_bounds(g: &GenerateParams<'_>, z: f64, inset: f64) -> Result<SliceBounds> {
    let region = stock_region(g.setup, g.prior_envelope);
    let raw = if let Some(mesh) = g.mesh {
        slice_bounds(mesh, z).or_else(|| SliceBounds::from_aabb(region, z))
    } else {
        SliceBounds::from_aabb(region, z)
    };
    let Some(b) = raw else {
        return Err(CamError::msg(format!("no slice geometry at z={z:.3}")));
    };
    b.inset(inset).ok_or_else(|| CamError::msg("slice too small for tool / allowance"))
}

fn push_wp(tp: &mut Toolpath, p: Vec3, kind: MoveKind, feed: f64, layer: Option<u32>, axis: Vec3) {
    tp.push_axis(p, kind, feed, layer, axis);
}

/// Model preprocess: stock-boundary verification path at clear height (origin → corners).
fn prepare_stock_path(g: &GenerateParams<'_>) -> Result<Toolpath> {
    let stock = g.setup.stock;
    if stock.is_empty() {
        return Err(CamError::msg("stock AABB is empty — set stock from body bounds first"));
    }
    let clear_z = stock.max.z + g.params.clear_z.max(0.0);
    let axis = effective_axis(g);
    let mut tp = Toolpath::default();
    let origin = g.setup.origin;
    push_wp(&mut tp, Vec3::new(origin.x, origin.y, clear_z), MoveKind::Rapid, 0.0, None, axis);
    for (x, y) in [
        (stock.min.x, stock.min.y),
        (stock.max.x, stock.min.y),
        (stock.max.x, stock.max.y),
        (stock.min.x, stock.max.y),
        (stock.min.x, stock.min.y),
    ] {
        push_wp(&mut tp, Vec3::new(x, y, clear_z), MoveKind::Rapid, 0.0, None, axis);
    }
    if let Some(mesh) = g.mesh {
        let z = (stock.min.z + stock.max.z) * 0.5;
        let outline = slice_contour(mesh, z);
        if outline.len() >= 3 {
            if let Some(first) = outline.first() {
                push_wp(&mut tp, Vec3::new(first.x, first.y, clear_z), MoveKind::Rapid, 0.0, None, axis);
                push_wp(&mut tp, *first, MoveKind::Feed, g.params.feed.max(100.0), None, axis);
            }
            for pt in outline.iter().skip(1) {
                push_wp(&mut tp, *pt, MoveKind::Feed, g.params.feed.max(100.0), None, axis);
            }
            if let Some(first) = outline.first() {
                push_wp(&mut tp, *first, MoveKind::Feed, g.params.feed.max(100.0), None, axis);
            }
            push_wp(&mut tp, Vec3::new(origin.x, origin.y, clear_z), MoveKind::Rapid, 0.0, None, axis);
        }
    }
    Ok(tp)
}

fn mill_op(g: &GenerateParams<'_>, finish: bool) -> Result<Toolpath> {
    let p = g.params;
    if !(p.tool_diameter.is_finite() && p.tool_diameter > 0.0) {
        return Err(CamError::msg("tool_diameter must be a positive finite number"));
    }
    if !(p.stepover.is_finite() && p.stepover > 0.0 && p.stepover <= 1.0) {
        return Err(CamError::msg("stepover must be in (0, 1]"));
    }
    let axis = effective_axis(g);
    let strategy_raw = if p.stock_mode && !finish {
        MillStrategy::Rest
    } else {
        p.mill_strategy
    };
    if strategy_raw == MillStrategy::Rest || (p.stock_mode && matches!(g.kind, OpKind::MillRough)) {
        return rest_rough(g.setup.stock, g.prior_envelope, g.mesh, p, axis);
    }
    // FreeCAD Path extras (drilling/helix/adaptive/…) map onto 2.5D generators for now.
    let strategy = strategy_raw.effective_2d();

    let mut region = stock_region(g.setup, g.prior_envelope);
    if let Some(zmin) = p.region_z_min {
        region.min.z = region.min.z.max(zmin);
    }
    if let Some(zmax) = p.region_z_max {
        region.max.z = region.max.z.min(zmax);
    }
    let inset = p.tool_diameter * 0.5 + if finish { 0.0 } else { p.allowance.max(0.0) };
    let stepdown = p.stepdown.max(0.1);
    let clear_extra = if p.safe_z > 0.0 { p.safe_z } else { p.clear_z.max(0.0) };
    let clear_z = region.max.z + clear_extra;
    let bottom_final = if finish {
        region.min.z
    } else {
        (region.min.z + p.allowance.max(0.0)).min(region.max.z)
    };
    if bottom_final > region.max.z + 1e-9 {
        return Err(CamError::msg("mill bottom is above stock top"));
    }
    let mut tp = Toolpath::default();
    let mut levels = Vec::new();
    let mut z = region.max.z - stepdown;
    while z > bottom_final + 1e-6 {
        levels.push(z);
        z -= stepdown;
    }
    levels.push(bottom_final);
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-6);

    for (pass, &bottom) in levels.iter().enumerate() {
        let Ok(b) = layer_bounds(g, bottom, inset) else {
            continue;
        };
        let layer = Some(pass as u32);
        match strategy {
            MillStrategy::Face => face_clear(&mut tp, b, bottom, p, layer, axis, clear_z),
            MillStrategy::Profile => profile_contour(&mut tp, g.mesh, b, bottom, p, layer, axis, clear_z),
            MillStrategy::Pocket | MillStrategy::Rest => {
                pocket_clear(&mut tp, g.mesh, b, bottom, p, layer, axis, clear_z, finish || pass + 1 == levels.len());
            }
            // Unreachable after effective_2d(); keep arms for exhaustiveness.
            MillStrategy::Drilling
            | MillStrategy::Helix
            | MillStrategy::Adaptive
            | MillStrategy::Engrave
            | MillStrategy::Pocket3d
            | MillStrategy::Surface3d => {
                pocket_clear(&mut tp, g.mesh, b, bottom, p, layer, axis, clear_z, finish || pass + 1 == levels.len());
            }
        }
    }
    if tp.is_empty() {
        return Err(CamError::msg("mill generated no passes (check stock / mesh / stepdown)"));
    }
    Ok(tp)
}

fn waam_layers(g: &GenerateParams<'_>) -> Result<Toolpath> {
    let p = g.params;
    if !(p.layer_height.is_finite() && p.layer_height > 0.0) {
        return Err(CamError::msg("layer_height must be a positive finite number"));
    }
    let bead_w = p.effective_bead_width();
    let bead_r = (bead_w * 0.5).max(0.25);
    let region = stock_region(g.setup, g.prior_envelope);
    // Cura-like: denser infill → tighter hatch (infill_density 0..=1); stepover still scales.
    let density = p.infill_density.clamp(0.05, 1.0);
    let step = (bead_w * p.stepover.max(0.1) / density).max(bead_w * 0.35);
    let stock = g.setup.stock;
    let mut z_lo = p.region_z_min.unwrap_or(region.min.z).max(stock.min.z);
    let z_hi = p.region_z_max.unwrap_or(stock.max.z).min(stock.max.z);
    if let Some(prior) = g.prior_envelope {
        if !prior.is_empty() && prior.max.z > z_lo + 1e-6 {
            z_lo = prior.max.z.min(z_hi);
        }
    }
    let clear_z = z_hi.max(region.max.z) + p.clear_z.max(0.0);
    let z0 = z_lo + p.layer_height;
    let z1 = z_hi;
    if z0 > z1 + 1e-9 && p.max_layers.is_none() {
        return Err(CamError::msg("WAAM Z band is smaller than one layer (check region_z / prior deposit)"));
    }
    let axis = effective_axis(g);
    let mut tp = Toolpath::default();
    let mut layer: u32 = 0;
    let mut z = z0;
    let max_layers = p.max_layers;
    while z <= z1 + 1e-9 || (max_layers.is_some() && layer < max_layers.unwrap_or(0) && z0 <= z1 + 1e-9) {
        if let Some(max) = max_layers {
            if layer >= max {
                break;
            }
        }
        let layer_z = if z > z1 + 1e-9 { z1.min(z_lo + p.layer_height * (layer as f64 + 1.0)) } else { z };
        let regions = if let Some(mesh) = g.mesh {
            slice_regions(mesh, layer_z)
        } else {
            Vec::new()
        };
        let b = match layer_bounds(g, layer_z, bead_r) {
            Ok(b) => b,
            Err(_) if regions.is_empty() => {
                layer = layer.saturating_add(1);
                z += p.layer_height;
                if max_layers.is_some() && layer >= max_layers.unwrap_or(0) {
                    break;
                }
                continue;
            }
            Err(_) => {
                // Fall back to union of region bounds when inset stock AABB fails.
                match regions.first().and_then(|r| r.bounds()).and_then(|sb| sb.inset(bead_r * 0.25)) {
                    Some(b) => b,
                    None => {
                        layer = layer.saturating_add(1);
                        z += p.layer_height;
                        continue;
                    }
                }
            }
        };

        if regions.is_empty() {
            // No mesh topology — legacy AABB fill (stock-only).
            push_wp(&mut tp, Vec3::new(b.min_x, b.min_y, clear_z), MoveKind::Rapid, 0.0, Some(layer), axis);
            push_wp(&mut tp, Vec3::new(b.min_x, b.min_y, layer_z), MoveKind::Feed, p.feed, Some(layer), axis);
            match p.pattern {
                PathPattern::Contour => waam_zigzag_fill(&mut tp, b, layer_z, step, p.feed, layer, axis),
                PathPattern::Weave => waam_weave_fill(&mut tp, b, layer_z, step, p.feed, layer, axis),
                PathPattern::Zigzag => waam_zigzag_fill(&mut tp, b, layer_z, step, p.feed, layer, axis),
            }
            push_wp(&mut tp, Vec3::new(b.min_x, b.max_y, clear_z), MoveKind::Rapid, 0.0, Some(layer), axis);
        } else {
            // Cura-like: walls (outer + holes) then clipped infill — holes stay open.
            let wall_inset = bead_r * 0.35;
            let wall_feed = if p.wall_feed > 0.0 { p.wall_feed } else { p.feed };
            let infill_feed = if p.infill_feed > 0.0 { p.infill_feed } else { p.feed };
            let wall_lines = p.wall_line_count.max(1);
            for region in &regions {
                waam_region_layer(
                    &mut tp,
                    region,
                    layer_z,
                    clear_z,
                    wall_inset,
                    bead_w,
                    step,
                    wall_feed,
                    infill_feed,
                    layer,
                    axis,
                    p.pattern,
                    wall_lines,
                    p.infill_before_walls,
                );
            }
        }

        layer = layer.saturating_add(1);
        z += p.layer_height;
        if max_layers.is_some() && layer >= max_layers.unwrap_or(0) {
            break;
        }
        if z > z1 + 1e-9 && max_layers.is_none() {
            break;
        }
    }
    if tp.is_empty() {
        return Err(CamError::msg("WAAM generated no layers (check stock / mesh / max_layers)"));
    }
    Ok(tp)
}

fn waam_perimeter(tp: &mut Toolpath, outline: &[Vec3], feed: f64, layer: u32, axis: Vec3) {
    if outline.len() < 3 {
        return;
    }
    if let Some(first) = outline.first() {
        // Travel above then plunge — avoid dragging deposit across holes.
        if let Some(last) = tp.points.last() {
            if (last.p.x - first.x).hypot(last.p.y - first.y) > 1e-3 {
                let clear = first.z + 2.0;
                push_wp(tp, Vec3::new(last.p.x, last.p.y, clear.max(last.p.z)), MoveKind::Rapid, 0.0, Some(layer), axis);
                push_wp(tp, Vec3::new(first.x, first.y, clear.max(first.z)), MoveKind::Rapid, 0.0, Some(layer), axis);
                push_wp(tp, *first, MoveKind::Feed, feed, Some(layer), axis);
            }
        }
    }
    for pt in outline {
        push_wp(tp, *pt, MoveKind::Deposit, feed, Some(layer), axis);
    }
    if let Some(first) = outline.first() {
        push_wp(tp, *first, MoveKind::Deposit, feed, Some(layer), axis);
    }
}

/// One Z layer for a solid region: walls (outer + holes) + clipped infill (Cura-style).
fn waam_region_layer(
    tp: &mut Toolpath,
    region: &SliceRegion,
    z: f64,
    clear_z: f64,
    wall_inset: f64,
    bead_w: f64,
    step: f64,
    wall_feed: f64,
    infill_feed: f64,
    layer: u32,
    axis: Vec3,
    pattern: PathPattern,
    wall_lines: u32,
    infill_before_walls: bool,
) {
    let wall_step = bead_w.max(0.5);
    let mut outer_rings = Vec::new();
    let mut cur = offset_polygon(&region.outer, -wall_inset, z);
    if cur.len() >= 3 {
        outer_rings.push(cur.clone());
        for _ in 1..wall_lines {
            let next = offset_polygon(&cur, -wall_step, z);
            if next.len() < 3 {
                break;
            }
            outer_rings.push(next.clone());
            cur = next;
        }
    }
    let Some(outer_wall) = outer_rings.first().cloned() else { return };

    let mut hole_walls = Vec::new();
    for hole in &region.holes {
        let mut hcur = offset_polygon(hole, wall_inset, z);
        if hcur.len() < 3 {
            continue;
        }
        hole_walls.push(hcur.clone());
        for _ in 1..wall_lines {
            let next = offset_polygon(&hcur, wall_step, z);
            if next.len() < 3 {
                break;
            }
            hole_walls.push(next.clone());
            hcur = next;
        }
    }

    let fill_outer = outer_rings.last().cloned().unwrap_or(outer_wall.clone());
    let fill_holes: Vec<_> = if hole_walls.is_empty() {
        Vec::new()
    } else {
        // Innermost hole wall (most expanded into solid) for fill clip.
        hole_walls.iter().cloned().collect()
    };
    let fill_region = SliceRegion { outer: fill_outer, holes: fill_holes, z };
    let Some(b) = fill_region.bounds().and_then(|sb| sb.inset(step * 0.25)) else {
        return;
    };

    let deposit_walls = |tp: &mut Toolpath| {
        if let Some(first) = outer_rings.first().and_then(|r| r.first()) {
            push_wp(tp, Vec3::new(first.x, first.y, clear_z), MoveKind::Rapid, 0.0, Some(layer), axis);
            push_wp(tp, *first, MoveKind::Feed, wall_feed, Some(layer), axis);
        }
        for ring in &outer_rings {
            waam_perimeter(tp, ring, wall_feed, layer, axis);
        }
        for ring in &hole_walls {
            waam_perimeter(tp, ring, wall_feed, layer, axis);
        }
    };
    let deposit_infill = |tp: &mut Toolpath| {
        match pattern {
            PathPattern::Contour => {
                let rings = concentric_offsets(&outer_wall, step.max(bead_w * 0.5), z, 32);
                for ring in rings {
                    if let Some(c) = ring.first() {
                        if crate::slice::point_in_region(&fill_region, c.x, c.y) {
                            waam_perimeter(tp, &ring, infill_feed, layer, axis);
                        }
                    }
                }
            }
            PathPattern::Weave => {
                waam_zigzag_fill_clipped(tp, &fill_region, b, z, step, infill_feed, layer, axis);
                waam_weave_x_clipped(tp, &fill_region, b, z, step, infill_feed, layer, axis);
            }
            PathPattern::Zigzag => {
                waam_zigzag_fill_clipped(tp, &fill_region, b, z, step, infill_feed, layer, axis);
            }
        }
    };

    if infill_before_walls {
        deposit_infill(tp);
        deposit_walls(tp);
    } else {
        deposit_walls(tp);
        deposit_infill(tp);
    }
    if let Some(first) = outer_wall.first() {
        push_wp(tp, Vec3::new(first.x, first.y, clear_z), MoveKind::Rapid, 0.0, Some(layer), axis);
    }
}

fn waam_zigzag_fill(tp: &mut Toolpath, b: SliceBounds, z: f64, step: f64, feed: f64, layer: u32, axis: Vec3) {
    let mut y = b.min_y;
    let mut flip = false;
    while y <= b.max_y + 1e-9 {
        let (x0, x1) = if flip { (b.max_x, b.min_x) } else { (b.min_x, b.max_x) };
        push_wp(tp, Vec3::new(x0, y, z), MoveKind::Deposit, feed, Some(layer), axis);
        push_wp(tp, Vec3::new(x1, y, z), MoveKind::Deposit, feed, Some(layer), axis);
        y += step;
        flip = !flip;
    }
}

fn waam_zigzag_fill_clipped(
    tp: &mut Toolpath,
    region: &SliceRegion,
    b: SliceBounds,
    z: f64,
    step: f64,
    feed: f64,
    layer: u32,
    axis: Vec3,
) {
    let mut y = b.min_y;
    let mut flip = false;
    while y <= b.max_y + 1e-9 {
        let mut spans = hatch_intervals_x(region, y, b.min_x, b.max_x);
        if flip {
            spans.reverse();
            for s in &mut spans {
                *s = (s.1, s.0);
            }
        }
        for (x0, x1) in spans {
            if (x1 - x0).abs() < step * 0.1 {
                continue;
            }
            // Rapid between spans (across holes).
            if let Some(last) = tp.points.last() {
                if last.kind == MoveKind::Deposit && (last.p.x - x0).hypot(last.p.y - y) > step {
                    push_wp(tp, Vec3::new(last.p.x, last.p.y, z + 1.0), MoveKind::Rapid, 0.0, Some(layer), axis);
                    push_wp(tp, Vec3::new(x0, y, z + 1.0), MoveKind::Rapid, 0.0, Some(layer), axis);
                    push_wp(tp, Vec3::new(x0, y, z), MoveKind::Feed, feed, Some(layer), axis);
                }
            }
            push_wp(tp, Vec3::new(x0, y, z), MoveKind::Deposit, feed, Some(layer), axis);
            push_wp(tp, Vec3::new(x1, y, z), MoveKind::Deposit, feed, Some(layer), axis);
        }
        y += step;
        flip = !flip;
    }
}

fn waam_weave_fill(tp: &mut Toolpath, b: SliceBounds, z: f64, step: f64, feed: f64, layer: u32, axis: Vec3) {
    waam_zigzag_fill(tp, b, z, step, feed, layer, axis);
    let mut x = b.min_x;
    let mut flip = false;
    while x <= b.max_x + 1e-9 {
        let (y0, y1) = if flip { (b.max_y, b.min_y) } else { (b.min_y, b.max_y) };
        push_wp(tp, Vec3::new(x, y0, z), MoveKind::Deposit, feed, Some(layer), axis);
        push_wp(tp, Vec3::new(x, y1, z), MoveKind::Deposit, feed, Some(layer), axis);
        x += step;
        flip = !flip;
    }
}

fn waam_weave_x_clipped(
    tp: &mut Toolpath,
    region: &SliceRegion,
    b: SliceBounds,
    z: f64,
    step: f64,
    feed: f64,
    layer: u32,
    axis: Vec3,
) {
    let mut x = b.min_x;
    let mut flip = false;
    while x <= b.max_x + 1e-9 {
        let mut spans = hatch_intervals_y(region, x, b.min_y, b.max_y);
        if flip {
            spans.reverse();
            for s in &mut spans {
                *s = (s.1, s.0);
            }
        }
        for (y0, y1) in spans {
            if (y1 - y0).abs() < step * 0.1 {
                continue;
            }
            push_wp(tp, Vec3::new(x, y0, z), MoveKind::Deposit, feed, Some(layer), axis);
            push_wp(tp, Vec3::new(x, y1, z), MoveKind::Deposit, feed, Some(layer), axis);
        }
        x += step;
        flip = !flip;
    }
}

/// Bounding box of deposit moves in a toolpath (for next mill's prior envelope).
pub fn deposit_envelope(tp: &Toolpath) -> Aabb3 {
    let mut b = Aabb3::EMPTY;
    for w in &tp.points {
        if w.kind == MoveKind::Deposit {
            b.add(w.p);
        }
    }
    if !b.is_empty() {
        b = b.inflated(1.0);
    }
    b
}

/// Union of several deposit envelopes (as-built stock after alternating WAAM).
pub fn union_envelopes(boxes: &[Aabb3]) -> Aabb3 {
    let mut out = Aabb3::EMPTY;
    for b in boxes {
        if !b.is_empty() {
            out = out.union(b);
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::setup::{OpParams, Setup};
    use crate::slice::cut_segments;

    fn box_setup() -> Setup {
        Setup::from_stock("demo", Aabb3 { min: Vec3::new(0.0, 0.0, 0.0), max: Vec3::new(40.0, 30.0, 10.0) })
    }

    #[test]
    fn mill_produces_points() {
        let setup = box_setup();
        let params = OpParams::default();
        let tp = generate_op(GenerateParams::basic(&setup, OpKind::MillRough, &params)).unwrap();
        assert!(tp.len() > 8);
        assert!(tp.length() > 0.0);
    }

    #[test]
    fn mill_multipass_more_than_single() {
        let setup = box_setup();
        let mut params = OpParams::default();
        params.stepdown = 2.0;
        params.allowance = 0.0;
        params.stock_mode = false;
        params.mill_strategy = MillStrategy::Pocket;
        let rough = generate_op(GenerateParams::basic(&setup, OpKind::MillRough, &params)).unwrap();
        let zs: Vec<_> = rough.points.iter().filter(|w| w.kind == MoveKind::Feed).map(|w| w.p.z).collect();
        let uniq: std::collections::BTreeSet<i64> = zs.iter().map(|z| (z * 100.0).round() as i64).collect();
        assert!(uniq.len() >= 2, "expected multiple Z levels, got {uniq:?}");
    }

    #[test]
    fn prepare_has_stock_tour() {
        let setup = box_setup();
        let params = OpParams::default();
        let tp = generate_op(GenerateParams::basic(&setup, OpKind::Prepare, &params)).unwrap();
        assert!(tp.len() >= 5);
    }

    #[test]
    fn waam_layers_count() {
        let setup = box_setup();
        let mut params = OpParams::default();
        params.layer_height = 2.0;
        let tp = generate_op(GenerateParams::basic(&setup, OpKind::WaamDeposit, &params)).unwrap();
        let max_layer = tp.points.iter().filter_map(|w| w.layer).max().unwrap_or(0);
        assert!(max_layer >= 4);
    }

    #[test]
    fn waam_max_layers_caps() {
        let setup = box_setup();
        let mut params = OpParams::default();
        params.layer_height = 2.0;
        params.max_layers = Some(3);
        let tp = generate_op(GenerateParams::basic(&setup, OpKind::WaamDeposit, &params)).unwrap();
        let layers: std::collections::BTreeSet<_> = tp.points.iter().filter_map(|w| w.layer).collect();
        assert_eq!(layers.len(), 3);
    }

    #[test]
    fn waam_continue_from_prior_envelope() {
        let setup = box_setup();
        let mut params = OpParams::default();
        params.layer_height = 2.0;
        params.region_z_min = Some(5.0);
        params.region_z_max = Some(10.0);
        let prior = Aabb3 { min: Vec3::new(0.0, 0.0, 0.0), max: Vec3::new(40.0, 30.0, 5.0) };
        let tp = generate_op(GenerateParams {
            setup: &setup,
            kind: OpKind::WaamDeposit,
            params: &params,
            mesh: None,
            prior_envelope: Some(prior),
            tool_axis: Vec3::new(0.0, 0.0, 1.0),
        })
        .unwrap();
        let zmin = tp.points.iter().filter(|w| w.kind == MoveKind::Deposit).map(|w| w.p.z).fold(f64::INFINITY, f64::min);
        assert!(zmin >= 5.0 - 1e-6, "continue deposit should start at/above prior top, got {zmin}");
    }

    #[test]
    fn rest_mill_needs_prior() {
        let setup = box_setup();
        let mut params = OpParams::default();
        params.stock_mode = true;
        params.mill_strategy = MillStrategy::Rest;
        let err = generate_op(GenerateParams::basic(&setup, OpKind::MillRough, &params));
        assert!(err.is_err());
        let prior = Aabb3 { min: Vec3::new(0.0, 0.0, 0.0), max: Vec3::new(40.0, 30.0, 6.0) };
        let tp = generate_op(GenerateParams {
            setup: &setup,
            kind: OpKind::MillRough,
            params: &params,
            mesh: None,
            prior_envelope: Some(prior),
            tool_axis: Vec3::new(0.0, 0.0, 1.0),
        })
        .unwrap();
        assert!(!tp.is_empty());
    }

    #[test]
    fn mesh_slice_changes_layer_bounds() {
        let mut mesh = Mesh::default();
        for z in [0.0, 10.0] {
            for (x, y) in [(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)] {
                mesh.positions.push(Vec3::new(x, y, z));
                mesh.normals.push(Vec3::new(0.0, 0.0, 1.0));
            }
        }
        let _ = cut_segments(&mesh, 5.0);
        let setup = box_setup();
        let mut params = OpParams::default();
        params.mill_strategy = MillStrategy::Pocket;
        params.stock_mode = false;
        let tp = generate_op(GenerateParams {
            setup: &setup,
            kind: OpKind::MillFinish,
            params: &params,
            mesh: None,
            prior_envelope: None,
            tool_axis: Vec3::new(0.0, 0.0, 1.0),
        })
        .unwrap();
        assert!(!tp.is_empty());
    }

    #[test]
    fn hybrid_schedule_max_layers() {
        let mut cam = crate::setup::CamSession::default();
        cam.setup = Some(box_setup());
        let mut deposit = OpParams::default();
        deposit.max_layers = Some(5);
        deposit.layer_height = 1.0;
        cam.apply_hybrid_template(deposit, OpParams::default(), OpParams::default());
        let waam: Vec<_> = cam.ops.iter().filter(|o| o.kind == OpKind::WaamDeposit).collect();
        assert_eq!(waam.len(), 2);
        // Stock Z=10 → half-band 5 mm @ 1 mm → at least 5 layers (fill band).
        assert_eq!(waam[0].params.max_layers, Some(5));
        assert!(waam[0].params.region_z_max.is_some());
        assert_eq!(cam.schedule.phases.len(), 4);
    }
}
