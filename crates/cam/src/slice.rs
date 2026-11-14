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


/// Closed contour from cut segments: largest loop, or angular outline fallback.
pub fn slice_contour(mesh: &Mesh, z: f64) -> Vec<Vec3> {
    let loops = slice_loops(mesh, z);
    if let Some(best) = loops.into_iter().max_by(|a, b| {
        signed_area_xy(a)
            .abs()
            .partial_cmp(&signed_area_xy(b).abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    }) {
        if best.len() >= 3 {
            return best;
        }
    }
    slice_outline(mesh, z)
}


/// One solid region at a Z slice: outer boundary plus holes (islands of empty).
#[derive(Clone, Debug)]
pub struct SliceRegion {
    pub outer: Vec<Vec3>,
    pub holes: Vec<Vec<Vec3>>,
    pub z: f64,
}

impl SliceRegion {
    pub fn bounds(&self) -> Option<SliceBounds> {
        let mut b = Aabb3::EMPTY;
        for p in &self.outer {
            b.add(*p);
        }
        if b.is_empty() {
            return None;
        }
        Some(SliceBounds { min_x: b.min.x, max_x: b.max.x, min_y: b.min.y, max_y: b.max.y, z: self.z })
    }
}

/// All closed loops from the mesh cut at `z` (outers and holes, unordered).
pub fn slice_loops(mesh: &Mesh, z: f64) -> Vec<Vec<Vec3>> {
    let segs = cut_segments(mesh, z);
    chain_all_loops(&segs, z)
}

/// Nested solid regions (outer + holes) at height `z`. Cura / FreeCAD-style topology.
pub fn slice_regions(mesh: &Mesh, z: f64) -> Vec<SliceRegion> {
    let loops = slice_loops(mesh, z);
    classify_regions(loops, z)
}

fn chain_all_loops(segs: &[(Vec3, Vec3)], z: f64) -> Vec<Vec<Vec3>> {
    if segs.is_empty() {
        return Vec::new();
    }
    let mut avg_len = 0.0;
    for (a, b) in segs {
        avg_len += (a.x - b.x).hypot(a.y - b.y);
    }
    avg_len /= segs.len() as f64;
    let tol = (avg_len * 0.35).clamp(1e-3, 2.0);

    let mut used = vec![false; segs.len()];
    let mut loops = Vec::new();
    while let Some(start) = used.iter().position(|&u| !u) {
        let mut poly = Vec::new();
        let (mut cur, end0) = segs[start];
        used[start] = true;
        poly.push(Vec3::new(cur.x, cur.y, z));
        poly.push(Vec3::new(end0.x, end0.y, z));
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
            poly.push(Vec3::new(next.x, next.y, z));
            cur = next;
            let first = poly[0];
            if poly.len() >= 4 && (cur.x - first.x).hypot(cur.y - first.y) <= tol {
                poly.pop();
                break;
            }
        }
        // Drop duplicate closing point if present.
        if poly.len() >= 4 {
            let first = poly[0];
            let last = *poly.last().unwrap_or(&first);
            if (first.x - last.x).hypot(first.y - last.y) <= tol {
                poly.pop();
            }
        }
        if poly.len() >= 3 {
            ensure_ccw(&mut poly);
            loops.push(poly);
        } else {
            // Mark remaining unreachable from a bad start as used to avoid infinite loop.
            // (already marked start; orphan stubs stay until another start picks them)
        }
    }
    loops
}

fn ensure_ccw(poly: &mut [Vec3]) {
    if signed_area_xy(poly) < 0.0 {
        poly.reverse();
    }
}

fn poly_centroid(poly: &[Vec3]) -> (f64, f64) {
    let mut cx = 0.0;
    let mut cy = 0.0;
    for p in poly {
        cx += p.x;
        cy += p.y;
    }
    let n = poly.len().max(1) as f64;
    (cx / n, cy / n)
}

/// Point-in-polygon (even-odd ray cast) in XY.
pub fn point_in_poly_xy(poly: &[Vec3], x: f64, y: f64) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let pi = poly[i];
        let pj = poly[j];
        let intersect = ((pi.y > y) != (pj.y > y))
            && (x < (pj.x - pi.x) * (y - pi.y) / (pj.y - pi.y + 1e-30) + pi.x);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// True if (x,y) is inside solid material of the region (outer minus holes).
