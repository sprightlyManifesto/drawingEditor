//! Section views: plane/solid intersection, hatching and cutting-plane symbols.

use crate::brep::{Curve, Face, Model, SurfKind};
use crate::geom::*;
use crate::hlr::Projector;
use crate::svg::{Anchor, Prim};
use std::collections::HashMap;
use std::f64::consts::TAU;

/// Trace the curve g(t), t in [t0, t1], keeping the parts inside the face.
/// Where it crosses the face's boundary is known beforehand (`cross`, see
/// `boundary_crossings`): the pieces end exactly there, so that they meet the
/// neighbouring faces' and no piece is too short to be found. Ends the
/// crossings don't explain are looked for between samples.
fn trace(f: &Face, g: &dyn Fn(f64) -> Option<V3>, t0: f64, t1: f64, n: usize, periodic: bool, cross: &mut [Crossing]) -> Vec<Vec<V3>> {
    let at = |i: usize| t0 + (t1 - t0) * i as f64 / n as f64;
    let pts: Vec<Option<V3>> = (0..=n).map(|i| g(at(i))).collect();
    // where between a and b `what` changes
    let edge = |what: &dyn Fn(f64) -> bool, a: f64, b: f64| {
        let (mut a, mut b, was) = (a, b, what(a));
        for _ in 0..40 {
            let m = 0.5 * (a + b);
            if what(m) == was {
                a = m;
            } else {
                b = m;
            }
        }
        (a, b)
    };
    // stretches over which the curve exists
    let mut spans: Vec<(f64, f64)> = Vec::new();
    let mut start: Option<f64> = None;
    for i in 0..=n {
        match (pts[i].is_some(), start) {
            (true, None) => start = Some(if i == 0 { t0 } else { edge(&|t| g(t).is_some(), at(i - 1), at(i)).1 }),
            (false, Some(s)) => {
                spans.push((s, edge(&|t| g(t).is_some(), at(i - 1), at(i)).0));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        spans.push((s, t1));
    }
    let size = f.bbox.diag();
    // the crossings on this curve: (t, index)
    let mut cuts: Vec<(f64, Option<usize>)> = Vec::new();
    for (ci, c) in cross.iter_mut().enumerate() {
        let mut best = (f64::INFINITY, 0.0);
        for &(a, b) in &spans {
            // nearest of the samples and the span's ends, then closing in
            let mut ts: Vec<f64> = (0..=n).map(at).filter(|t| *t > a && *t < b).collect();
            ts.insert(0, a);
            ts.push(b);
            let d = |t: f64| g(t).map_or(f64::INFINITY, |p| p.dist(c.p));
            let k = (0..ts.len()).min_by(|&i, &j| d(ts[i]).total_cmp(&d(ts[j]))).unwrap();
            let (mut lo, mut hi) = (ts[k.saturating_sub(1)], ts[(k + 1).min(ts.len() - 1)]);
            for _ in 0..60 {
                let (m1, m2) = (lo + (hi - lo) * 0.382, lo + (hi - lo) * 0.618);
                if d(m1) < d(m2) { hi = m2 } else { lo = m1 }
            }
            let t = 0.5 * (lo + hi);
            if d(t) < best.0 {
                best = (d(t), t);
            }
        }
        // (the boundary is made of chords: a little off the surface)
        if best.0 < size * 2e-3 && best.0 < c.off {
            c.off = best.0 + size * 1e-6;
            c.used = true;
            cuts.push((best.1, Some(ci)));
        }
    }
    let inside = |t: f64| g(t).is_some_and(|p| f.contains(p));
    let mut runs: Vec<(Vec<V3>, bool, bool)> = Vec::new();
    for &(a, b) in &spans {
        let mut ks: Vec<(f64, Option<usize>)> = cuts.iter().copied().filter(|c| c.0 >= a && c.0 <= b).collect();
        // changes between samples that no crossing is near
        let mut ts: Vec<f64> = (0..=n).map(at).filter(|t| *t > a && *t < b).collect();
        if ts.is_empty() || b - a < (t1 - t0) / n as f64 {
            ts = (1..8).map(|i| a + (b - a) * i as f64 / 8.0).collect();
        }
        let step = (t1 - t0) / n as f64;
        for w in ts.windows(2) {
            if ks.iter().any(|k| k.0 > w[0] - step && k.0 < w[1] + step) {
                continue;
            }
            if inside(w[0]) != inside(w[1]) {
                ks.push((0.5 * { let e = edge(&inside, w[0], w[1]); e.0 + e.1 }, None));
            }
        }
        ks.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut marks = vec![(a, None)];
        marks.extend(ks);
        marks.push((b, None));
        let point = |k: &(f64, Option<usize>)| k.1.map(|i| cross[i].p).or_else(|| g(k.0));
        // each stretch between marks inside or not as most of it is
        let mut on: Vec<bool> = marks
            .windows(2)
            .map(|w| [0.5, 0.31, 0.73].iter().filter(|k| inside(w[0].0 + (w[1].0 - w[0].0) * **k)).count() > 1)
            .collect();
        // At a crossing the curve goes in or out. Where it seems not to, the
        // shorter side of it lies between the true boundary and its chords.
        let len = |k: usize| marks[k + 1].0 - marks[k].0;
        for k in 1..on.len() {
            if marks[k].1.is_some() && on[k - 1] == on[k] {
                let j = if len(k) < len(k - 1) { k } else { k - 1 };
                let short = point(&marks[j]).zip(point(&marks[j + 1])).is_some_and(|(p, q)| p.dist(q) < size * 0.03);
                if short && len(j) > 0.0 && len(j) < (t1 - t0) * 0.05 {
                    on[j] = !on[j];
                }
            }
        }
        let mut open = false;
        for (k, w) in marks.windows(2).enumerate() {
            let (a1, b1) = (w[0].0, w[1].0);
            if b1 - a1 < (t1 - t0) * 1e-9 {
                continue;
            }
            if !on[k] {
                open = false;
                continue;
            }
            if !open {
                runs.push((point(&w[0]).into_iter().collect(), a1 == t0, false));
                open = true;
            }
            let r = runs.last_mut().unwrap();
            r.0.extend((0..=n).filter(|i| at(*i) > a1 && at(*i) < b1).filter_map(|i| pts[i]));
            r.0.extend(point(&w[1]));
            r.2 = b1 == t1;
        }
    }
    // a periodic curve whose run crosses the seam is joined
    if periodic && runs.len() > 1 && runs[0].1 && runs.last().unwrap().2 {
        let first = runs.remove(0);
        runs.last_mut().unwrap().0.extend(first.0.into_iter().skip(1));
    } else if periodic && runs.len() == 1 && runs[0].1 && runs[0].2 {
        // the whole way round: closed exactly
        let l = &mut runs[0].0;
        let p = l[0];
        *l.last_mut().unwrap() = p;
    }
    runs.into_iter().map(|r| r.0).filter(|r| r.len() > 1 && (r[0] != r[r.len() - 1] || r.len() > 3)).collect()
}

/// A place where the cutting plane crosses the boundary of a face.
#[derive(Clone, Copy)]
struct Crossing {
    p: V3,
    /// how far from it the nearest curve tried so far passes
    off: f64,
    used: bool,
}

/// Where the plane crosses each edge of the model. Both faces at an edge use
/// the same points, so their cut curves meet exactly.
fn edge_crossings(m: &Model, ei: usize, c: V3, n: V3) -> Vec<V3> {
    let e = &m.edges[ei];
    let side = |p: V3| (p - c).dot(n);
    let mut out = Vec::new();
    let mut pts = e.pts.clone();
    // an arc's points nearest to and farthest from the plane too: the plane
    // may cross it between two of its points and back
    if let Some((fr, a, b)) = match &e.curve {
        Curve::Circle { fr, r } => Some((fr, *r, *r)),
        Curve::Ellipse { fr, a, b } => Some((fr, *a, *b)),
        _ => None,
    } {
        let angle = |p: V3| {
            let q = fr.local(p);
            (q.y / b).atan2(q.x / a)
        };
        let top = (b * fr.y.dot(n)).atan2(a * fr.x.dot(n));
        for t in [top, top + std::f64::consts::PI] {
            let between = |w: &[V3]| {
                let (t0, t1) = (angle(w[0]), angle(w[1]));
                let (step, d) = (wrap_pi(t1 - t0), wrap_pi(t - t0));
                d * step > 0.0 && d.abs() < step.abs()
            };
            if let Some(i) = pts.windows(2).position(between) {
                pts.insert(i + 1, fr.o + fr.x * (a * t.cos()) + fr.y * (b * t.sin()));
            }
        }
    }
    for w in pts.windows(2) {
        let (sa, sb) = (side(w[0]), side(w[1]));
        if (sa < 0.0) == (sb < 0.0) {
            continue;
        }
        let chord = w[0] + (w[1] - w[0]) * (sa / (sa - sb));
        // on the arc, not its chord
        let onto = |p: V3| match &e.curve {
            Curve::Circle { fr, r } => conic_point(fr, *r, *r, p),
            Curve::Ellipse { fr, a, b } => conic_point(fr, *a, *b, p),
            _ => p,
        };
        let (mut lo, mut hi) = (0.0, 1.0);
        let mut p = chord;
        if matches!(e.curve, Curve::Circle { .. } | Curve::Ellipse { .. }) {
            for _ in 0..50 {
                let mid = 0.5 * (lo + hi);
                p = onto(w[0].lerp(w[1], mid));
                if (side(p) < 0.0) == (sa < 0.0) { lo = mid } else { hi = mid }
            }
        }
        out.push(p);
    }
    out
}

fn conic_point(fr: &crate::brep::Frame, a: f64, b: f64, p: V3) -> V3 {
    let q = fr.local(p);
    let t = (q.y / b).atan2(q.x / a);
    fr.o + fr.x * (a * t.cos()) + fr.y * (b * t.sin())
}

/// The crossings on the boundary of face `fi` (not those on its seam, an edge
/// with the face on both sides: the cut runs on across it).
fn boundary_crossings(m: &Model, fi: usize, c: V3, n: V3) -> Vec<Crossing> {
    let f = &m.faces[fi];
    let uses = |ei: usize| f.loops.iter().flatten().filter(|e| e.0 == ei).count();
    f.edges.iter().filter(|&&ei| uses(ei) == 1).flat_map(|&ei| edge_crossings(m, ei, c, n)).map(|p| Crossing { p, off: f64::INFINITY, used: false }).collect()
}

/// Ends of traced pieces taken on to the crossings they stop at, and the
/// crossings left over (a piece the trace missed) joined in pairs along the
/// surface.
fn settle(f: &Face, runs: &mut Vec<Vec<V3>>, cross: &mut [Crossing], c: V3, n: V3) {
    let size = f.bbox.diag();
    let mut ends: Vec<(f64, usize, bool, usize)> = Vec::new();
    for (k, r) in runs.iter().enumerate() {
        if r[0].dist(r[r.len() - 1]) < size * 1e-9 {
            continue;
        }
        for (last, p) in [(false, r[0]), (true, r[r.len() - 1])] {
            for (ci, x) in cross.iter().enumerate() {
                let d = p.dist(x.p);
                if d < size * 0.03 {
                    ends.push((d, k, last, ci));
                }
            }
        }
    }
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut done: Vec<(usize, bool)> = Vec::new();
    for (_, k, last, ci) in ends {
        if cross[ci].used || done.contains(&(k, last)) {
            continue;
        }
        cross[ci].used = true;
        done.push((k, last));
        let r = &mut runs[k];
        let i = if last { r.len() - 1 } else { 0 };
        r[i] = cross[ci].p;
    }
    loop {
        let left: Vec<usize> = (0..cross.len()).filter(|&i| !cross[i].used).collect();
        if left.len() < 2 {
            break;
        }
        // the two whose join lies best in the face
        let mut best: Option<(f64, usize, usize, Vec<V3>)> = None;
        for (a, &i) in left.iter().enumerate() {
            for &j in &left[a + 1..] {
                let (p, q) = (cross[i].p, cross[j].p);
                let pts = along(f, p, q, c, n, 5);
                let len: f64 = pts.windows(2).map(|w| w[0].dist(w[1])).sum();
                let out = [pts.len() / 4, pts.len() / 2, 3 * pts.len() / 4].iter().filter(|&&k| !f.contains(pts[k])).count();
                let cost = len + size * 2.0 * out as f64;
                if best.as_ref().is_none_or(|b| cost < b.0) {
                    best = Some((cost, i, j, pts));
                }
            }
        }
        let Some((_, i, j, pts)) = best else { break };
        cross[i].used = true;
        cross[j].used = true;
        runs.push(pts);
    }
}

/// The point near `p` that is on both the face's surface and the plane.
fn onto_cut(f: &Face, p: V3, c: V3, n: V3) -> V3 {
    let mut p = p;
    for _ in 0..8 {
        let s = f.surf.project(p);
        // back to the plane, along the surface where its normal is known
        let d = (s - c).dot(n);
        let dir = f.surf.normal_at(s).map(|nn| n - nn * n.dot(nn)).filter(|t| t.dot(n) > 1e-3);
        p = match dir {
            Some(t) => s - t * (d / t.dot(n)),
            None => s - n * d,
        };
        if d.abs() < 1e-9 {
            break;
        }
    }
    p
}

/// A line from p to q on both the face's surface and the plane, by halving.
fn along(f: &Face, p: V3, q: V3, c: V3, n: V3, depth: usize) -> Vec<V3> {
    if depth == 0 || p.dist(q) < 1e-9 {
        return vec![p, q];
    }
    let mid = onto_cut(f, p.lerp(q, 0.5), c, n);
    if mid.dist(p) > p.dist(q) * 2.0 {
        return vec![p, q];
    }
    let mut a = along(f, p, mid, c, n, depth - 1);
    a.extend(along(f, mid, q, c, n, depth - 1).into_iter().skip(1));
    a
}

/// Intersection curves of the plane (point c, normal n) with the model's faces.
pub fn plane_cut(m: &Model, c: V3, n: V3) -> Vec<Vec<V3>> {
    plane_cut_faces(m, c, n).into_iter().map(|(_, l)| l).collect()
}

/// `plane_cut`, each curve with the face it is on; a face's curves come in a
/// fixed order (the `k` of the selector `cut(<face>, k)`).
pub fn plane_cut_faces(m: &Model, c: V3, n: V3) -> Vec<(usize, Vec<V3>)> {
    cut_faces(m, c, n, None)
}

/// `plane_cut_faces`, of face `only` alone when given.
fn cut_faces(m: &Model, c: V3, n: V3, only: Option<usize>) -> Vec<(usize, Vec<V3>)> {
    // a hair into the part that is kept: edges, seams and faces lying in the
    // plane are then on one side of it for certain, the same for all faces
    let c = c - n * (m.diag() * 1e-7);
    let mut all = Vec::new();
    for (fi, f) in m.faces.iter().enumerate() {
        if only.is_some_and(|o| o != fi) {
            continue;
        }
        let mut out: Vec<Vec<V3>> = Vec::new();
        // quick reject: whole face on one side
        let b = f.bbox;
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for i in 0..8 {
            let p = v3(
                if i & 1 == 0 { b.min.x } else { b.max.x },
                if i & 2 == 0 { b.min.y } else { b.max.y },
                if i & 4 == 0 { b.min.z } else { b.max.z },
            );
            let s = (p - c).dot(n);
            lo = lo.min(s);
            hi = hi.max(s);
        }
        if lo > 0.0 || hi < 0.0 {
            continue;
        }
        let mut cross = boundary_crossings(m, fi, c, n);
        let fr = f.surf.fr;
        let k = (c - fr.o).dot(n);
        match f.surf.kind {
            SurfKind::Plane => {
                let dir = fr.z.cross(n);
                if dir.len() < 1e-9 {
                    continue; // face lies in (or parallel to) the cutting plane
                }
                let (h1, h2) = (fr.z.dot(fr.o), n.dot(c));
                let p0 = (n.cross(dir) * h1 + dir.cross(fr.z) * h2) / dir.dot(dir);
                let dir = dir.norm();
                let mut t0 = f64::INFINITY;
                let mut t1 = f64::NEG_INFINITY;
                for i in 0..8 {
                    let p = v3(
                        if i & 1 == 0 { b.min.x } else { b.max.x },
                        if i & 2 == 0 { b.min.y } else { b.max.y },
                        if i & 4 == 0 { b.min.z } else { b.max.z },
                    );
                    let t = (p - p0).dot(dir);
                    t0 = t0.min(t);
                    t1 = t1.max(t);
                }
                let g = move |t: f64| Some(p0 + dir * t);
                out.extend(trace(f, &g, t0 - 1e-3, t1 + 1e-3, 100, false, &mut cross));
            }
            SurfKind::Cylinder { r } | SurfKind::Cone { r, .. } => {
                let kk = if let SurfKind::Cone { semi, .. } = f.surf.kind { semi.tan() } else { 0.0 };
                let bz = fr.z.dot(n);
                let a_of = move |t: f64| (fr.x * t.cos() + fr.y * t.sin()).dot(n);
                let at = move |t: f64, v: f64| {
                    let rr = r + v * kk;
                    fr.o + fr.x * (rr * t.cos()) + fr.y * (rr * t.sin()) + fr.z * v
                };
                if bz.abs() > 1e-6 {
                    let g = move |t: f64| {
                        let a = a_of(t);
                        let den = kk * a + bz;
                        if den.abs() < 1e-9 {
                            return None;
                        }
                        let v = (k - r * a) / den;
                        if r + v * kk < 0.0 {
                            return None;
                        }
                        Some(at(t, v))
                    };
                    out.extend(trace(f, &g, 0.0, TAU, 360, true, &mut cross));
                } else {
                    // plane parallel to the axis: at height v the circle of radius
                    // rr meets it where cos(t - phi) = k / (rr m): two straight
                    // lines on a cylinder (or on a cone cut through its axis),
                    // otherwise the two halves of a hyperbola
                    let (ax, ay) = (fr.x.dot(n), fr.y.dot(n));
                    let mm = ax.hypot(ay);
                    if mm < 1e-12 {
                        continue;
                    }
                    let phi = ay.atan2(ax);
                    let (v0, v1) = f.v_range();
                    for sg in [1.0, -1.0] {
                        let t_at = move |v: f64| {
                            let rr = r + v * kk;
                            let q = k / (rr * mm);
                            (rr > 0.0 && q.abs() <= 1.0).then(|| phi + sg * q.acos())
                        };
                        let g = move |v: f64| t_at(v).map(|t| at(t, v));
                        out.extend(trace(f, &g, v0 - 1e-3, v1 + 1e-3, 100, false, &mut cross));
                    }
                }
            }
            SurfKind::Sphere { r } => {
                let dd = (fr.o - c).dot(n);
                if dd.abs() >= r {
                    continue;
                }
                let q0 = fr.o - n * dd;
                let rr = (r * r - dd * dd).sqrt();
                let a = n.any_perp();
                let bb = n.cross(a);
                let g = move |t: f64| Some(q0 + a * (rr * t.cos()) + bb * (rr * t.sin()));
                out.extend(trace(f, &g, 0.0, TAU, 240, true, &mut cross));
            }
            SurfKind::Torus { major, minor } => {
                // point at angle u around the axis and w around the tube
                let e = move |u: f64| fr.x * u.cos() + fr.y * u.sin();
                let at = move |u: f64, w: f64| fr.o + e(u) * (major + minor * w.cos()) + fr.z * (minor * w.sin());
                let bz = fr.z.dot(n);
                let (ax, ay) = (fr.x.dot(n), fr.y.dot(n));
                if bz.abs() < 1e-6 {
                    // plane along the axis: for each tube angle w the ring of
                    // radius rho meets it where cos(u - phi) = k / (rho m)
                    // (a plane through the axis: two tube circles)
                    let mm = ax.hypot(ay);
                    if mm < 1e-12 {
                        continue;
                    }
                    let phi = ay.atan2(ax);
                    for sg in [1.0, -1.0] {
                        let g = move |w: f64| {
                            let q = k / ((major + minor * w.cos()) * mm);
                            if q.abs() > 1.0 {
                                return None;
                            }
                            Some(at(phi + sg * q.acos(), w))
                        };
                        out.extend(trace(f, &g, 0.0, TAU, 360, true, &mut cross));
                    }
                } else {
                    // for each angle u: the tube circle there meets the plane
                    // where A cos w + B sin w = C
                    for sg in [1.0, -1.0] {
                        let g = move |u: f64| {
                            let en = e(u).dot(n);
                            let (aa, bb, cc) = (en * minor, bz * minor, k - en * major);
                            let h = aa.hypot(bb);
                            if h < 1e-12 || (cc / h).abs() > 1.0 {
                                return None;
                            }
                            let w = bb.atan2(aa) + sg * (cc / h).acos();
                            Some(at(u, w))
                        };
                        out.extend(trace(f, &g, 0.0, TAU, 720, true, &mut cross));
                    }
                }
            }
            SurfKind::BSpline(ref b) => out.extend(f.bspline_contour(&|u, v| (b.eval(u, v) - c).dot(n)).into_iter().map(|l| f.refine(l, &|p| onto_cut(f, p, c, n)))),
            SurfKind::Other(_) => out.extend(other_cut(m, fi, c, n)),
        }
        if !matches!(f.surf.kind, SurfKind::Other(_)) {
            settle(f, &mut out, &mut cross, c, n);
        }
        all.extend(out.into_iter().map(|l| (fi, l)));
    }
    all
}

/// Cut of a face whose surface can't be evaluated (a B-spline fillet): where
/// its boundary edges cross the plane, nearby crossings on different edges
/// are joined by a curve leaving each tangent to the face on the far side of
/// that edge (a straight line when that face's normal isn't known).
fn other_cut(m: &Model, fi: usize, c: V3, n: V3) -> Vec<Vec<V3>> {
    let f = &m.faces[fi];
    let side = |p: V3| (p - c).dot(n);
    // (edge, point, tangent of the cut on the neighbouring face)
    let mut xs: Vec<(usize, V3, Option<V3>)> = Vec::new();
    for &ei in &f.edges {
        let e = &m.edges[ei];
        for w in e.pts.windows(2) {
            let (sa, sb) = (side(w[0]), side(w[1]));
            if (sa < 0.0) == (sb < 0.0) || sa == sb {
                continue;
            }
            let p = w[0] + (w[1] - w[0]) * (sa / (sa - sb));
            if xs.iter().any(|x| x.1.dist(p) < 1e-6) {
                continue;
            }
            let t = e.faces.iter().filter(|&&g| g != fi).find_map(|&g| m.faces[g].surf.normal_at(p)).map(|nb| n.cross(nb)).filter(|t| t.len() > 1e-9).map(|t| t.norm());
            xs.push((ei, p, t));
        }
    }
    let reach = f.bbox.max.dist(f.bbox.min) * 0.25;
    let mut used = vec![false; xs.len()];
    let mut out = Vec::new();
    loop {
        // the closest pair left on different edges
        let mut best: Option<(f64, usize, usize)> = None;
        for i in 0..xs.len() {
            for j in i + 1..xs.len() {
                if used[i] || used[j] || xs[i].0 == xs[j].0 {
                    continue;
                }
                let dd = xs[i].1.dist(xs[j].1);
                if dd < reach && best.is_none_or(|b| dd < b.0) {
                    best = Some((dd, i, j));
                }
            }
        }
        let Some((dd, i, j)) = best else { break };
        used[i] = true;
        used[j] = true;
        let (p0, p1) = (xs[i].1, xs[j].1);
        // control point: where the two tangent lines meet
        let ctrl = match (xs[i].2, xs[j].2) {
            (Some(t0), Some(t1)) => {
                let t0 = if t0.dot(p1 - p0) < 0.0 { -t0 } else { t0 };
                let t1 = if t1.dot(p0 - p1) < 0.0 { -t1 } else { t1 };
                // p0 + s t0 = p1 + u t1, solved in the plane
                let den = t0.cross(t1).dot(n);
                if den.abs() < 1e-9 {
                    None
                } else {
                    let s = (p1 - p0).cross(t1).dot(n) / den;
                    let q = p0 + t0 * s;
                    (s > 0.0 && s < 2.0 * dd && (q - p1).dot(t1) > 0.0).then_some(q)
                }
            }
            _ => None,
        };
        let pts: Vec<V3> = match ctrl {
            Some(q) => (0..=16)
                .map(|k| {
                    let t = k as f64 / 16.0;
                    p0 * ((1.0 - t) * (1.0 - t)) + q * (2.0 * t * (1.0 - t)) + p1 * (t * t)
                })
                .collect(),
            None => vec![p0, p1],
        };
        out.push(pts);
    }
    out
}

/// Boundary segments of the region bounded by `loops` (open polylines which
/// together form closed loops). An end that meets no other is joined to the
/// nearest such end, so the region is always closed and a fault in one place
/// can't turn the region inside out elsewhere.
pub fn closed_segments(loops: &[Vec<V2>]) -> Vec<(V2, V2)> {
    let mut segs: Vec<(V2, V2)> = loops.iter().flat_map(|l| l.windows(2).map(|w| (w[0], w[1]))).collect();
    let mut open: Vec<V2> = Vec::new();
    for l in loops {
        for p in [l[0], l[l.len() - 1]] {
            match open.iter().position(|q| q.dist(p) < 1e-7) {
                Some(i) => {
                    open.swap_remove(i);
                }
                None => open.push(p),
            }
        }
    }
    while open.len() > 1 {
        let mut best = (f64::INFINITY, 0, 1);
        for i in 0..open.len() {
            for j in i + 1..open.len() {
                let d = open[i].dist(open[j]);
                if d < best.0 {
                    best = (d, i, j);
                }
            }
        }
        let q = open.swap_remove(best.2);
        let p = open.swap_remove(best.1);
        segs.push((p, q));
    }
    segs
}

/// Even-odd point-in-region test against boundary segments.
pub fn inside(segs: &[(V2, V2)], p: V2) -> bool {
    let mut ins = false;
    for (a, b) in segs {
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            ins = !ins;
        }
    }
    ins
}

/// The separate areas of a region: each outer boundary with the holes in it.
fn areas(segs: &[(V2, V2)]) -> Vec<Vec<(V2, V2)>> {
    // boundaries: segments that hang together
    let key = |p: V2| ((p.x * 1e5).round() as i64, (p.y * 1e5).round() as i64);
    let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, (a, b)) in segs.iter().enumerate() {
        at.entry(key(*a)).or_default().push(k);
        at.entry(key(*b)).or_default().push(k);
    }
    let mut ring_of = vec![usize::MAX; segs.len()];
    let mut rings: Vec<Vec<(V2, V2)>> = Vec::new();
    for start in 0..segs.len() {
        if ring_of[start] != usize::MAX {
            continue;
        }
        let mut ring = Vec::new();
        let mut todo = vec![start];
        ring_of[start] = rings.len();
        while let Some(k) = todo.pop() {
            ring.push(segs[k]);
            for p in [segs[k].0, segs[k].1] {
                for &j in &at[&key(p)] {
                    if ring_of[j] == usize::MAX {
                        ring_of[j] = rings.len();
                        todo.push(j);
                    }
                }
            }
        }
        rings.push(ring);
    }
    // a hole is inside an odd number of others: it goes with the innermost of them
    let around: Vec<Vec<usize>> = (0..rings.len())
        .map(|i| {
            let (a, b) = rings[i][0];
            (0..rings.len()).filter(|&j| j != i && inside(&rings[j], (a + b) * 0.5)).collect()
        })
        .collect();
    let mut out: Vec<Vec<(V2, V2)>> = Vec::new();
    for i in (0..rings.len()).filter(|&i| around[i].len() % 2 == 0) {
        let mut area = rings[i].clone();
        for j in (0..rings.len()).filter(|&j| around[j].len() == around[i].len() + 1 && around[j].contains(&i)) {
            area.extend(&rings[j]);
        }
        out.push(area);
    }
    out
}

