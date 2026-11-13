//! Z-plane mesh slicing for layer contours (L1: geom only).

use solidcore_record::Vec3;
use solidcraft_geom::Vec3Geom;
use solidcraft_geom::{Aabb3, Mesh};

/// Axis-aligned XY bounds of the mesh cut at height `z` (plane normal +Z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliceBounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
    pub z: f64,
}

impl SliceBounds {
    pub fn inset(self, by: f64) -> Option<Self> {
        let min_x = self.min_x + by;
        let max_x = self.max_x - by;
        let min_y = self.min_y + by;
        let max_y = self.max_y - by;
        if min_x >= max_x || min_y >= max_y {
            return None;
        }
        Some(SliceBounds { min_x, max_x, min_y, max_y, z: self.z })
    }

    pub fn from_aabb(stock: Aabb3, z: f64) -> Option<Self> {
        if stock.is_empty() {
            return None;
        }
        Some(SliceBounds { min_x: stock.min.x, max_x: stock.max.x, min_y: stock.min.y, max_y: stock.max.y, z })
    }

    pub fn corners(self) -> [Vec3; 4] {
        [
            Vec3::new(self.min_x, self.min_y, self.z),
            Vec3::new(self.max_x, self.min_y, self.z),
            Vec3::new(self.max_x, self.max_y, self.z),
            Vec3::new(self.min_x, self.max_y, self.z),
        ]
    }
}

/// Segments where plane z = constant cuts the mesh.
pub fn cut_segments(mesh: &Mesh, z: f64) -> Vec<(Vec3, Vec3)> {
    let o = Vec3::new(0.0, 0.0, z);
    let n = Vec3::new(0.0, 0.0, 1.0);
    let eps = 1e-4 * (1.0 + mesh.bounds().diagonal());
    let mut out = Vec::new();
    for t in &mesh.triangles {
        cut_triangle(mesh, t, o, n, eps, &mut out);
    }
    out
}

fn cut_triangle(m: &Mesh, t: &[u32; 3], o: Vec3, n: Vec3, eps: f64, out: &mut Vec<(Vec3, Vec3)>) {
    let Some(p) = m.tri(t) else { return };
    let d = [n.dot(p[0] - o), n.dot(p[1] - o), n.dot(p[2] - o)];
    let mut pts = Vec::with_capacity(2);
    for (i, j) in [(0usize, 1usize), (1, 2), (2, 0)] {
        if (d[i] < 0.0) != (d[j] < 0.0) {
            let denom = d[i] - d[j];
            if denom.abs() < 1e-18 {
                continue;
            }
            let s = d[i] / denom;
            pts.push(p[i] + (p[j] - p[i]) * s - n * eps);
        }
    }
    if pts.len() == 2 {
        out.push((pts[0], pts[1]));
    }
}

/// XY bounds of cut segments at `z`. `None` if the plane misses the mesh.
pub fn slice_bounds(mesh: &Mesh, z: f64) -> Option<SliceBounds> {
    let segs = cut_segments(mesh, z);
    if segs.is_empty() {
        return None;
    }
    let mut b = Aabb3::EMPTY;
    for (a, c) in &segs {
        b.add(*a);
        b.add(*c);
    }
    if b.is_empty() {
        return None;
    }
    Some(SliceBounds { min_x: b.min.x, max_x: b.max.x, min_y: b.min.y, max_y: b.max.y, z })
}

/// Ordered contour samples (segment midpoints sorted by angle around centroid) for path following.
pub fn slice_outline(mesh: &Mesh, z: f64) -> Vec<Vec3> {
    let segs = cut_segments(mesh, z);
    if segs.is_empty() {
        return Vec::new();
    }
    let mut mids: Vec<Vec3> = segs.iter().map(|(a, b)| (*a + *b) * 0.5).collect();
    let mut cx = 0.0;
    let mut cy = 0.0;
    for p in &mids {
        cx += p.x;
        cy += p.y;
    }
    let n = mids.len() as f64;
    cx /= n;
    cy /= n;
    mids.sort_by(|a, b| {
        let aa = (a.y - cy).atan2(a.x - cx);
        let bb = (b.y - cy).atan2(b.x - cx);
        aa.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
    });
    mids
}