pub fn point_in_region(region: &SliceRegion, x: f64, y: f64) -> bool {
    if !point_in_poly_xy(&region.outer, x, y) {
        return false;
    }
    for hole in &region.holes {
        if point_in_poly_xy(hole, x, y) {
            return false;
        }
    }
    true
}

fn classify_regions(loops: Vec<Vec<Vec3>>, z: f64) -> Vec<SliceRegion> {
    if loops.is_empty() {
        return Vec::new();
    }
    let mut indexed: Vec<(usize, Vec<Vec3>, f64, (f64, f64))> = loops
        .into_iter()
        .enumerate()
        .map(|(i, poly)| {
            let area = signed_area_xy(&poly).abs();
            let c = poly_centroid(&poly);
            (i, poly, area, c)
        })
        .collect();
    indexed.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));

    // parent[i] = index into indexed of smallest larger loop containing centroid, or None.
    let n = indexed.len();
    let mut parent: Vec<Option<usize>> = vec![None; n];
    for i in 0..n {
        let (cx, cy) = indexed[i].3;
        let area_i = indexed[i].2;
        let mut best: Option<(usize, f64)> = None;
        for j in 0..i {
            // j is larger (sorted desc); candidate container
            if indexed[j].2 <= area_i + 1e-12 {
                continue;
            }
            if point_in_poly_xy(&indexed[j].1, cx, cy) {
                let a = indexed[j].2;
                if best.map(|(_, ba)| a < ba).unwrap_or(true) {
                    best = Some((j, a));
                }
            }
        }
        parent[i] = best.map(|(j, _)| j);
    }

    // Depth: root=0 (outer), child of outer=1 (hole), child of hole=2 (island), …
    let mut depth = vec![0usize; n];
    for i in 0..n {
        let mut d = 0;
        let mut p = parent[i];
        let mut guard = 0;
        while let Some(pi) = p {
            d += 1;
            p = parent[pi];
            guard += 1;
            if guard > n {
                break;
            }
        }
        depth[i] = d;
    }

    let mut regions = Vec::new();
    for i in 0..n {
        if depth[i] % 2 != 0 {
            continue; // hole — attached to parent outer
        }
        let mut holes = Vec::new();
        for j in 0..n {
            if parent[j] == Some(i) && depth[j] == depth[i] + 1 {
                holes.push(indexed[j].1.clone());
            }
        }
        regions.push(SliceRegion { outer: indexed[i].1.clone(), holes, z });
    }
    regions
}

/// Horizontal hatch intervals inside the solid region at constant `y`.
pub fn hatch_intervals_x(region: &SliceRegion, y: f64, x0: f64, x1: f64) -> Vec<(f64, f64)> {
    clip_axis_intervals(region, y, x0, x1, true)
}

/// Vertical hatch intervals inside the solid region at constant `x`.
pub fn hatch_intervals_y(region: &SliceRegion, x: f64, y0: f64, y1: f64) -> Vec<(f64, f64)> {
    clip_axis_intervals(region, x, y0, y1, false)
}