/// The closest hatching of an area too small for the drawing's (sheet mm).
const CLOSEST_HATCH: f64 = 0.7;

/// Even-odd hatching of the region bounded by `loops` (open polylines which
/// together form closed loops). An area too small for two lines gets
/// lines between them, at half the spacing, a quarter, ...: the rest line up.
pub fn hatch(loops: &[Vec<V2>], angle_deg: f64, spacing: f64) -> Vec<(V2, V2)> {
    let a = angle_deg.to_radians();
    let segs: Vec<(V2, V2)> = closed_segments(loops).into_iter().map(|(p, q)| (p.rot(-a), q.rot(-a))).collect();
    let low = segs.iter().flat_map(|s| [s.0.y, s.1.y]).fold(f64::INFINITY, f64::min);
    let y0 = low + spacing * 0.37;
    let mut out = Vec::new();
    for area in areas(&segs) {
        let (bot, top) = area.iter().flat_map(|s| [s.0.y, s.1.y]).fold((f64::INFINITY, f64::NEG_INFINITY), |m, y| (m.0.min(y), m.1.max(y)));
        let mut step = spacing;
        while top - bot < 2.0 * step - 1e-6 && step * 0.5 >= CLOSEST_HATCH {
            step *= 0.5;
        }
        let mut k = ((bot - y0) / step).ceil();
        while y0 + k * step < top {
            let y = y0 + k * step;
            k += 1.0;
            let mut xs: Vec<f64> = area
                .iter()
                .filter(|(p, q)| (p.y <= y && y < q.y) || (q.y <= y && y < p.y))
                .map(|(p, q)| p.x + (y - p.y) / (q.y - p.y) * (q.x - p.x))
                .collect();
            xs.sort_by(|a, b| a.total_cmp(b));
            for pair in xs.chunks(2) {
                if pair.len() == 2 && pair[1] - pair[0] > 0.05 {
                    out.push((v2(pair[0], y).rot(a), v2(pair[1], y).rot(a)));
                }
            }
        }
    }
    out
}

