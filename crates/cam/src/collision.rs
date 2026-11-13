use serde::{Deserialize, Serialize};
use solidcore_record::Vec3;
use solidcraft_geom::Vec3Geom;
use solidcraft_geom::Aabb3;

use crate::toolpath::{MoveKind, Toolpath};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CollisionHit {
    pub index: usize,
    pub point: Vec3,
    pub obstacle: usize,
    pub kind: MoveKind,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CollisionReport {
    pub hits: Vec<CollisionHit>,
    pub checked: usize,
}

/// Sample tool spheres of `radius` at waypoints against axis-aligned obstacles.
pub fn check_toolpath(tp: &Toolpath, radius: f64, obstacles: &[Aabb3]) -> CollisionReport {
    check_toolpath_sampled(tp, radius, obstacles, None)
}

/// Like [`check_toolpath`], also sampling along segments every `sample_step` mm (default ≈ radius).
pub fn check_toolpath_sampled(tp: &Toolpath, radius: f64, obstacles: &[Aabb3], sample_step: Option<f64>) -> CollisionReport {
    let mut report = CollisionReport { hits: Vec::new(), checked: 0 };
    if obstacles.is_empty() || !radius.is_finite() || radius < 0.0 {
        return report;
    }
    let step = sample_step.unwrap_or_else(|| radius.max(0.5));
    let mut last_hit_key: Option<(usize, usize)> = None;
    for (index, w) in tp.points.iter().enumerate() {
        report.checked += 1;
        if let Some(hit) = hit_sphere(w.p, radius, obstacles) {
            let key = (index, hit);
            if last_hit_key != Some(key) {
                report.hits.push(CollisionHit { index, point: w.p, obstacle: hit, kind: w.kind });
                last_hit_key = Some(key);
            }
        }
        if index == 0 {
            continue;
        }
        let a = tp.points[index - 1].p;
        let b = w.p;
        let dist = (b - a).len();
        if dist <= step {
            continue;
        }
        let n = (dist / step).floor() as usize;
        for k in 1..n {
            let t = k as f64 / n as f64;
            let p = a + (b - a) * t;
            report.checked += 1;
            if let Some(hit) = hit_sphere(p, radius, obstacles) {
                let key = (index, hit);
                if last_hit_key != Some(key) {
                    report.hits.push(CollisionHit { index, point: p, obstacle: hit, kind: w.kind });
                    last_hit_key = Some(key);
                }
            }
        }
    }
    report
}

/// Append synthetic hits for points outside the machine work volume (`obstacle` = `machine_obstacle_index`).
pub fn append_machine_travel_hits(
    report: &mut CollisionReport,
    tp: &Toolpath,
    work_volume: &Aabb3,
    machine_obstacle_index: usize,
) {
    if work_volume.is_empty() {
        return;
    }
    for (index, w) in tp.points.iter().enumerate() {
        report.checked += 1;
        if !work_volume.contains(w.p) {
            report.hits.push(CollisionHit {
                index,
                point: w.p,
                obstacle: machine_obstacle_index,
                kind: w.kind,
            });
            if report.hits.len() > 64 {
                break;
            }
        }
    }
}

fn hit_sphere(p: Vec3, radius: f64, obstacles: &[Aabb3]) -> Option<usize> {
    hit_tool_cylinder(p, radius, radius * 2.0, obstacles)
}

/// Vertical tool cylinder (radius × height) vs AABB obstacles — closer to shank collision.
pub fn check_toolpath_cylinder(tp: &Toolpath, radius: f64, flute_length: f64, obstacles: &[Aabb3], sample_step: Option<f64>) -> CollisionReport {
    let mut report = CollisionReport { hits: Vec::new(), checked: 0 };
    if obstacles.is_empty() || !radius.is_finite() || radius < 0.0 {
        return report;
    }
    let h = flute_length.max(radius);
    let step = sample_step.unwrap_or_else(|| radius.max(0.5));
    let mut last_hit_key: Option<(usize, usize)> = None;
    for (index, w) in tp.points.iter().enumerate() {
        report.checked += 1;
        if let Some(hit) = hit_tool_cylinder(w.p, radius, h, obstacles) {
            let key = (index, hit);
            if last_hit_key != Some(key) {
                report.hits.push(CollisionHit { index, point: w.p, obstacle: hit, kind: w.kind });
                last_hit_key = Some(key);
            }
        }
        if index == 0 {
            continue;
        }
        let a = tp.points[index - 1].p;
        let b = w.p;
        let dist = (b - a).len();
        if dist <= step {
            continue;
        }
        let n = (dist / step).floor() as usize;
        for k in 1..n {
            let t = k as f64 / n as f64;
            let p = a + (b - a) * t;
            report.checked += 1;
            if let Some(hit) = hit_tool_cylinder(p, radius, h, obstacles) {
                let key = (index, hit);
                if last_hit_key != Some(key) {
                    report.hits.push(CollisionHit { index, point: p, obstacle: hit, kind: w.kind });
                    last_hit_key = Some(key);
                }
            }
        }
    }
    report
}

fn hit_tool_cylinder(p: Vec3, radius: f64, height: f64, obstacles: &[Aabb3]) -> Option<usize> {
    let tool = Aabb3 {
        min: Vec3::new(p.x - radius, p.y - radius, p.z),
        max: Vec3::new(p.x + radius, p.y + radius, p.z + height.max(radius)),
    };
    for (obstacle, box_) in obstacles.iter().enumerate() {
        if box_.is_empty() {
            continue;
        }
        if aabb_overlap(&tool, box_) {
            return Some(obstacle);
        }
    }
    None
}

fn aabb_overlap(a: &Aabb3, b: &Aabb3) -> bool {
    a.min.x <= b.max.x
        && a.max.x >= b.min.x
        && a.min.y <= b.max.y
        && a.max.y >= b.min.y
        && a.min.z <= b.max.z
        && a.max.z >= b.min.z
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolpath::MoveKind;

    #[test]
    fn detects_hit() {
        let mut tp = Toolpath::default();
        tp.push(Vec3::new(0.0, 0.0, 0.0), MoveKind::Feed, 100.0, None);
        let obstacles = [Aabb3 { min: Vec3::new(-1.0, -1.0, -1.0), max: Vec3::new(1.0, 1.0, 1.0) }];
        let r = check_toolpath(&tp, 0.5, &obstacles);
        assert_eq!(r.hits.len(), 1);
    }

    #[test]
    fn samples_segment() {
        let mut tp = Toolpath::default();
        tp.push(Vec3::new(-5.0, 0.0, 0.0), MoveKind::Rapid, 0.0, None);
        tp.push(Vec3::new(5.0, 0.0, 0.0), MoveKind::Feed, 100.0, None);
        let obstacles = [Aabb3 { min: Vec3::new(-0.5, -0.5, -0.5), max: Vec3::new(0.5, 0.5, 0.5) }];
        let r = check_toolpath_sampled(&tp, 0.2, &obstacles, Some(0.5));
        assert!(!r.hits.is_empty());
    }
}