fn clip_axis_intervals(region: &SliceRegion, fixed: f64, a0: f64, a1: f64, horizontal: bool) -> Vec<(f64, f64)> {
    let (lo, hi) = if a0 <= a1 { (a0, a1) } else { (a1, a0) };
    if hi - lo < 1e-9 {
        return Vec::new();
    }
    let mut xs = vec![lo, hi];
    let mut polys = vec![&region.outer];
    for h in &region.holes {
        polys.push(h);
    }
    for poly in polys {
        let n = poly.len();
        if n < 2 {
            continue;
        }
        for i in 0..n {
            let p = poly[i];
            let q = poly[(i + 1) % n];
            let (u0, v0, u1, v1) = if horizontal {
                (p.x, p.y, q.x, q.y)
            } else {
                (p.y, p.x, q.y, q.x)
            };
            // Edge crosses the fixed axis-aligned line.
            if (v0 - fixed).abs() < 1e-12 && (v1 - fixed).abs() < 1e-12 {
                xs.push(u0.clamp(lo, hi));
                xs.push(u1.clamp(lo, hi));
                continue;
            }
            if (v0 <= fixed && v1 > fixed) || (v1 <= fixed && v0 > fixed) {
                let t = (fixed - v0) / (v1 - v0 + 1e-30);
                let u = u0 + (u1 - u0) * t;
                if u >= lo - 1e-9 && u <= hi + 1e-9 {
                    xs.push(u.clamp(lo, hi));
                }
            }
        }
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    let mut out = Vec::new();
    for w in xs.windows(2) {
        let (s, e) = (w[0], w[1]);
        if e - s < 1e-6 {
            continue;
        }
        let mid = (s + e) * 0.5;
        let (px, py) = if horizontal { (mid, fixed) } else { (fixed, mid) };
        if point_in_region(region, px, py) {
            if a0 <= a1 {
                out.push((s, e));
            } else {
                out.push((e, s));
            }
        }
    }
    out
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

    /// Axis-aligned plate 0..10 × 0..10 × 0..2 with a rectangular hole 3..7 × 3..7.
    fn plate_with_rect_hole() -> Mesh {
        let mut m = Mesh::default();
        let push = |m: &mut Mesh, x, y, z| {
            m.positions.push(Vec3::new(x, y, z));
            m.normals.push(Vec3::new(0.0, 0.0, 1.0));
        };
        // 0..3 outer bottom ring verts, 4..7 hole bottom, 8..11 outer top, 12..15 hole top.
        for &(x, y, z) in &[
            (0.0, 0.0, 0.0),
            (10.0, 0.0, 0.0),
            (10.0, 10.0, 0.0),
            (0.0, 10.0, 0.0),
            (3.0, 3.0, 0.0),
            (7.0, 3.0, 0.0),
            (7.0, 7.0, 0.0),
            (3.0, 7.0, 0.0),
            (0.0, 0.0, 2.0),
            (10.0, 0.0, 2.0),
            (10.0, 10.0, 2.0),
            (0.0, 10.0, 2.0),
            (3.0, 3.0, 2.0),
            (7.0, 3.0, 2.0),
            (7.0, 7.0, 2.0),
            (3.0, 7.0, 2.0),
        ] {
            push(&mut m, x, y, z);
        }
        // Bottom annulus (two quads per side as tris).
        let bottom = [
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        let top = [
            [8, 13, 9],
            [8, 12, 13],
            [9, 14, 10],
            [9, 13, 14],
            [10, 15, 11],
            [10, 14, 15],
            [11, 12, 8],
            [11, 15, 12],
        ];
        let outer_walls = [
            [0, 9, 1],
            [0, 8, 9],
            [1, 10, 2],
            [1, 9, 10],
            [2, 11, 3],
            [2, 10, 11],
            [3, 8, 0],
            [3, 11, 8],
        ];
        let hole_walls = [
            [4, 5, 13],
            [4, 13, 12],
            [5, 6, 14],
            [5, 14, 13],
            [6, 7, 15],
            [6, 15, 14],
            [7, 4, 12],
            [7, 12, 15],
        ];
        for f in bottom.iter().chain(top.iter()).chain(outer_walls.iter()).chain(hole_walls.iter()) {
            m.triangles.push(*f);
        }
        m
    }

    #[test]
    fn plate_hole_yields_outer_and_hole_region() {
        let m = plate_with_rect_hole();
        let regions = slice_regions(&m, 1.0);
        assert!(!regions.is_empty(), "expected at least one solid region");
        let r = &regions[0];
        assert!(r.outer.len() >= 3);
        assert!(!r.holes.is_empty(), "hole loop missing — got {} regions, 0 holes", regions.len());
        assert!(point_in_region(r, 1.0, 1.0), "material near corner");
        assert!(!point_in_region(r, 5.0, 5.0), "hole center must be empty");
        let spans = hatch_intervals_x(r, 5.0, 0.0, 10.0);
        assert!(spans.len() >= 2, "hatch across hole should split: {spans:?}");
        for (a, b) in &spans {
            assert!(*a < 3.5 || *b > 6.5, "interval should not fill hole: {a}..{b}");
        }
    }
}