/// Cutting-plane symbol in the parent view: chain line with thick ends,
/// arrows in the viewing direction and the section letter at each end.
pub fn cut_line(pr: &Projector, geom: BBox2, c: V3, dsec: V3, label: &str, h: f64, arrow_len: f64, arrow_w: f64) -> Option<Vec<Prim>> {
    let sight = -pr.dir(dsec);
    if sight.len() < 0.99 {
        return None; // the cutting plane is not seen edge-on in this view
    }
    let sight = sight.norm();
    let t = sight.perp();
    let p0 = pr.p(c);
    // span of the line across the geometry
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for (o, d, a, b) in [(p0.x, t.x, geom.min.x, geom.max.x), (p0.y, t.y, geom.min.y, geom.max.y)] {
        if d.abs() < 1e-12 {
            continue;
        }
        let (u, v) = ((a - o) / d, (b - o) / d);
        lo = lo.max(u.min(v));
        hi = hi.min(u.max(v));
    }
    if !lo.is_finite() || !hi.is_finite() || lo > hi {
        lo = -20.0;
        hi = 20.0;
    }
    let ov = 6.0;
    let (e0, e1) = (p0 + t * (lo - ov), p0 + t * (hi + ov));
    let thick = 7.0;
    let mut v = vec![
        Prim::Line { a: e0, b: e1, cls: "cutplane" },
        Prim::Line { a: e0, b: e0 + t * thick, cls: "cutthick" },
        Prim::Line { a: e1 - t * thick, b: e1, cls: "cutthick" },
    ];
    for (e, inward) in [(e0, t), (e1, -t)] {
        let base = e + inward * 1.5;
        let tip = base + sight * 8.0;
        let n = sight.perp() * (arrow_w * 0.5);
        let back = tip - sight * arrow_len;
        v.push(Prim::Line { a: base, b: back, cls: "thin" });
        v.push(Prim::Fill { pts: vec![tip, back + n, back - n] });
        let lp = tip + sight * (1.0 + h * 0.6) - inward * 0.0;
        v.push(Prim::Text { p: v2(lp.x, lp.y - h * 0.4), h: h * 1.2, anchor: Anchor::Middle, rot: 0.0, s: label.to_string(), cls: "title" });
    }
    Some(v)
}