/// Closed contour from cut segments: chain by nearest endpoint, fall back to angular outline.
pub fn slice_contour(mesh: &Mesh, z: f64) -> Vec<Vec3> {
    let segs = cut_segments(mesh, z);
    if segs.is_empty() {
        return Vec::new();
    }
    if let Some(chain) = chain_segments(&segs) {
        if chain.len() >= 3 {
            return chain;
        }
    }
    slice_outline(mesh, z)
}

fn chain_segments(segs: &[(Vec3, Vec3)]) -> Option<Vec<Vec3>> {
    if segs.is_empty() {
        return None;
    }
    let tol = 1e-3;
    let mut used = vec![false; segs.len()];
    let mut poly = Vec::new();
    let (mut cur, end0) = segs[0];
    used[0] = true;
    poly.push(cur);
    poly.push(end0);
    cur = end0;
    for _ in 0..segs.len() {
        let mut best: Option<(usize, bool, f64)> = None;
        for (i, (a, b)) in segs.iter().enumerate() {
            if used[i] {
                continue;
            }
            let da = (a.x - cur.x).hypot(a.y - cur.y);
            let db = (b.x - cur.x).hypot(b.y - cur.y);
            if da <= tol || db <= tol {
                let (fwd, d) = if da <= db { (true, da) } else { (false, db) };
                if best.map(|(_, _, bd)| d < bd).unwrap_or(true) {
                    best = Some((i, fwd, d));
                }
            }
        }
        let Some((i, fwd, _)) = best else { break };
        used[i] = true;
        let (a, b) = segs[i];
        let next = if fwd { b } else { a };
        poly.push(next);
        cur = next;
    }
    if poly.len() < 3 {
        return None;
    }
    Some(poly)
}

/// Shrink polygon toward its XY centroid by `inset` (mm). Drops points that collapse.
pub fn offset_toward_centroid(poly: &[Vec3], inset: f64, z: f64) -> Vec<Vec3> {
    offset_polygon(poly, -inset.abs(), z)
}

fn signed_area_xy(poly: &[Vec3]) -> f64 {
    if poly.len() < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        a += p.x * q.y - q.x * p.y;
    }
    a * 0.5
}

/// Edge-normal polygon offset. Positive `delta` expands outward (CCW), negative insets.
/// Falls back to centroid shrink when the offset collapses.
pub fn offset_polygon(poly: &[Vec3], delta: f64, z: f64) -> Vec<Vec3> {
    if poly.len() < 3 || !delta.is_finite() {
        return poly.iter().map(|p| Vec3::new(p.x, p.y, z)).collect();
    }
    if delta.abs() < 1e-12 {
        return poly.iter().map(|p| Vec3::new(p.x, p.y, z)).collect();
    }
    // Ensure CCW so positive delta expands.
    let mut pts: Vec<Vec3> = poly.iter().map(|p| Vec3::new(p.x, p.y, z)).collect();
    if signed_area_xy(&pts) < 0.0 {
        pts.reverse();
    }
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let cur = pts[i];
        let next = pts[(i + 1) % n];
        let e1x = cur.x - prev.x;
        let e1y = cur.y - prev.y;
        let e2x = next.x - cur.x;
        let e2y = next.y - cur.y;
        let l1 = e1x.hypot(e1y);
        let l2 = e2x.hypot(e2y);
        if l1 < 1e-12 || l2 < 1e-12 {
            continue;
        }
        // Outward normals (left of directed edges for CCW).
        let n1x = -e1y / l1;
        let n1y = e1x / l1;
        let n2x = -e2y / l2;
        let n2y = e2x / l2;
        let bx = n1x + n2x;
        let by = n1y + n2y;
        let bl = bx.hypot(by);
        let (ox, oy) = if bl > 1e-9 {
            // Miter: scale so projection on n1 equals delta.
            let m = delta / (bx / bl * n1x + by / bl * n1y).abs().max(0.2);
            let m = m.clamp(-10.0 * delta.abs(), 10.0 * delta.abs());
            (bx / bl * m, by / bl * m)
        } else {
            (n1x * delta, n1y * delta)
        };
        out.push(Vec3::new(cur.x + ox, cur.y + oy, z));
    }
    if out.len() < 3 {
        // Centroid fallback (inset only).
        let inset = -delta.min(0.0);
        if inset <= 0.0 {
            return pts;
        }
        let mut cx = 0.0;
        let mut cy = 0.0;
        for p in &pts {
            cx += p.x;
            cy += p.y;
        }
        let inv = 1.0 / pts.len() as f64;
        cx *= inv;
        cy *= inv;
        let mut fb = Vec::new();
        for p in &pts {
            let dx = p.x - cx;
            let dy = p.y - cy;
            let r = dx.hypot(dy);
            if r <= inset + 1e-9 {
                continue;
            }
            let s = (r - inset) / r;
            fb.push(Vec3::new(cx + dx * s, cy + dy * s, z));
        }
        if fb.len() >= 3 {
            return fb;
        }
        return pts;
    }
    out
}

