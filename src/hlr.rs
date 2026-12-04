//! Orthographic projection with analytic hidden-line removal.
//!
//! Every model edge (plus silhouettes of curved faces) is sampled; each sample
//! casts a ray towards the viewer and is hidden if the ray meets a face.

use crate::brep::{Curve, Model, SurfKind};
use crate::config::TangentEdges;
use crate::geom::*;
use std::collections::HashMap;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct Projector {
    pub o: V3,
    pub r: V3,
    pub u: V3,
    pub d: V3,
    pub scale: f64,
}

impl Projector {
    pub fn p(&self, q: V3) -> V2 {
        let w = q - self.o;
        v2(w.dot(self.r), w.dot(self.u)) * self.scale
    }
    /// 2D direction of a 3D vector.
    pub fn dir(&self, v: V3) -> V2 {
        v2(v.dot(self.r), v.dot(self.u))
    }
}

#[derive(Clone)]
pub struct ViewLines {
    pub visible: Vec<Vec<V2>>,
    pub hidden: Vec<Vec<V2>>,
    /// Centre lines: (a, b, index into `center_src`).
    pub center: Vec<(V2, V2, usize)>,
    /// The feature each centre line belongs to: (faces?, ids) - the round
    /// faces of an axis or centre mark, or the circle edge of a mark on no face.
    pub center_src: Vec<(bool, Vec<usize>)>,
    /// Outline of the cut faces (section views only), for hatching.
    pub cut: Vec<Vec<V2>>,
    /// The solid each `cut` loop is on (`Face::body`), so each part is hatched on its own.
    pub cut_body: Vec<usize>,
    /// Visible runs of model edges (edge index) and of silhouettes (face
    /// index), for picking.
    pub edge_runs: Vec<(usize, Vec<V2>)>,
    pub sil_runs: Vec<(usize, Vec<V2>)>,
    /// Hidden runs of model edges (edge index), when hidden lines are drawn.
    pub hidden_runs: Vec<(usize, Vec<V2>)>,
    /// The cut outline (section views) by the face it is on: (face, k, run),
    /// `k` counting that face's cut curves (the selector `cut(<face>, k)`), for picking.
    pub cut_runs: Vec<(usize, usize, Vec<V2>)>,
    /// Visible smooth (tangent) edges, drawn as thin witness lines.
    pub tangent: Vec<Vec<V2>>,
}

/// Cutting plane through `c`; material on the +`d` side is removed.
#[derive(Clone, Copy, Debug)]
pub struct Clip {
    pub c: V3,
    pub d: V3,
}

/// The cut face as seen in the view: anything behind the plane that projects
/// inside it is hidden.
struct CutFace<'a> {
    clip: Clip,
    pr: &'a Projector,
    segs: Vec<(V2, V2)>,
}

impl Clip {
    pub fn removed(&self, p: V3, eps: f64) -> bool {
        (p - self.c).dot(self.d) > eps
    }
}

/// Whether the ray p + t d (t > 0) passes through some face: 0 = no, 1 = yes,
/// 2 = it only touches face boundaries (an edge, or the outline of a face).
fn ray_blocked(m: &Model, p: V3, d: V3, eps: f64, clip: Option<&Clip>) -> u8 {
    crate::prof::count("  ray tests");
    let mut touch = 0;
    for f in &m.faces {
        if !f.bbox.expand(eps * 10.0).ray_hits(p, d) {
            continue;
        }
        let hits = if crate::prof::on() { crate::prof::time(&format!("  ray hits: {}", f.surf.type_name()), || f.surf.hits(p, d)) } else { f.surf.hits(p, d) };
        for t in hits {
            let q = p + d * t;
            if t > eps && !clip.is_some_and(|c| c.removed(q, eps)) && (if crate::prof::on() { crate::prof::time(&format!("  in-face test: {}", f.surf.type_name()), || f.contains(q)) } else { f.contains(q) }) {
                if !f.near_boundary(q, eps * 100.0) {
                    return 1;
                }
                touch = 2;
            }
        }
    }
    touch
}

fn occluded(m: &Model, p: V3, d: V3, eps: f64, clip: Option<&Clip>) -> bool {
    match ray_blocked(m, p, d, eps, clip) {
        0 => false,
        1 => true,
        _ => {
            // The ray only touches faces at their boundaries, where whether it
            // is inside a face comes down to rounding. Either it skims past
            // the part (e.g. along its outline: visible), or it runs through
            // the material along a seam between faces (hidden). Rays moved a
            // little to three sides tell which: in the material every one of
            // them goes through a face; skimming past, some get by.
            let (a, b) = {
                let a = d.any_perp().norm();
                (a, d.cross(a).norm())
            };
            let h = eps * 300.0;
            (0..3).all(|k| {
                let ang = 0.3 + k as f64 * std::f64::consts::TAU / 3.0;
                ray_blocked(m, p + (a * ang.cos() + b * ang.sin()) * h, d, eps, clip) == 1
            })
        }
    }
}

