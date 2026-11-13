//! REST / intermediate mill: only clear as-built material inside the region (shrink stock by allowance).

use solidcore_record::Vec3;
use solidcraft_geom::{Aabb3, Mesh};

use crate::ops::pocket::pocket_clear;
use crate::setup::OpParams;
use crate::slice::{SliceBounds, slice_bounds};
use crate::toolpath::Toolpath;
use crate::{CamError, Result};

/// Rough only where `prior` (as-built) exists; leave `allowance` on the design envelope.
pub fn rest_rough(
    setup_stock: Aabb3,
    prior: Option<Aabb3>,
    mesh: Option<&Mesh>,
    params: &OpParams,
    axis: Vec3,
) -> Result<Toolpath> {
    let Some(as_built) = prior.filter(|e| !e.is_empty()) else {
        return Err(CamError::msg("REST mill requires prior as-built envelope"));
    };
    let mut region = as_built;
    if let Some(zmin) = params.region_z_min {
        region.min.z = region.min.z.max(zmin);
    }
    if let Some(zmax) = params.region_z_max {
        region.max.z = region.max.z.min(zmax);
    }
    // Do not cut below design stock floor or outside XY of setup.
    region.min.x = region.min.x.max(setup_stock.min.x);
    region.max.x = region.max.x.min(setup_stock.max.x);
    region.min.y = region.min.y.max(setup_stock.min.y);
    region.max.y = region.max.y.min(setup_stock.max.y);
    region.min.z = region.min.z.max(setup_stock.min.z);

    let inset = params.tool_diameter * 0.5 + params.allowance.max(0.0);
    let stepdown = params.stepdown.max(0.1);
    let clear_z = region.max.z + params.clear_z.max(0.0);
    let bottom = (region.min.z + params.allowance.max(0.0)).min(region.max.z);
    let mut tp = Toolpath::default();
    let mut levels = Vec::new();
    let mut z = region.max.z - stepdown;
    while z > bottom + 1e-6 {
        levels.push(z);
        z -= stepdown;
    }
    levels.push(bottom);
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-6);

    for (pass, &zlev) in levels.iter().enumerate() {
        let b = if let Some(mesh) = mesh {
            slice_bounds(mesh, zlev)
                .and_then(|sb| sb.inset(inset))
                .or_else(|| SliceBounds::from_aabb(region, zlev).and_then(|sb| sb.inset(inset)))
        } else {
            SliceBounds::from_aabb(region, zlev).and_then(|sb| sb.inset(inset))
        };
        let Some(b) = b else { continue };
        let layer = Some(pass as u32);
        pocket_clear(&mut tp, mesh, b, zlev, params, layer, axis, clear_z, true);
    }
    if tp.is_empty() {
        return Err(CamError::msg("REST mill produced no passes"));
    }
    Ok(tp)
}