/// The shape of a cut curve, for picking and dimensioning it.
#[derive(Clone, Debug)]
pub enum CutShape {
    /// A straight line between its ends.
    Line(V3, V3),
    /// An arc or a whole circle: centre, axis, radius, whole.
    Circle(V3, V3, f64, bool),
    /// Anything else.
    Curve,
}

/// What the cut curve `pts` is: a line, an arc / circle (every point within a
/// hair of one), or another curve.
pub fn cut_shape(pts: &[V3]) -> CutShape {
    if pts.len() < 2 {
        return CutShape::Curve;
    }
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let tol = 1e-3 * (1.0 + a.dist(b));
    let chord = b - a;
    if chord.len() > 1e-9 && pts.iter().all(|p| (*p - a).cross(chord).len() / chord.len() < tol) {
        return CutShape::Line(a, b);
    }
    // a circle through the first, middle and last points (or, closed, three spread out)
    let n = pts.len();
    let closed = a.dist(b) < 1e-6;
    let (p0, p1, p2) = if closed { (pts[0], pts[n / 3], pts[2 * n / 3]) } else { (a, pts[n / 2], b) };
    let (u, v) = (p1 - p0, p2 - p0);
    let w = u.cross(v);
    if w.len() < 1e-12 {
        return CutShape::Curve;
    }
    let c = p0 + (w.cross(u) * v.dot(v) + v.cross(w) * u.dot(u)) / (2.0 * w.dot(w));
    let r = c.dist(p0);
    let tol = 1e-3 * (1.0 + r);
    if pts.iter().all(|p| (p.dist(c) - r).abs() < tol) {
        return CutShape::Circle(c, w.norm(), r, closed);
    }
    CutShape::Curve
}

/// The `k`-th cut curve of face `fi` by the plane (point c, normal n).
pub fn face_cut(m: &Model, c: V3, n: V3, fi: usize, k: usize) -> Option<Vec<V3>> {
    cut_faces(m, c, n, Some(fi)).into_iter().nth(k).map(|(_, l)| l)
}
