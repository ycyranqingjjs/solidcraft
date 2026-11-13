//! As-built stock via height field (deposit inflate / mill carve).

use serde::{Deserialize, Serialize};
use solidcore_record::Vec3;
use solidcraft_geom::Aabb3;

use crate::toolpath::{MoveKind, Toolpath};

/// Uniform XY height field over an AABB footprint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AsBuiltStock {
    pub bounds: Aabb3,
    pub nx: usize,
    pub ny: usize,
    /// Height above `bounds.min.z` per cell (row-major y, then x).
    pub heights: Vec<f64>,
    #[serde(default)]
    pub schema_version: u32,
}

impl Default for AsBuiltStock {
    fn default() -> Self {
        // Finite placeholder — Aabb3::EMPTY uses ±inf and does not round-trip via JSON.
        AsBuiltStock {
            bounds: Aabb3 {
                min: Vec3::new(0.0, 0.0, 0.0),
                max: Vec3::new(0.0, 0.0, 0.0),
            },
            nx: 0,
            ny: 0,
            heights: Vec::new(),
            schema_version: 1,
        }
    }
}

impl AsBuiltStock {
    pub fn from_aabb(bounds: Aabb3, cell: f64) -> Self {
        if bounds.is_empty() || !(cell.is_finite() && cell > 0.0) {
            return Self::default();
        }
        let sx = (bounds.max.x - bounds.min.x).max(cell);
        let sy = (bounds.max.y - bounds.min.y).max(cell);
        let nx = ((sx / cell).ceil() as usize).clamp(4, 256);
        let ny = ((sy / cell).ceil() as usize).clamp(4, 256);
        AsBuiltStock {
            bounds,
            nx,
            ny,
            heights: vec![0.0; nx * ny],
            schema_version: 1,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.nx == 0 || self.ny == 0 || self.bounds.is_empty()
    }

    fn idx(&self, ix: usize, iy: usize) -> usize {
        iy * self.nx + ix
    }

    fn cell_size(&self) -> (f64, f64) {
        let dx = (self.bounds.max.x - self.bounds.min.x) / self.nx as f64;
        let dy = (self.bounds.max.y - self.bounds.min.y) / self.ny as f64;
        (dx.max(1e-9), dy.max(1e-9))
    }

    fn grid_xy(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        if self.is_empty() {
            return None;
        }
        let (dx, dy) = self.cell_size();
        let ix = ((x - self.bounds.min.x) / dx).floor() as isize;
        let iy = ((y - self.bounds.min.y) / dy).floor() as isize;
        if ix < 0 || iy < 0 || ix as usize >= self.nx || iy as usize >= self.ny {
            return None;
        }
        Some((ix as usize, iy as usize))
    }

    pub fn height_at(&self, x: f64, y: f64) -> f64 {
        let Some((ix, iy)) = self.grid_xy(x, y) else {
            return self.bounds.min.z;
        };
        self.bounds.min.z + self.heights[self.idx(ix, iy)]
    }

    pub fn envelope(&self) -> Aabb3 {
        if self.is_empty() {
            return Aabb3::EMPTY;
        }
        let mut max_h = 0.0_f64;
        for h in &self.heights {
            max_h = max_h.max(*h);
        }
        if max_h <= 1e-9 {
            return Aabb3::EMPTY;
        }
        Aabb3 {
            min: self.bounds.min,
            max: Vec3::new(self.bounds.max.x, self.bounds.max.y, self.bounds.min.z + max_h),
        }
    }

    /// Raise cells under deposit waypoints by bead radius / layer height.
    pub fn apply_deposit(&mut self, tp: &Toolpath, bead_radius: f64, layer_height: f64) {
        if self.is_empty() {
            return;
        }
        let r = bead_radius.max(0.5);
        let dh = layer_height.max(0.1);
        let (dx, dy) = self.cell_size();
        let irx = ((r / dx).ceil() as isize).max(1);
        let iry = ((r / dy).ceil() as isize).max(1);
        for w in &tp.points {
            if w.kind != MoveKind::Deposit {
                continue;
            }
            let Some((cx, cy)) = self.grid_xy(w.p.x, w.p.y) else { continue };
            let target = (w.p.z - self.bounds.min.z + dh * 0.5).max(0.0);
            for oy in -iry..=iry {
                for ox in -irx..=irx {
                    let ix = cx as isize + ox;
                    let iy = cy as isize + oy;
                    if ix < 0 || iy < 0 || ix as usize >= self.nx || iy as usize >= self.ny {
                        continue;
                    }
                    let px = self.bounds.min.x + (ix as f64 + 0.5) * dx;
                    let py = self.bounds.min.y + (iy as f64 + 0.5) * dy;
                    if (px - w.p.x).hypot(py - w.p.y) > r {
                        continue;
                    }
                    let i = self.idx(ix as usize, iy as usize);
                    self.heights[i] = self.heights[i].max(target);
                }
            }
        }
    }

    /// Carve feed moves with a cylindrical tool (height field subtract).
    pub fn apply_mill(&mut self, tp: &Toolpath, tool_radius: f64) {
        if self.is_empty() {
            return;
        }
        let r = tool_radius.max(0.1);
        let (dx, dy) = self.cell_size();
        let irx = ((r / dx).ceil() as isize).max(1);
        let iry = ((r / dy).ceil() as isize).max(1);
        for w in &tp.points {
            if w.kind != MoveKind::Feed {
                continue;
            }
            let Some((cx, cy)) = self.grid_xy(w.p.x, w.p.y) else { continue };
            let cut = (w.p.z - self.bounds.min.z).max(0.0);
            for oy in -iry..=iry {
                for ox in -irx..=irx {
                    let ix = cx as isize + ox;
                    let iy = cy as isize + oy;
                    if ix < 0 || iy < 0 || ix as usize >= self.nx || iy as usize >= self.ny {
                        continue;
                    }
                    let px = self.bounds.min.x + (ix as f64 + 0.5) * dx;
                    let py = self.bounds.min.y + (iy as f64 + 0.5) * dy;
                    if (px - w.p.x).hypot(py - w.p.y) > r {
                        continue;
                    }
                    let i = self.idx(ix as usize, iy as usize);
                    if self.heights[i] > cut {
                        self.heights[i] = cut;
                    }
                }
            }
        }
    }

    /// Sampled volume estimate (mm³).
    pub fn volume(&self) -> f64 {
        if self.is_empty() {
            return 0.0;
        }
        let (dx, dy) = self.cell_size();
        let mut v = 0.0;
        for h in &self.heights {
            v += h.max(0.0) * dx * dy;
        }
        v
    }

    pub fn rebuild_from_toolpaths(&mut self, deposits: &[&Toolpath], mills: &[&Toolpath], bead_r: f64, layer_h: f64, tool_r: f64) {
        if self.is_empty() {
            return;
        }
        for h in &mut self.heights {
            *h = 0.0;
        }
        for tp in deposits {
            self.apply_deposit(tp, bead_r, layer_h);
        }
        for tp in mills {
            self.apply_mill(tp, tool_r);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::toolpath::MoveKind;

    #[test]
    fn deposit_raises_height() {
        let b = Aabb3 { min: Vec3::new(0.0, 0.0, 0.0), max: Vec3::new(20.0, 20.0, 10.0) };
        let mut stock = AsBuiltStock::from_aabb(b, 2.0);
        let mut tp = Toolpath::default();
        tp.push(Vec3::new(10.0, 10.0, 2.0), MoveKind::Deposit, 100.0, Some(0));
        stock.apply_deposit(&tp, 2.0, 2.0);
        assert!(stock.height_at(10.0, 10.0) > 1.0);
        assert!(stock.volume() > 0.0);
    }
}