/// Concentric inset rings until the polygon collapses (for contour fill).
pub fn concentric_offsets(poly: &[Vec3], step: f64, z: f64, max_rings: usize) -> Vec<Vec<Vec3>> {
    let mut rings = Vec::new();
    if poly.len() < 3 || !(step.is_finite() && step > 0.0) {
        return rings;
    }
    let mut cur = poly.to_vec();
    for _ in 0..max_rings {
        let next = offset_polygon(&cur, -step, z);
        if next.len() < 3 {
            break;
        }
        // Stop if area collapsed.
        if signed_area_xy(&next).abs() < signed_area_xy(&cur).abs() * 0.05 {
            break;
        }
        rings.push(next.clone());
        cur = next;
    }
    rings
}

/// Union mesh of several meshes (positions/triangles concatenated).
pub fn merge_meshes(meshes: &[&Mesh]) -> Mesh {
    let mut out = Mesh::default();
    for m in meshes {
        let base = out.positions.len() as u32;
        out.positions.extend_from_slice(&m.positions);
        out.normals.extend_from_slice(&m.normals);
        for t in &m.triangles {
            out.triangles.push([t[0] + base, t[1] + base, t[2] + base]);
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn unit_cube() -> Mesh {
        let mut m = Mesh::default();
        let pts = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ];
        for p in pts {
            m.positions.push(Vec3::new(p[0], p[1], p[2]));
            m.normals.push(Vec3::new(0.0, 0.0, 1.0));
        }
        let faces = [
            [0, 1, 2],
            [0, 2, 3],
            [4, 6, 5],
            [4, 7, 6],
            [0, 4, 5],
            [0, 5, 1],
            [1, 5, 6],
            [1, 6, 2],
            [2, 6, 7],
            [2, 7, 3],
            [3, 7, 4],
            [3, 4, 0],
        ];
        for f in faces {
            m.triangles.push(f);
        }
        m
    }

    #[test]
    fn mid_slice_has_bounds() {
        let m = unit_cube();
        let b = slice_bounds(&m, 0.5).unwrap();
        assert!(b.min_x < 0.1 && b.max_x > 0.9);
        assert!(b.min_y < 0.1 && b.max_y > 0.9);
    }

    #[test]
    fn contour_and_offset() {
        let m = unit_cube();
        let c = slice_contour(&m, 0.5);
        assert!(c.len() >= 3);
        let o = offset_toward_centroid(&c, 0.1, 0.5);
        assert!(o.len() >= 3);
        let square = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(10.0, 10.0, 0.0),
            Vec3::new(0.0, 10.0, 0.0),
        ];
        let inset = offset_polygon(&square, -1.0, 0.0);
        assert!(inset.len() >= 3);
        let rings = concentric_offsets(&square, 1.0, 0.0, 8);
        assert!(!rings.is_empty());
    }
}