/// 0 = cut away, 1 = visible, 2 = hidden. `q` is `p` moved a hair off the
/// solid (see `classify`); the ray to the viewer starts there.
fn state(m: &Model, p: V3, q: V3, d: V3, eps: f64, cf: Option<&CutFace>) -> u8 {
    let clip = cf.map(|c| &c.clip);
    if clip.is_some_and(|c| c.removed(p, eps)) {
        0
    } else if cf.is_some_and(|c| (p - c.clip.c).dot(c.clip.d) < -eps * 10.0 && crate::section::inside(&c.segs, c.pr.p(p))) {
        2
    } else if occluded(m, q, d, eps, clip) {
        2
    } else {
        1
    }
}

fn resample(pts: &[V3], step: f64) -> Vec<V3> {
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        let l = w[0].dist(w[1]);
        let n = ((l / step).ceil() as usize).max(1);
        for k in 1..=n {
            out.push(w[0].lerp(w[1], k as f64 / n as f64));
        }
    }
    out
}

/// Split a 3D polyline into runs by state (see `state`).
///
/// A point of an edge or silhouette lies on the faces it belongs to, so a ray
/// from it to the viewer starts on (or, from a chord of a curve, just inside)
/// those faces, and whether they block it comes down to rounding: that lost
/// whole edges. So each point is first put back on the true curve (`snap`),
/// and the ray starts from it moved a hair out of the solid, along the
/// outward normals of its `faces`; it then never starts on a face.
fn classify(
    m: &Model,
    pts: &[V3],
    faces: &[usize],
    d: V3,
    step: f64,
    eps: f64,
    clip: Option<&CutFace>,
    snap: &dyn Fn(V3) -> V3,
) -> Vec<(Vec<V3>, u8)> {
    let off = |p: V3| {
        let n = faces.iter().filter_map(|&f| m.faces[f].outward_at(p)).fold(V3::default(), |a, b| a + b);
        if n.len() > 1e-9 { p + n.norm() * (eps * 10.0) } else { p }
    };
    let state = |p: V3| state(m, p, off(p), d, eps, clip);
    let s: Vec<V3> = resample(pts, step).into_iter().map(snap).collect();
    let vis: Vec<u8> = s.iter().map(|p| state(*p)).collect();
    let mut runs: Vec<(Vec<V3>, u8)> = vec![(vec![s[0]], vis[0])];
    for i in 1..s.len() {
        if vis[i] != vis[i - 1] {
            // bisect to locate the transition
            let (mut a, mut b) = (s[i - 1], s[i]);
            for _ in 0..10 {
                let mid = snap(a.lerp(b, 0.5));
                if state(mid) == vis[i - 1] {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            let t = snap(a.lerp(b, 0.5));
            runs.last_mut().unwrap().0.push(t);
            runs.push((vec![t], vis[i]));
        }
        runs.last_mut().unwrap().0.push(s[i]);
    }
    // The first/last sample sits on a vertex where visibility is ambiguous;
    // merge single-sample runs into their neighbour.
    runs
}

fn simplify(pts: &[V2], tol: f64) -> Vec<V2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    *keep.last_mut().unwrap() = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let mut best = (0.0, 0);
        for i in a + 1..b {
            let dd = point_seg_dist(pts[i], pts[a], pts[b]);
            if dd > best.0 {
                best = (dd, i);
            }
        }
        if best.0 > tol {
            keep[best.1] = true;
            stack.push((a, best.1));
            stack.push((best.1, b));
        }
    }
    pts.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

fn poly_len(p: &[V2]) -> f64 {
    p.windows(2).map(|w| w[0].dist(w[1])).sum()
}

/// Silhouette curves of curved faces for view direction d.
fn silhouettes(m: &Model, d: V3) -> Vec<(usize, Vec<V3>)> {
    let mut out = Vec::new();
    for (fi, f) in m.faces.iter().enumerate() {
        let fr = &f.surf.fr;
        let (dx, dy, da) = (d.dot(fr.x), d.dot(fr.y), d.dot(fr.z));
        let (v0, v1) = f.v_range();
        if !(v1 > v0) {
            continue;
        }
        let lines: Vec<(f64, Box<dyn Fn(f64) -> V3>)> = match f.surf.kind {
            SurfKind::Cylinder { r } => {
                if da.abs() > 1.0 - 1e-6 {
                    continue;
                }
                let th = dx.atan2(-dy);
                [th, th + PI]
                    .into_iter()
                    .map(|t| {
                        let fr = *fr;
                        let f: Box<dyn Fn(f64) -> V3> =
                            Box::new(move |v| fr.o + fr.x * (r * t.cos()) + fr.y * (r * t.sin()) + fr.z * v);
                        (wrap_2pi(t), f)
                    })
                    .collect()
            }
            SurfKind::Cone { r, semi } => {
                let k = semi.tan();
                let mm = (dx * dx + dy * dy).sqrt();
                if mm < 1e-9 || (k * da / mm).abs() >= 1.0 {
                    continue;
                }
                let phi = dy.atan2(dx);
                let a = (k * da / mm).acos();
                [phi + a, phi - a]
                    .into_iter()
                    .map(|t| {
                        let fr = *fr;
                        let f: Box<dyn Fn(f64) -> V3> = Box::new(move |v| {
                            let rr = r + v * k;
                            fr.o + fr.x * (rr * t.cos()) + fr.y * (rr * t.sin()) + fr.z * v
                        });
                        (wrap_2pi(t), f)
                    })
                    .collect()
            }
            SurfKind::Sphere { r } => {
                // silhouette circle in the plane through the centre normal to d
                let a = d.any_perp();
                let b = d.cross(a);
                let n = 96;
                let mut cur: Vec<V3> = Vec::new();
                for i in 0..=n {
                    let t = i as f64 / n as f64 * std::f64::consts::TAU;
                    let p = fr.o + a * (r * t.cos()) + b * (r * t.sin());
                    if f.contains(p) {
                        cur.push(p);
                    } else if cur.len() > 1 {
                        out.push((fi, std::mem::take(&mut cur)));
                    } else {
                        cur.clear();
                    }
                }
                if cur.len() > 1 {
                    out.push((fi, cur));
                }
                continue;
            }
            SurfKind::Torus { major, minor } => {
                for c in torus_silhouette(f, major, minor, dx, dy, da) {
                    out.push((fi, c));
                }
                continue;
            }
            SurfKind::BSpline(ref b) => {
                for c in f.bspline_contour(&|u, v| b.normal(u, v).map_or(1.0, |n| n.dot(d))) {
                    out.push((fi, c));
                }
                continue;
            }
            _ => continue,
        };
        for (u, g) in lines {
            let n = 64;
            let inside = |i: usize, v: f64| f.contains_uv(v2(u, v)) || f.contains_uv(v2(u, v + (v1 - v0) * 1e-4)) && i == 0 || f.contains_uv(v2(u, v - (v1 - v0) * 1e-4)) && i == n;
            // where the line leaves the face between v = a (inside or not) and v = c
            let edge = |a: f64, c: f64| {
                let a_in = f.contains_uv(v2(u, a));
                let (mut lo, mut hi) = (a, c);
                for _ in 0..40 {
                    let mid = 0.5 * (lo + hi);
                    if f.contains_uv(v2(u, mid)) == a_in {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                if a_in { lo } else { hi }
            };
            let mut cur: Vec<V3> = Vec::new();
            let mut prev: Option<(f64, bool)> = None;
            for i in 0..=n {
                let v = v0 + (v1 - v0) * i as f64 / n as f64;
                let ins = inside(i, v);
                if ins {
                    if let Some((pv, false)) = prev
                        && cur.is_empty()
                    {
                        cur.push(g(edge(pv, v)));
                    }
                    cur.push(g(v));
                } else {
                    if let Some((pv, true)) = prev
                        && !cur.is_empty()
                    {
                        cur.push(g(edge(pv, v)));
                    }
                    if cur.len() > 1 {
                        out.push((fi, std::mem::take(&mut cur)));
                    } else {
                        cur.clear();
                    }
                }
                prev = Some((v, ins));
            }
            if cur.len() > 1 {
                out.push((fi, cur));
            }
        }
    }
    out
}

/// Silhouette of a torus face (e.g. a fillet): the points where the surface
/// normal is square to the view direction. On the torus
/// P(u, w) = o + (R + r cos w)(cos u x + sin u y) + r sin w z the normal is
/// cos w (cos u x + sin u y) + sin w z, so for each tube angle w the
/// silhouette is at m cos(u - phi) = -da tan w, with (dx, dy, da) the view
/// direction in the torus frame, m = |(dx, dy)| and phi = atan2(dy, dx).
fn torus_silhouette(f: &crate::brep::Face, big: f64, r: f64, dx: f64, dy: f64, da: f64) -> Vec<Vec<V3>> {
    let fr = f.surf.fr;
    let tube = |p: V3| {
        let q = fr.local(p);
        q.z.atan2((q.x * q.x + q.y * q.y).sqrt() - big)
    };
    // the arc of tube angles the face covers: the shortest arc holding all its boundary points
    let mut ws: Vec<f64> = f.loop_pts.iter().flatten().map(|p| wrap_2pi(tube(*p))).collect();
    if ws.is_empty() {
        return vec![];
    }
    ws.sort_by(|a, b| a.total_cmp(b));
    let (mut gap, mut w0) = (ws[0] + std::f64::consts::TAU - ws[ws.len() - 1], ws[0]);
    for k in 1..ws.len() {
        if ws[k] - ws[k - 1] > gap {
            gap = ws[k] - ws[k - 1];
            w0 = ws[k];
        }
    }
    let span = (std::f64::consts::TAU - gap).max(1e-9);
    let at = |u: f64, w: f64| fr.o + (fr.x * u.cos() + fr.y * u.sin()) * (big + r * w.cos()) + fr.z * (r * w.sin());
    let inside = |u: f64, w: f64| f.contains_uv(v2(wrap_2pi(u), r * w.sin()));
    let mut out = Vec::new();
    let mut flush = |cur: &mut Vec<V3>| {
        if cur.len() > 1 {
            out.push(std::mem::take(cur));
        } else {
            cur.clear();
        }
    };
    let m = (dx * dx + dy * dy).sqrt();
    if m < 1e-9 {
        // looking along the axis: the outer and inner equators, if on the face
        for w in [0.0, PI] {
            if wrap_2pi(w - w0) > span + 1e-9 {
                continue;
            }
            let mut cur = Vec::new();
            for i in 0..=192 {
                let u = i as f64 / 192.0 * std::f64::consts::TAU;
                if inside(u, w) { cur.push(at(u, w)) } else { flush(&mut cur) }
            }
            flush(&mut cur);
        }
        return out;
    }
    let phi = dy.atan2(dx);
    let n = 48;
    for sign in [1.0, -1.0] {
        // the silhouette point at tube angle w, if on the face
        let point = |w: f64| -> Option<(f64, f64)> {
            let c = -da * w.tan() / m;
            if w.cos().abs() < 1e-12 || c.abs() > 1.0 {
                return None;
            }
            let u = phi + sign * c.acos();
            inside(u, w).then_some((u, w))
        };
        // where it leaves the face between tube angles a (on it or not) and b
        let edge = |a: f64, b: f64| {
            let a_in = point(a).is_some();
            let (mut lo, mut hi) = (a, b);
            for _ in 0..40 {
                let mid = 0.5 * (lo + hi);
                if point(mid).is_some() == a_in {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            point(if a_in { lo } else { hi })
        };
        let mut cur = Vec::new();
        let mut prev: Option<(f64, bool)> = None;
        for i in 0..=n {
            let w = w0 + span * i as f64 / n as f64;
            match point(w) {
                Some((u, w)) => {
                    if let Some((pw, false)) = prev
                        && cur.is_empty()
                        && let Some((eu, ew)) = edge(pw, w)
                    {
                        cur.push(at(eu, ew));
                    }
                    cur.push(at(u, w));
                    prev = Some((w, true));
                }
                None => {
                    if let Some((pw, true)) = prev
                        && let Some((eu, ew)) = edge(pw, w)
                    {
                        cur.push(at(eu, ew));
                    }
                    flush(&mut cur);
                    prev = Some((w, false));
                }
            }
        }
        flush(&mut cur);
    }
    out
}

struct SegGrid {
    cell: f64,
    map: HashMap<(i64, i64), Vec<(V2, V2)>>,
}

impl SegGrid {
    fn new(cell: f64) -> Self {
        SegGrid { cell, map: HashMap::new() }
    }
    fn key(&self, p: V2) -> (i64, i64) {
        ((p.x / self.cell).floor() as i64, (p.y / self.cell).floor() as i64)
    }
    fn insert(&mut self, a: V2, b: V2) {
        let bb = BBox2::new(a, b);
        let (k0, k1) = (self.key(bb.min), self.key(bb.max));
        for i in k0.0..=k1.0 {
            for j in k0.1..=k1.1 {
                self.map.entry((i, j)).or_default().push((a, b));
            }
        }
    }
    fn near(&self, p: V2, tol: f64) -> bool {
        let k = self.key(p);
        for i in k.0 - 1..=k.0 + 1 {
            for j in k.1 - 1..=k.1 + 1 {
                if let Some(v) = self.map.get(&(i, j)) {
                    if v.iter().any(|(a, b)| point_seg_dist(p, *a, *b) < tol) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// Remove parts of `lines` lying on top of lines in `grid` (runs longer than min_len).
fn remove_covered(lines: Vec<Vec<V2>>, grid: &SegGrid, tol: f64, min_len: f64) -> Vec<Vec<V2>> {
    let mut out = Vec::new();
    for l in lines {
        // resample in 2D
        let mut s = vec![l[0]];
        for w in l.windows(2) {
            let n = ((w[0].dist(w[1]) / 0.25).ceil() as usize).max(1);
            for k in 1..=n {
                s.push(w[0].lerp(w[1], k as f64 / n as f64));
            }
        }
        let mut cov: Vec<bool> = s.iter().map(|p| grid.near(*p, tol)).collect();
        // un-cover short covered runs (crossings)
        let mut i = 0;
        while i < s.len() {
            if cov[i] {
                let st = i;
                while i < s.len() && cov[i] {
                    i += 1;
                }
                let len = poly_len(&s[st..i]);
                if len < min_len && !(st == 0 && i == s.len()) {
                    for c in cov.iter_mut().take(i).skip(st) {
                        *c = false;
                    }
                }
            } else {
                i += 1;
            }
        }
        // where the line goes under another, between samples a (free) and b
        let under = |a: V2, b: V2| {
            let (mut lo, mut hi) = (a, b);
            for _ in 0..20 {
                let mid = lo.lerp(hi, 0.5);
                if grid.near(mid, tol) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            lo.lerp(hi, 0.5)
        };
        let mut cur = Vec::new();
        for i in 0..s.len() {
            if !cov[i] {
                // the free part runs right up to the line covering the rest
                if cur.is_empty() && i > 0 {
                    cur.push(under(s[i], s[i - 1]));
                }
                cur.push(s[i]);
            } else if !cur.is_empty() {
                cur.push(under(s[i - 1], s[i]));
                if cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
            }
        }
        if cur.len() > 1 {
            out.push(cur);
        }
    }
    out.into_iter().map(|l| simplify(&l, 0.005)).filter(|l| poly_len(l) > 0.2).collect()
}

/// Hidden-line results by model and view, kept between renders (the editor
/// re-renders the whole drawing after every change; mostly the same views).
static CACHE: std::sync::Mutex<Option<HashMap<String, ViewLines>>> = std::sync::Mutex::new(None);

/// The lines of a view (see `compute_lines`), from the cache when the same
/// model has been drawn the same way before.
pub fn compute(m: &Model, pr: &Projector, hidden: bool, centre: bool, tangent: TangentEdges, clip: Option<Clip>) -> ViewLines {
    let key = format!(
        "{:x}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{}|{:?}|{:?}",
        m.key, pr.o, pr.r, pr.u, pr.d, pr.scale, hidden, centre, tangent, clip.map(|c| (c.c, c.d))
    );
    if m.key != 0
        && let Some(v) = CACHE.lock().ok().and_then(|c| c.as_ref().and_then(|c| c.get(&key).cloned()))
    {
        crate::prof::count("  hidden lines from the cache");
        return v;
    }
    let v = compute_lines(m, pr, hidden, centre, tangent, clip);
    if m.key != 0
        && let Ok(mut c) = CACHE.lock()
    {
        let c = c.get_or_insert_with(HashMap::new);
        if c.len() >= 256 {
            c.clear();
        }
        c.insert(key, v.clone());
    }
    v
}

fn compute_lines(m: &Model, pr: &Projector, hidden: bool, centre: bool, tangent: TangentEdges, clip: Option<Clip>) -> ViewLines {
    let diag = m.diag();
    let step = diag / 300.0;
    let eps = diag * 1e-5;
    // seam edges (both sides on the same periodic face) are not real edges;
    // smooth (tangent) edges, such as the ends of a fillet, are drawn as
    // `tangent` says (not, as thin witness lines, or as ordinary edges)
    // A smooth edge where its face is seen edge-on (the flat face beside a
    // fillet, looked at along the face) lies on the outline: an ordinary edge.
    let edge_on = |i: usize| {
        let e = &m.edges[i];
        let n = e.pts.len().saturating_sub(1);
        e.faces.iter().any(|&f| {
            [n / 4, n / 2, 3 * n / 4].iter().all(|&k| m.faces[f].surf.normal_at(e.pts[k]).is_some_and(|nn| nn.dot(pr.d).abs() < 1e-3))
        })
    };
    let tan_edge: Vec<bool> = (0..m.edges.len()).map(|i| tangent != TangentEdges::Visible && m.smooth_edge(i)).collect();
    // drawn as outline only where no other line already is (see below)
    let outline_tan: Vec<bool> = (0..m.edges.len()).map(|i| tan_edge[i] && edge_on(i)).collect();
    let smooth: Vec<bool> = (0..m.edges.len()).map(|i| tan_edge[i] && !outline_tan[i]).collect();
    let mut curves: Vec<Vec<V3>> = m
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| if e.faces.len() < 2 || smooth[i] && tangent == TangentEdges::None { Vec::new() } else { e.pts.clone() })
        .collect();
    let mut tan_vis: Vec<Vec<V2>> = Vec::new();
    let n_edges = curves.len();
    let sil = crate::prof::time("  silhouettes", || silhouettes(m, pr.d));
    let sil_face: Vec<usize> = sil.iter().map(|s| s.0).collect();
    curves.extend(sil.into_iter().map(|s| s.1));
    let (mut edge_runs, mut sil_runs, mut hidden_runs) = (Vec::new(), Vec::new(), Vec::new());
    // the cut outline lies on the plane, nearest the viewer: always visible
    let mut cut = Vec::new();
    let mut cut_body = Vec::new();
    let mut cut_runs = Vec::new();
    if let Some(cl) = &clip {
        let mut k = 0;
        let mut last = usize::MAX;
        for (fi, c) in crate::prof::time("  section cut", || crate::section::plane_cut_faces(m, cl.c, cl.d)) {
            k = if fi == last { k + 1 } else { 0 };
            last = fi;
            let p2 = simplify(&c.iter().map(|p| pr.p(*p)).collect::<Vec<_>>(), 0.005);
            if poly_len(&p2) > 0.05 {
                cut_runs.push((fi, k, p2.clone()));
                cut.push(p2);
                cut_body.push(m.faces[fi].body);
            }
        }
    }
    let cf = clip.map(|c| CutFace { clip: c, pr, segs: crate::section::closed_segments(&cut) });
    let mut vis2: Vec<Vec<V2>> = Vec::new();
    let mut sil_vis: Vec<Vec<V2>> = Vec::new();
    let mut hid2: Vec<Vec<V2>> = Vec::new();
    let mut out_tan: Vec<Vec<V2>> = Vec::new();
    // each curve split into visible / hidden runs: independent, so spread over the cores
    let classify_curve = |ci: usize| -> Option<Vec<(Vec<V3>, u8)>> {
        let c = &curves[ci];
        if c.len() < 2 {
            return None;
        }
        let proj: Vec<V2> = c.iter().map(|p| pr.p(*p)).collect();
        if poly_len(&proj) < 1e-3 {
            return None; // seen end-on
        }
        // circles and ellipses: points back on the curve (in its plane, at its angle)
        let conic = if ci < n_edges {
            match &m.edges[ci].curve {
                Curve::Circle { fr, r } => Some((*fr, *r, *r)),
                Curve::Ellipse { fr, a, b } => Some((*fr, *a, *b)),
                _ => None,
            }
        } else {
            None
        };
        // silhouettes: points back on their surface (a chord of a curved
        // outline cuts into the material)
        let sil_surf = (ci >= n_edges).then(|| &m.faces[sil_face[ci - n_edges]].surf);
        let snap = |p: V3| match (&conic, sil_surf) {
            (Some((fr, a, b)), _) => {
                let q = fr.local(p);
                let t = (q.y / b).atan2(q.x / a);
                if q.x.abs() + q.y.abs() > 1e-12 { fr.o + fr.x * (a * t.cos()) + fr.y * (b * t.sin()) } else { p }
            }
            (None, Some(sf)) => sf.onto_silhouette(p, pr.d),
            _ => p,
        };
        let faces: &[usize] = if ci < n_edges { &m.edges[ci].faces } else { std::slice::from_ref(&sil_face[ci - n_edges]) };
        let kind = if ci < n_edges { "  classify: edges" } else { "  classify: silhouettes" };
        Some(crate::prof::time(kind, || classify(m, c, faces, pr.d, step, eps, cf.as_ref(), &snap)))
    };
    let classified: Vec<Option<Vec<(Vec<V3>, u8)>>> = {
        let n = curves.len();
        let threads = std::thread::available_parallelism().map_or(1, |t| t.get()).min(16).min(n.max(1));
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut out: Vec<Option<Vec<(Vec<V3>, u8)>>> = (0..n).map(|_| None).collect();
        let parts: Vec<Vec<(usize, Option<Vec<(Vec<V3>, u8)>>)>> = std::thread::scope(|sc| {
            let hs: Vec<_> = (0..threads)
                .map(|_| {
                    sc.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let ci = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if ci >= n {
                                break;
                            }
                            mine.push((ci, classify_curve(ci)));
                        }
                        mine
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().expect("hidden-line worker")).collect()
        });
        for (ci, r) in parts.into_iter().flatten() {
            out[ci] = r;
        }
        out
    };
    for (ci, runs) in classified.into_iter().enumerate() {
        let Some(runs) = runs else { continue };
        for (run, v) in runs {
            let p2: Vec<V2> = run.iter().map(|p| pr.p(*p)).collect();
            let p2 = simplify(&p2, 0.005);
            if poly_len(&p2) < 0.05 {
                continue;
            }
            match v {
                1 if ci < n_edges && smooth[ci] => {
                    edge_runs.push((ci, p2.clone()));
                    tan_vis.push(p2)
                }
                2 if ci < n_edges && smooth[ci] => {}
                1 if ci < n_edges && outline_tan[ci] => {
                    edge_runs.push((ci, p2.clone()));
                    out_tan.push(p2)
                }
                1 if ci < n_edges => {
                    edge_runs.push((ci, p2.clone()));
                    vis2.push(p2)
                }
                1 => {
                    sil_runs.push((sil_face[ci - n_edges], p2.clone()));
                    sil_vis.push(p2)
                }
                2 if hidden => {
                    if ci < n_edges {
                        hidden_runs.push((ci, p2.clone()));
                    }
                    hid2.push(p2)
                }
                _ => {}
            }
        }
    }
    let mut grid = SegGrid::new(2.0);
    for l in &cut {
        for w in l.windows(2) {
            grid.insert(w[0], w[1]);
        }
    }
    // model edges lying in the cutting plane duplicate the outline
    let mut vis2 = remove_covered(vis2, &grid, 0.05, 0.6);
    vis2.extend(cut.iter().cloned());
    let mut grid = SegGrid::new(2.0);
    for l in &vis2 {
        for w in l.windows(2) {
            grid.insert(w[0], w[1]);
        }
    }
    // silhouettes coinciding with real edges are dropped
    let sil_vis = remove_covered(sil_vis, &grid, 0.05, 0.6);
    for l in &sil_vis {
        for w in l.windows(2) {
            grid.insert(w[0], w[1]);
        }
    }
    vis2.extend(sil_vis);
    // tangent edges on the outline: where no other line is drawn
    let out_tan = remove_covered(out_tan, &grid, 0.05, 0.6);
    for l in &out_tan {
        for w in l.windows(2) {
            grid.insert(w[0], w[1]);
        }
    }
    vis2.extend(out_tan);
    // A line stopping just short of another (where it goes behind an
    // outline, or meets a fillet's outline) is taken on to it: the
    // visibility test has a little play next to edges.
    crate::prof::time("  close gaps", || close_gaps(&mut vis2, &tan_vis, 0.3));
    // witness lines coinciding with outlines (e.g. a fillet's end seen end-on) are dropped
    let tangent = remove_covered(tan_vis, &grid, 0.05, 0.6);
    let hid2 = remove_covered(hid2, &grid, 0.08, 0.6);
    // de-duplicate hidden lines against each other
    let mut hgrid = SegGrid::new(2.0);
    let mut hid_out = Vec::new();
    for l in hid2 {
        let kept = remove_covered(vec![l], &hgrid, 0.05, 0.6);
        for k in kept {
            for w in k.windows(2) {
                hgrid.insert(w[0], w[1]);
            }
            hid_out.push(k);
        }
    }
    let (center, center_src) = if centre { centre_lines(m, pr, clip.as_ref(), eps) } else { (vec![], vec![]) };
    ViewLines { visible: vis2, hidden: hid_out, center, center_src, cut, cut_body, edge_runs, sil_runs, hidden_runs, tangent, cut_runs }
}

/// Extend an end of a line that doesn't touch another line to the nearest
/// other line (visible or tangent) within `reach` (sheet mm).
fn close_gaps(lines: &mut [Vec<V2>], also: &[Vec<V2>], reach: f64) {
    // segments by cell, with the line they belong to
    let cell = 2.0;
    let key = |p: V2| ((p.x / cell).floor() as i64, (p.y / cell).floor() as i64);
    let mut grid: HashMap<(i64, i64), Vec<(V2, V2, usize)>> = HashMap::new();
    for (k, l) in lines.iter().chain(also.iter()).enumerate() {
        for w in l.windows(2) {
            let bb = BBox2::new(w[0], w[1]);
            let (k0, k1) = (key(bb.min), key(bb.max));
            for i in k0.0..=k1.0 {
                for j in k0.1..=k1.1 {
                    grid.entry((i, j)).or_default().push((w[0], w[1], k));
                }
            }
        }
    }
    // the nearest point of another line within reach: (distance, point)
    let nearest = |p: V2, own: usize| -> Option<(f64, V2)> {
        let c = key(p);
        let r = (reach / cell).ceil() as i64 + 1;
        let mut best: Option<(f64, V2)> = None;
        for i in c.0 - r..=c.0 + r {
            for j in c.1 - r..=c.1 + r {
                for (a, b, o) in grid.get(&(i, j)).into_iter().flatten() {
                    if *o == own {
                        continue;
                    }
                    let ab = *b - *a;
                    let l2 = ab.dot(ab);
                    let t = if l2 < 1e-18 { 0.0 } else { ((p - *a).dot(ab) / l2).clamp(0.0, 1.0) };
                    let q = *a + ab * t;
                    let dd = q.dist(p);
                    if dd <= reach && best.is_none_or(|b| dd < b.0) {
                        best = Some((dd, q));
                    }
                }
            }
        }
        best
    };
    let mut fixes: Vec<(usize, bool, V2)> = Vec::new();
    for (k, l) in lines.iter().enumerate() {
        if l.len() < 2 || l[0].dist(*l.last().unwrap()) < 1e-6 {
            continue;
        }
        for (start, p) in [(true, l[0]), (false, *l.last().unwrap())] {
            if let Some((dd, q)) = nearest(p, k)
                && dd > 0.02
            {
                fixes.push((k, start, q));
            }
        }
    }
    for (k, start, q) in fixes {
        if start {
            lines[k].insert(0, q);
        } else {
            lines[k].push(q);
        }
    }
}

type CentreLines = (Vec<(V2, V2, usize)>, Vec<(bool, Vec<usize>)>);

fn centre_lines(m: &Model, pr: &Projector, clip: Option<&Clip>, eps: f64) -> CentreLines {
    let ext = 2.5;
    let round = |f: usize| matches!(m.faces[f].surf.kind, SurfKind::Cylinder { .. } | SurfKind::Cone { .. });
    let mut out: Vec<(V2, V2, usize)> = Vec::new();
    let mut src: Vec<(bool, Vec<usize>)> = Vec::new();
    // centre marks: (centre, radius, feature)
    let mut seen_c: Vec<(V2, f64, usize)> = Vec::new();
    for (ei, e) in m.edges.iter().enumerate() {
        if let Curve::Circle { fr, r } = &e.curve {
            // a section shows only the axes of the holes it cuts, no centre marks
            if !(clip.is_none() && fr.z.dot(pr.d).abs() > 1.0 - 1e-6 && e.sweep.abs() >= PI - 1e-6) {
                continue;
            }
            let (c, r) = (pr.p(fr.o), r * pr.scale);
            // the round faces it bounds (or the circle itself)
            let faces: Vec<usize> = e.faces.iter().copied().filter(|&f| round(f)).collect();
            let feat = if faces.is_empty() { (false, vec![ei]) } else { (true, faces) };
            if let Some(k) = seen_c.iter().position(|(q, _, _)| q.dist(c) < 0.01) {
                // concentric circles share one mark (the largest), and every feature
                let si = seen_c[k].2;
                if feat.0 == src[si].0 {
                    for id in feat.1 {
                        if !src[si].1.contains(&id) {
                            src[si].1.push(id);
                        }
                    }
                }
                if r > seen_c[k].1 + 0.01 {
                    seen_c[k].1 = r;
                    out.retain(|x| x.2 != si);
                    out.push((c - v2(r + ext, 0.0), c + v2(r + ext, 0.0), si));
                    out.push((c - v2(0.0, r + ext), c + v2(0.0, r + ext), si));
                }
                continue;
            }
            src.push(feat);
            let si = src.len() - 1;
            seen_c.push((c, r, si));
            out.push((c - v2(r + ext, 0.0), c + v2(r + ext, 0.0), si));
            out.push((c - v2(0.0, r + ext), c + v2(0.0, r + ext), si));
        }
    }
    let mut axes: Vec<(V2, V2, Vec<usize>)> = Vec::new();
    for (fi, f) in m.faces.iter().enumerate() {
        if let SurfKind::Cylinder { .. } | SurfKind::Cone { .. } = f.surf.kind {
            let fr = &f.surf.fr;
            if fr.z.dot(pr.d).abs() > 1e-6 || f.angular_coverage() < 0.5 {
                continue;
            }
            let (v0, v1) = f.v_range();
            if let Some(c) = clip {
                // only features the section plane passes through: the axis is
                // within the radius of the plane (and parallel to it)
                let r = match f.surf.kind {
                    SurfKind::Cylinder { r } => r,
                    SurfKind::Cone { r, semi } => (r + v0 * semi.tan()).abs().max((r + v1 * semi.tan()).abs()),
                    _ => 0.0,
                };
                let n = c.d.norm();
                if fr.z.dot(n).abs() > 1e-6 || (fr.o - c.c).dot(n).abs() >= r - eps {
                    continue;
                }
            }
            let a = pr.p(fr.o + fr.z * v0);
            let b = pr.p(fr.o + fr.z * v1);
            let dir = (b - a).norm();
            let (a, b) = (a - dir * ext, b + dir * ext);
            // merge collinear overlapping axes
            if let Some(ax) = axes.iter_mut().find(|(p, q, _)| {
                point_seg_dist(a, *p - (*q - *p) * 100.0, *q + (*q - *p) * 100.0) < 0.01
                    && point_seg_dist(b, *p - (*q - *p) * 100.0, *q + (*q - *p) * 100.0) < 0.01
            }) {
                let pts = [ax.0, ax.1, a, b];
                let d0 = (ax.1 - ax.0).norm();
                let mn = *pts.iter().min_by(|x, y| x.dot(d0).total_cmp(&y.dot(d0))).unwrap();
                let mx = *pts.iter().max_by(|x, y| x.dot(d0).total_cmp(&y.dot(d0))).unwrap();
                ax.0 = mn;
                ax.1 = mx;
                ax.2.push(fi);
            } else {
                axes.push((a, b, vec![fi]));
            }
        }
    }
    for (a, b, faces) in axes {
        src.push((true, faces));
        out.push((a, b, src.len() - 1));
    }
    (out, src)
}
