//! Boundary-representation model built from STEP entities.
//!
//! Supports the analytic subset used by most mechanical parts: planes,
//! cylinders, cones, spheres, tori (topology only), lines, circles, ellipses
//! and (rational) B-spline curves.

use crate::geom::*;
use crate::step::{Ent, P, StepFile};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub o: V3,
    pub x: V3,
    pub y: V3,
    pub z: V3,
}

impl Frame {
    pub fn local(&self, p: V3) -> V3 {
        let q = p - self.o;
        v3(q.dot(self.x), q.dot(self.y), q.dot(self.z))
    }
}

#[derive(Clone, Debug)]
pub enum Curve {
    Line { dir: V3 },
    Circle { fr: Frame, r: f64 },
    Ellipse { fr: Frame, a: f64, b: f64 },
    Spline { deg: usize, ctrl: Vec<V3>, weights: Option<Vec<f64>>, knots: Vec<f64> },
    Other(String),
}

impl Curve {
    pub fn type_name(&self) -> &str {
        match self {
            Curve::Line { .. } => "LINE",
            Curve::Circle { .. } => "CIRCLE",
            Curve::Ellipse { .. } => "ELLIPSE",
            Curve::Spline { .. } => "BSPLINE",
            Curve::Other(_) => "OTHER",
        }
    }
}

#[derive(Clone, Debug)]
pub enum SurfKind {
    Plane,
    Cylinder { r: f64 },
    Cone { r: f64, semi: f64 },
    Sphere { r: f64 },
    Torus { major: f64, minor: f64 },
    BSpline(Box<BSurf>),
    Other(String),
}

#[derive(Clone, Debug)]
pub struct Surface {
    pub kind: SurfKind,
    pub fr: Frame,
}

impl Surface {
    pub fn type_name(&self) -> &str {
        match &self.kind {
            SurfKind::Plane => "PLANE",
            SurfKind::Cylinder { .. } => "CYLINDER",
            SurfKind::Cone { .. } => "CONE",
            SurfKind::Sphere { .. } => "SPHERE",
            SurfKind::Torus { .. } => "TORUS",
            SurfKind::BSpline(b) => b.name,
            SurfKind::Other(_) => "OTHER",
        }
    }
    /// Unit normal at a point on the surface (either sense), if the surface type is known.
    pub fn normal_at(&self, p: V3) -> Option<V3> {
        let fr = &self.fr;
        let q = fr.local(p);
        let radial = || {
            let l = (q.x * q.x + q.y * q.y).sqrt();
            (l > 1e-12).then(|| (fr.x * q.x + fr.y * q.y) * (1.0 / l))
        };
        let n = match &self.kind {
            SurfKind::Plane => fr.z,
            SurfKind::Cylinder { .. } => radial()?,
            SurfKind::Cone { semi, .. } => radial()? - fr.z * semi.tan(),
            SurfKind::Sphere { .. } => p - fr.o,
            SurfKind::Torus { major, .. } => p - (fr.o + radial()? * *major),
            SurfKind::BSpline(b) => {
                let (u, v) = b.param(p);
                b.normal(u, v)?
            }
            SurfKind::Other(_) => return None,
        };
        (n.len() > 1e-12).then(|| n.norm())
    }
    /// The point of the surface nearest p (for points meant to be on it).
    pub fn project(&self, p: V3) -> V3 {
        let fr = &self.fr;
        let q = fr.local(p);
        let rho = (q.x * q.x + q.y * q.y).sqrt();
        let er = if rho > 1e-12 { (fr.x * q.x + fr.y * q.y) / rho } else { fr.x };
        match &self.kind {
            SurfKind::Plane => p - fr.z * (p - fr.o).dot(fr.z),
            SurfKind::Cylinder { r } => fr.o + er * *r + fr.z * q.z,
            SurfKind::Cone { r, semi } => {
                // nearest point on the line rho = r + z tan(semi) in the (rho, z) half-plane
                let dir = v2(semi.sin(), semi.cos());
                let t = (v2(rho, q.z) - v2(*r, 0.0)).dot(dir);
                let (rr, z) = (r + dir.x * t, dir.y * t);
                fr.o + er * rr + fr.z * z
            }
            SurfKind::Sphere { r } => {
                let w = p - fr.o;
                if w.len() > 1e-12 { fr.o + w.norm() * *r } else { p }
            }
            SurfKind::Torus { major, minor } => {
                let t = v2(rho - major, q.z);
                let t = if t.len() > 1e-12 { t.norm() * *minor } else { v2(*minor, 0.0) };
                fr.o + er * (major + t.x) + fr.z * t.y
            }
            SurfKind::BSpline(b) => {
                let (u, v) = b.param(p);
                b.eval(u, v)
            }
            SurfKind::Other(_) => p,
        }
    }
    /// A point of the silhouette for view direction d near p (p near it):
    /// on the surface, with the normal square to d.
    pub fn onto_silhouette(&self, p: V3, d: V3) -> V3 {
        let p = self.project(p);
        let fr = &self.fr;
        match &self.kind {
            SurfKind::Sphere { r } => {
                let w = p - fr.o;
                let w = w - d * w.dot(d);
                if w.len() > 1e-12 { fr.o + w.norm() * *r } else { p }
            }
            SurfKind::Torus { major, minor } => {
                // at the point's tube angle w, the silhouette is at m cos(u - phi) = -da tan w
                let q = fr.local(p);
                let w = q.z.atan2((q.x * q.x + q.y * q.y).sqrt() - major);
                let (dx, dy, da) = (d.dot(fr.x), d.dot(fr.y), d.dot(fr.z));
                let m = (dx * dx + dy * dy).sqrt();
                let c = if w.cos().abs() < 1e-12 || m < 1e-12 { 2.0 } else { -da * w.tan() / m };
                if c.abs() > 1.0 {
                    return p;
                }
                let phi = dy.atan2(dx);
                let u0 = q.y.atan2(q.x);
                let u = [phi + c.acos(), phi - c.acos()].into_iter().min_by(|a, b| wrap_pi(a - u0).abs().total_cmp(&wrap_pi(b - u0).abs())).unwrap();
                fr.o + (fr.x * u.cos() + fr.y * u.sin()) * (major + minor * w.cos()) + fr.z * (minor * w.sin())
            }
            SurfKind::BSpline(b) => {
                // Newton on g = n . d along its gradient in (u, v)
                let (mut u, mut v) = b.param(p);
                let ((u0, u1), (v0, v1)) = (b.urange(), b.vrange());
                let (hu, hv) = ((u1 - u0) * 1e-5, (v1 - v0) * 1e-5);
                let g = |u: f64, v: f64| b.normal(u, v).map_or(0.0, |n| n.dot(d));
                for _ in 0..6 {
                    let g0 = g(u, v);
                    if g0.abs() < 1e-10 {
                        break;
                    }
                    let (gu, gv) = ((g(u + hu, v) - g(u - hu, v)) / (2.0 * hu), (g(u, v + hv) - g(u, v - hv)) / (2.0 * hv));
                    let n2 = gu * gu + gv * gv;
                    if n2 < 1e-300 {
                        break;
                    }
                    (u, v) = b.wrap(u - g0 * gu / n2, v - g0 * gv / n2);
                }
                b.eval(u, v)
            }
            _ => p,
        }
    }
    pub fn periodic(&self) -> bool {
        match &self.kind {
            SurfKind::Plane | SurfKind::Other(_) => false,
            SurfKind::BSpline(b) => b.closed_u || b.closed_v,
            _ => true,
        }
    }
    /// Parametric coordinates used for point-in-face tests.
    pub fn uv(&self, p: V3) -> V2 {
        if let SurfKind::BSpline(b) = &self.kind {
            return b.uv(p);
        }
        let q = self.fr.local(p);
        if self.periodic() { v2(wrap_2pi(q.y.atan2(q.x)), q.z) } else { v2(q.x, q.y) }
    }
    /// Parameters t of intersections of the line p + t d with the surface.
    pub fn hits(&self, p: V3, d: V3) -> Vec<f64> {
        let fr = &self.fr;
        let w = p - fr.o;
        let solve = |a: f64, b: f64, c: f64| -> Vec<f64> {
            if a.abs() < 1e-14 {
                if b.abs() < 1e-14 {
                    return vec![];
                }
                return vec![-c / b];
            }
            let disc = b * b - 4.0 * a * c;
            if disc < 0.0 {
                return vec![];
            }
            let s = disc.sqrt();
            vec![(-b - s) / (2.0 * a), (-b + s) / (2.0 * a)]
        };
        match self.kind {
            SurfKind::Plane => {
                let den = fr.z.dot(d);
                if den.abs() < 1e-9 {
                    return vec![];
                }
                vec![fr.z.dot(fr.o - p) / den]
            }
            SurfKind::Cylinder { r } => {
                let wp = w - fr.z * w.dot(fr.z);
                let dp = d - fr.z * d.dot(fr.z);
                solve(dp.dot(dp), 2.0 * wp.dot(dp), wp.dot(wp) - r * r)
            }
            SurfKind::Cone { r, semi } => {
                let k = semi.tan();
                let wa = w.dot(fr.z);
                let da = d.dot(fr.z);
                let wp = w - fr.z * wa;
                let dp = d - fr.z * da;
                let r0 = r + wa * k;
                let a = dp.dot(dp) - da * da * k * k;
                let b = 2.0 * (wp.dot(dp) - r0 * da * k);
                let c = wp.dot(wp) - r0 * r0;
                solve(a, b, c).into_iter().filter(|t| r + (wa + t * da) * k >= -1e-9).collect()
            }
            SurfKind::Sphere { r } => solve(d.dot(d), 2.0 * w.dot(d), w.dot(w) - r * r),
            SurfKind::Torus { major, minor } => {
                // within the bounding sphere, sign changes of the implicit
                // (|q_xy| - R)^2 + q_z^2 - r^2, refined by bisection
                let big = major + minor;
                let dd = d.dot(d);
                let Some(&[t0, t1]) = solve(dd, 2.0 * w.dot(d), w.dot(w) - big * big).get(..2).and_then(|s| <&[f64; 2]>::try_from(s).ok()) else {
                    return vec![];
                };
                let f = |t: f64| {
                    let q = fr.local(p + d * t);
                    let a = (q.x * q.x + q.y * q.y).sqrt() - major;
                    a * a + q.z * q.z - minor * minor
                };
                let n = 400;
                let mut out = Vec::new();
                let mut ta = t0;
                let mut fa = f(ta);
                for i in 1..=n {
                    let tb = t0 + (t1 - t0) * i as f64 / n as f64;
                    let fb = f(tb);
                    if (fa < 0.0) != (fb < 0.0) {
                        let (mut lo, mut hi, flo) = (ta, tb, fa);
                        for _ in 0..50 {
                            let mid = 0.5 * (lo + hi);
                            if (f(mid) < 0.0) == (flo < 0.0) {
                                lo = mid;
                            } else {
                                hi = mid;
                            }
                        }
                        out.push(0.5 * (lo + hi));
                    }
                    ta = tb;
                    fa = fb;
                }
                out
            }
            SurfKind::BSpline(ref b) => b.hits(p, d),
            _ => vec![],
        }
    }
}

/// A B-spline surface (rational or not) of a STEP file, with a grid of
/// points on it for finding parameters and intersecting rays.
#[derive(Clone)]
pub struct BSurf {
    du: usize,
    dv: usize,
    nu: usize,
    nv: usize,
    /// control points times their weights, and the weight; [i * nv + j]
    cw: Vec<[f64; 4]>,
    ku: Vec<f64>,
    kv: Vec<f64>,
    pub closed_u: bool,
    pub closed_v: bool,
    /// What it is in the STEP file: BSPLINE, or the EXTRUSION or REVOLUTION
    /// of a curve (drawn as the B-spline surface that is exactly the same).
    pub name: &'static str,
    gu: usize,
    gv: usize,
    grid: Vec<V3>,
    /// The diagonal of the grid's box.
    size: f64,
    /// How far the surface goes at most from one 4th grid point to the next.
    reach: f64,
    /// Blocks of grid cells with their bounding boxes, so a ray skips most
    /// of the surface: (cell rows i0..i1, columns j0..j1, box).
    blocks: Vec<(usize, usize, usize, usize, BBox3)>,
}

/// The highest degree of a spline surface (STEP files keep far below it).
const MAX_DEG: usize = 25;

/// The B-spline basis functions of span `k` that aren't 0 at t, and their derivatives.
fn basis(deg: usize, knots: &[f64], k: usize, t: f64) -> ([f64; MAX_DEG + 1], [f64; MAX_DEG + 1]) {
    let (mut n, mut dn) = ([0.0; MAX_DEG + 1], [0.0; MAX_DEG + 1]);
    n[0] = 1.0;
    for p in 1..=deg {
        // degree p from degree p - 1: n[i] is function k - p + i
        let low = n;
        n[..=p].fill(0.0);
        for i in 0..p {
            let (a, b) = (knots[k + 1 + i - p], knots[k + 1 + i]);
            let q = if b - a < 1e-15 { 0.0 } else { low[i] / (b - a) };
            n[i] += (b - t) * q;
            n[i + 1] += (t - a) * q;
            if p == deg {
                dn[i] -= deg as f64 * q;
                dn[i + 1] += deg as f64 * q;
            }
        }
    }
    (n, dn)
}

fn knot_span(deg: usize, n: usize, knots: &[f64], t: f64) -> usize {
    (deg + knots[deg + 1..n].partition_point(|k| t >= *k)).min(n - 1)
}

impl std::fmt::Debug for BSurf {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "BSurf {{ degree: {}x{}, control points: {}x{}{} }}", self.du, self.dv, self.nu, self.nv, if self.closed_u || self.closed_v { ", closed" } else { "" })
    }
}

impl BSurf {
    pub fn new(du: usize, dv: usize, ctrl: Vec<Vec<V3>>, w: Option<Vec<Vec<f64>>>, ku: Vec<f64>, kv: Vec<f64>) -> Option<BSurf> {
        let nu = ctrl.len();
        let nv = ctrl.first()?.len();
        if du == 0 || dv == 0 || du > MAX_DEG || dv > MAX_DEG || nu <= du || nv <= dv || ctrl.iter().any(|r| r.len() != nv) || ku.len() != nu + du + 1 || kv.len() != nv + dv + 1 {
            return None;
        }
        let mut cw = Vec::with_capacity(nu * nv);
        for i in 0..nu {
            for j in 0..nv {
                let wt = w.as_ref().and_then(|w| w.get(i)?.get(j).copied()).unwrap_or(1.0);
                let p = ctrl[i][j];
                cw.push([p.x * wt, p.y * wt, p.z * wt, wt]);
            }
        }
        // four cells a control point, so a wavy surface isn't stepped over
        let (mut gu, mut gv) = ((4 * nu).clamp(16, 400), (4 * nv).clamp(16, 400));
        while gu * gv > 20_000 && gu.max(gv) > 96 {
            if gu >= gv { gu = (gu * 3 / 4).max(96) } else { gv = (gv * 3 / 4).max(96) }
        }
        let mut b = BSurf { du, dv, nu, nv, cw, ku, kv, closed_u: false, closed_v: false, name: "BSPLINE", gu, gv, grid: vec![], size: 0.0, reach: 0.0, blocks: vec![] };
        let (u0, u1) = b.urange();
        let (v0, v1) = b.vrange();
        b.grid = (0..=gu).flat_map(|i| (0..=gv).map(move |j| (u0 + (u1 - u0) * i as f64 / gu as f64, v0 + (v1 - v0) * j as f64 / gv as f64))).map(|(u, v)| b.eval(u, v)).collect();
        let size = b.grid.iter().fold(BBox3::default(), |mut bb, p| {
            bb.add(*p);
            bb
        });
        b.size = size.max.dist(size.min);
        for i in 0..=gu {
            for j in 0..=gv {
                let p = b.grid[i * (gv + 1) + j];
                let along = |q: usize| b.grid[q].dist(p) * 4.0;
                let du = if i < gu { along((i + 1) * (gv + 1) + j) } else { 0.0 };
                let dv = if j < gv { along(i * (gv + 1) + j + 1) } else { 0.0 };
                b.reach = b.reach.max(du + dv);
            }
        }
        let tol = b.size * 1e-6 + 1e-9;
        const BLOCK: usize = 8;
        for i0 in (0..gu).step_by(BLOCK) {
            for j0 in (0..gv).step_by(BLOCK) {
                let (i1, j1) = ((i0 + BLOCK).min(gu), (j0 + BLOCK).min(gv));
                let mut bb = BBox3::default();
                for i in i0..=i1 {
                    for j in j0..=j1 {
                        bb.add(b.grid[i * (gv + 1) + j]);
                    }
                }
                b.blocks.push((i0, i1, j0, j1, bb.expand(tol * 10.0)));
            }
        }
        b.closed_u = (0..=4).all(|k| {
            let v = v0 + (v1 - v0) * k as f64 / 4.0;
            b.eval(u0, v).dist(b.eval(u1, v)) < tol
        });
        b.closed_v = !b.closed_u
            && (0..=4).all(|k| {
                let u = u0 + (u1 - u0) * k as f64 / 4.0;
                b.eval(u, v0).dist(b.eval(u, v1)) < tol
            });
        Some(b)
    }
    pub fn urange(&self) -> (f64, f64) {
        (self.ku[self.du], self.ku[self.nu])
    }
    pub fn vrange(&self) -> (f64, f64) {
        (self.kv[self.dv], self.kv[self.nv])
    }
    pub fn eval(&self, u: f64, v: f64) -> V3 {
        self.derivs(u, v).0
    }
    /// The point and its derivatives along u and v.
    fn derivs(&self, u: f64, v: f64) -> (V3, V3, V3) {
        let ((u0, u1), (v0, v1)) = (self.urange(), self.vrange());
        let (u, v) = (u.clamp(u0, u1), v.clamp(v0, v1));
        let ks = knot_span(self.du, self.nu, &self.ku, u);
        let kt = knot_span(self.dv, self.nv, &self.kv, v);
        let (nu, du) = basis(self.du, &self.ku, ks, u);
        let (nv, dv) = basis(self.dv, &self.kv, kt, v);
        let (mut h, mut hu, mut hv) = ([0.0; 4], [0.0; 4], [0.0; 4]);
        for i in 0..=self.du {
            let row = (ks - self.du + i) * self.nv + kt - self.dv;
            for j in 0..=self.dv {
                let c = &self.cw[row + j];
                let (f, fu, fv) = (nu[i] * nv[j], du[i] * nv[j], nu[i] * dv[j]);
                for k in 0..4 {
                    h[k] += f * c[k];
                    hu[k] += fu * c[k];
                    hv[k] += fv * c[k];
                }
            }
        }
        let w = if h[3].abs() < 1e-15 { 1.0 } else { h[3] };
        let p = v3(h[0] / w, h[1] / w, h[2] / w);
        let by = |d: [f64; 4]| (v3(d[0], d[1], d[2]) - p * d[3]) / w;
        (p, by(hu), by(hv))
    }
    /// Unit normal at (u, v) (either sense).
    pub fn normal(&self, u: f64, v: f64) -> Option<V3> {
        let (_, su, sv) = self.derivs(u, v);
        let n = su.cross(sv);
        if n.len() > 1e-12 {
            return Some(n.norm());
        }
        // a degenerate point (a pole): a hair inside the domain
        let ((u0, u1), (v0, v1)) = (self.urange(), self.vrange());
        let (u2, v2) = (u + (0.5 * (u0 + u1) - u) * 1e-4, v + (0.5 * (v0 + v1) - v) * 1e-4);
        let (_, su, sv) = self.derivs(u2, v2);
        let n = su.cross(sv);
        (n.len() > 1e-12).then(|| n.norm())
    }
    pub fn wrap(&self, u: f64, v: f64) -> (f64, f64) {
        let ((u0, u1), (v0, v1)) = (self.urange(), self.vrange());
        let u = if self.closed_u { u0 + (u - u0).rem_euclid(u1 - u0) } else { u.clamp(u0, u1) };
        let v = if self.closed_v { v0 + (v - v0).rem_euclid(v1 - v0) } else { v.clamp(v0, v1) };
        (u, v)
    }
    /// Parameters of the point of the surface nearest p.
    pub fn param(&self, p: V3) -> (f64, f64) {
        let ((u0, u1), (v0, v1)) = (self.urange(), self.vrange());
        // the nearest grid point: on every 4th point first, then around the best of those
        let at = |i: usize, j: usize| self.grid[i * (self.gv + 1) + j].dist(p);
        let st = 4;
        let around = |bi: usize, bj: usize| {
            let mut best = (f64::MAX, bi, bj);
            for i in bi.saturating_sub(st)..=(bi + st).min(self.gu) {
                for j in bj.saturating_sub(st)..=(bj + st).min(self.gv) {
                    let d = at(i, j);
                    if d < best.0 {
                        best = (d, i, j);
                    }
                }
            }
            best
        };
        // from there by Newton steps, shortened while they lead away from p
        let descend = |i: usize, j: usize| {
            let (mut u, mut v) = (u0 + (u1 - u0) * i as f64 / self.gu as f64, v0 + (v1 - v0) * j as f64 / self.gv as f64);
            let (mut s, mut su, mut sv) = self.derivs(u, v);
            for _ in 0..20 {
                let r = p - s;
                let (a, b, c) = (su.dot(su), su.dot(sv), sv.dot(sv));
                let (e, f) = (su.dot(r), sv.dot(r));
                let det = a * c - b * b;
                if det.abs() < 1e-300 {
                    break;
                }
                let (mut du, mut dv) = ((c * e - b * f) / det, (a * f - b * e) / det);
                let mut better = false;
                for _ in 0..6 {
                    let (un, vn) = self.wrap(u + du, v + dv);
                    let next = self.derivs(un, vn);
                    if next.0.dist(p) <= r.len() {
                        (u, v) = (un, vn);
                        (s, su, sv) = next;
                        better = true;
                        break;
                    }
                    (du, dv) = (du * 0.5, dv * 0.5);
                }
                if !better || (du.abs() < (u1 - u0) * 1e-12 && dv.abs() < (v1 - v0) * 1e-12) {
                    break;
                }
            }
            (s.dist(p), u, v)
        };
        let mut coarse: Vec<(f64, usize, usize)> = Vec::with_capacity((self.gu / st + 1) * (self.gv / st + 1));
        for i in (0..=self.gu).step_by(st) {
            for j in (0..=self.gv).step_by(st) {
                coarse.push((at(i, j), i, j));
            }
        }
        let first = coarse.iter().copied().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        let near = around(first.1, first.2);
        let mut best = descend(near.1, near.2);
        // Off the surface: p may be nearer another part of it (the other side
        // of a sharp tip), so try the next nearest places too.
        if best.0 > 1e-3 * near.0 && best.0 > 1e-7 * self.size {
            let mut tried = vec![(first.1, first.2)];
            for _ in 0..3 {
                let apart = |c: &(f64, usize, usize)| tried.iter().all(|t| c.1.abs_diff(t.0) > st || c.2.abs_diff(t.1) > st);
                let Some(c) = coarse.iter().copied().filter(apart).min_by(|a, b| a.0.total_cmp(&b.0)) else { break };
                if c.0 > best.0 + self.reach {
                    break; // nothing round there is nearer
                }
                tried.push((c.1, c.2));
                let n = around(c.1, c.2);
                let d = descend(n.1, n.2);
                if d.0 < best.0 {
                    best = d;
                }
            }
        }
        (best.1, best.2)
    }
    /// Face-test coordinates: the closed direction (if any) as an angle in x.
    pub fn uv(&self, p: V3) -> V2 {
        let (u, v) = self.param(p);
        self.to_uv(u, v)
    }
    pub fn to_uv(&self, u: f64, v: f64) -> V2 {
        let ((u0, u1), (v0, v1)) = (self.urange(), self.vrange());
        if self.closed_u {
            v2(TAU * (u - u0) / (u1 - u0), v)
        } else if self.closed_v {
            v2(TAU * (v - v0) / (v1 - v0), u)
        } else {
            v2(u, v)
        }
    }
    /// Parameters t of the intersections of the line p + t d with the
    /// surface: triangles of the grid, then Newton on S(u, v) = p + t d.
    pub fn hits(&self, p: V3, d: V3) -> Vec<f64> {
        let ((u0, u1), (v0, v1)) = (self.urange(), self.vrange());
        let g = |i: usize, j: usize| self.grid[i * (self.gv + 1) + j];
        let mut out: Vec<f64> = Vec::new();
        let tol = self.grid[0].dist(self.grid[self.grid.len() / 2]).max(1e-3) * 1e-5;
        for &(i0, i1, j0, j1, ref bb) in &self.blocks {
            if !bb.ray_hits(p, d) {
                continue;
            }
            for i in i0..i1 {
                for j in j0..j1 {
                    let (a, b, c, e) = (g(i, j), g(i + 1, j), g(i + 1, j + 1), g(i, j + 1));
                    for (t0, t1, t2, uv) in [(a, b, c, [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]), (a, c, e, [(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)])] {
                        let Some((t, bu, bv)) = tri_hit(p, d, t0, t1, t2) else { continue };
                        // start Newton from the hit's place in the cell
                        let fu = uv[0].0 * (1.0 - bu - bv) + uv[1].0 * bu + uv[2].0 * bv;
                        let fv = uv[0].1 * (1.0 - bu - bv) + uv[1].1 * bu + uv[2].1 * bv;
                        let mut u = u0 + (u1 - u0) * (i as f64 + fu) / self.gu as f64;
                        let mut v = v0 + (v1 - v0) * (j as f64 + fv) / self.gv as f64;
                        let mut t = t;
                        let mut miss = f64::INFINITY;
                        for _ in 0..12 {
                            let (s, su, sv) = self.derivs(u, v);
                            let r = s - (p + d * t);
                            miss = r.len();
                            // [su sv -d] (du dv dt) = -r
                            let m = [[su.x, sv.x, -d.x], [su.y, sv.y, -d.y], [su.z, sv.z, -d.z]];
                            let Some(x) = solve3(m, [-r.x, -r.y, -r.z]) else { break };
                            (u, v) = self.wrap(u + x[0], v + x[1]);
                            t += x[2];
                            if x[2].abs() < 1e-12 {
                                break;
                            }
                        }
                        // (a triangle can stand proud of the surface, and be hit where it isn't)
                        if miss < tol && !out.iter().any(|o| (o - t).abs() < 1e-7) {
                            out.push(t);
                        }
                    }
                }
            }
        }
        out
    }
}

/// A curve as a (rational) B-spline: degree, control points, weights, knots.
fn curve_nurbs(c: &Curve) -> Option<(usize, Vec<V3>, Vec<f64>, Vec<f64>)> {
    match c {
        Curve::Spline { deg, ctrl, weights, knots } if ctrl.len() > *deg && knots.len() == ctrl.len() + deg + 1 => {
            Some((*deg, ctrl.clone(), weights.clone().unwrap_or_else(|| vec![1.0; ctrl.len()]), knots.clone()))
        }
        Curve::Circle { fr, r } => Some(conic_nurbs(fr, *r, *r)),
        Curve::Ellipse { fr, a, b } => Some(conic_nurbs(fr, *a, *b)),
        _ => None,
    }
}

const TURN_KNOTS: [f64; 12] = [0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0];

/// The whole ellipse (or circle) as four rational quadratic arcs.
fn conic_nurbs(fr: &Frame, a: f64, b: f64) -> (usize, Vec<V3>, Vec<f64>, Vec<f64>) {
    let (mut pts, mut ws) = (Vec::new(), Vec::new());
    for (x, y, w) in turn_points() {
        pts.push(fr.o + fr.x * (a * x) + fr.y * (b * y));
        ws.push(w);
    }
    (2, pts, ws, TURN_KNOTS.to_vec())
}

/// Control points (x, y, weight) of the unit circle.
fn turn_points() -> [(f64, f64, f64); 9] {
    let h = std::f64::consts::FRAC_1_SQRT_2;
    [(1., 0., 1.), (1., 1., h), (0., 1., 1.), (-1., 1., h), (-1., 0., 1.), (-1., -1., h), (0., -1., 1.), (1., -1., h), (1., 0., 1.)]
}

impl BSurf {
    /// The curve moved along `dir`, long enough to reach all of `pts` (the face's boundary).
    fn extrusion(c: &Curve, dir: V3, pts: &[V3]) -> Option<BSurf> {
        let (deg, ctrl, w, knots) = curve_nurbs(c)?;
        let range = |ps: &[V3]| ps.iter().map(|p| p.dot(dir)).fold((f64::INFINITY, f64::NEG_INFINITY), |a, x| (a.0.min(x), a.1.max(x)));
        let ((c0, c1), (p0, p1)) = (range(&ctrl), range(pts));
        if !p0.is_finite() {
            return None;
        }
        let pad = (p1 - p0 + c1 - c0) * 1e-3 + 1e-6;
        let (v0, v1) = (p0 - c1 - pad, p1 - c0 + pad);
        let rows = ctrl.iter().map(|p| vec![*p + dir * v0, *p + dir * v1]).collect();
        let ws = w.iter().map(|w| vec![*w; 2]).collect();
        let mut b = BSurf::new(deg, 1, rows, Some(ws), knots, vec![v0, v0, v1, v1])?;
        b.name = "EXTRUSION";
        Some(b)
    }
    /// The curve turned about the axis (point o, direction z).
    fn revolution(c: &Curve, o: V3, z: V3) -> Option<BSurf> {
        let (deg, ctrl, w, knots) = curve_nurbs(c)?;
        let (mut rows, mut ws) = (Vec::new(), Vec::new());
        for (x, y, wt) in turn_points() {
            rows.push(
                ctrl.iter()
                    .map(|p| {
                        let on = o + z * (*p - o).dot(z);
                        let e = *p - on;
                        on + e * x + z.cross(e) * y
                    })
                    .collect(),
            );
            ws.push(w.iter().map(|w| w * wt).collect());
        }
        let mut b = BSurf::new(2, deg, rows, Some(ws), TURN_KNOTS.to_vec(), knots)?;
        b.name = "REVOLUTION";
        Some(b)
    }
}

/// Ray / triangle (Moller-Trumbore): (t, barycentric b1, b2).
fn tri_hit(p: V3, d: V3, a: V3, b: V3, c: V3) -> Option<(f64, f64, f64)> {
    let (e1, e2) = (b - a, c - a);
    let h = d.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-14 {
        return None;
    }
    let s = p - a;
    let bu = s.dot(h) / det;
    if !(-1e-6..=1.0 + 1e-6).contains(&bu) {
        return None;
    }
    let q = s.cross(e1);
    let bv = d.dot(q) / det;
    if bv < -1e-6 || bu + bv > 1.0 + 1e-6 {
        return None;
    }
    Some((e2.dot(q) / det, bu, bv))
}

fn solve3(m: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(m);
    if d.abs() < 1e-300 {
        return None;
    }
    let mut x = [0.0; 3];
    for (k, xk) in x.iter_mut().enumerate() {
        let mut mk = m;
        for r in 0..3 {
            mk[r][k] = b[r];
        }
        *xk = det(mk) / d;
    }
    Some(x)
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub v0: usize,
    pub v1: usize,
    pub curve: Curve,
    /// Sampled polyline from v0 to v1.
    pub pts: Vec<V3>,
    pub faces: Vec<usize>,
    pub center: V3,
    /// Signed sweep for circles/ellipses (radians), 0 otherwise.
    pub sweep: f64,
}

#[derive(Clone, Debug)]
pub struct Face {
    pub surf: Surface,
    pub same_sense: bool,
    pub loops: Vec<Vec<(usize, bool)>>,
    pub loop_pts: Vec<Vec<V3>>,
    pub uv_loops: Vec<Vec<V2>>,
    pub bbox: BBox3,
    pub center: V3,
    pub edges: Vec<usize>,
    /// Torus faces: the tube angle the point-in-face test starts from (see `face_uv`).
    tube: Option<f64>,
    /// The point-in-face test starts inside the face (see `wrong_way`).
    flip: bool,
    /// The solid (shell) the face belongs to, counted in the STEP file's order:
    /// an assembly's parts each have their own (0 for a single part).
    pub body: usize,
}

impl Face {
    /// Outward normal of a planar face.
    pub fn plane_normal(&self) -> Option<V3> {
        match self.surf.kind {
            SurfKind::Plane => Some(if self.same_sense { self.surf.fr.z } else { -self.surf.fr.z }),
            _ => None,
        }
    }

    /// Whether `q` lies within `tol` of the face's boundary (in 3D).
    pub fn near_boundary(&self, q: V3, tol: f64) -> bool {
        for l in &self.loop_pts {
            let n = l.len();
            for i in 0..n {
                let (a, b) = (l[i], l[(i + 1) % n]);
                let ab = b - a;
                let ll = ab.dot(ab);
                let t = if ll > 0.0 { ((q - a).dot(ab) / ll).clamp(0.0, 1.0) } else { 0.0 };
                if q.dist(a + ab * t) < tol {
                    return true;
                }
            }
        }
        false
    }

    /// Unit normal pointing out of the solid at a point of the face, if known.
    pub fn outward_at(&self, p: V3) -> Option<V3> {
        self.surf.normal_at(p).map(|n| if self.same_sense { n } else { -n })
    }

    /// Range of the axial parameter v over the face boundary.
    pub fn v_range(&self) -> (f64, f64) {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for l in &self.uv_loops {
            for p in l {
                lo = lo.min(p.y);
                hi = hi.max(p.y);
            }
        }
        (lo, hi)
    }

    /// Fraction of the full turn covered by the face boundary (periodic faces).
    pub fn angular_coverage(&self) -> f64 {
        let mut bins = [false; 72];
        for l in &self.uv_loops {
            for w in l.windows(2) {
                let du = wrap_pi(w[1].x - w[0].x);
                let n = ((du.abs() / (TAU / 144.0)).ceil() as usize).max(1);
                for k in 0..=n {
                    let u = wrap_2pi(w[0].x + du * k as f64 / n as f64);
                    bins[((u / TAU * 72.0) as usize).min(71)] = true;
                }
            }
        }
        bins.iter().filter(|b| **b).count() as f64 / 72.0
    }

    pub fn contains_uv(&self, q: V2) -> bool {
        let mut inside = self.flip;
        if self.surf.periodic() {
            // A point exactly at the angle of a boundary vertex (above all on
            // the seam, u = 0) makes the crossing count ambiguous; testing a
            // hair to one side gives the same answer without the tie.
            let q = v2(q.x + 1e-9, q.y);
            // Ray from (u, -inf) up to q: count boundary crossings.
            for l in &self.uv_loops {
                let n = l.len();
                for i in 0..n {
                    let a = l[i];
                    let b = l[(i + 1) % n];
                    let du = wrap_pi(b.x - a.x);
                    if du.abs() < 1e-12 {
                        continue;
                    }
                    let bu = a.x + du;
                    for uc in [q.x, q.x + TAU, q.x - TAU] {
                        let (lo, hi) = if a.x < bu { (a.x, bu) } else { (bu, a.x) };
                        if uc >= lo && uc < hi {
                            let t = (uc - a.x) / du;
                            let v = a.y + t * (b.y - a.y);
                            if v < q.y {
                                inside = !inside;
                            }
                        }
                    }
                }
            }
        } else {
            for l in &self.uv_loops {
                let n = l.len();
                let mut j = n.wrapping_sub(1);
                for i in 0..n {
                    let (a, b) = (l[i], l[j]);
                    if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
                        inside = !inside;
                    }
                    j = i;
                }
            }
        }
        inside
    }

    pub fn contains(&self, p: V3) -> bool {
        self.contains_uv(self.face_uv(p))
    }

    /// Coordinates for the point-in-face test: the surface's (`Surface::uv`),
    /// but on a torus the angles round the axis and round the tube, the latter
    /// from where the face isn't (or is cut open by its seam).
    fn face_uv(&self, p: V3) -> V2 {
        match (&self.surf.kind, self.tube) {
            (SurfKind::Torus { major, .. }, Some(w0)) => {
                let q = self.surf.fr.local(p);
                let w = q.z.atan2((q.x * q.x + q.y * q.y).sqrt() - major);
                v2(wrap_2pi(q.y.atan2(q.x)), wrap_2pi(w - w0))
            }
            _ => self.surf.uv(p),
        }
    }

    /// Where a torus face's tube angles start: at its seam round the axis (an
    /// edge it has on both sides) if the face goes all round the tube,
    /// otherwise in the middle of the widest gap between its boundary points.
    fn tube_start(surf: &Surface, loops: &[Vec<(usize, bool)>], edges: &[Edge]) -> Option<f64> {
        let SurfKind::Torus { major, .. } = surf.kind else { return None };
        let tube = |p: V3| {
            let q = surf.fr.local(p);
            wrap_2pi(q.z.atan2((q.x * q.x + q.y * q.y).sqrt() - major))
        };
        let uses: Vec<usize> = loops.iter().flatten().map(|e| e.0).collect();
        for &ei in &uses {
            if uses.iter().filter(|&&x| x == ei).count() == 2 {
                let w = tube(edges[ei].pts[0]);
                if edges[ei].pts.iter().all(|p| wrap_pi(tube(*p) - w).abs() < 1e-5) {
                    return Some(w);
                }
            }
        }
        let mut ws: Vec<f64> = uses.iter().flat_map(|&ei| edges[ei].pts.iter().map(|p| tube(*p))).collect();
        if ws.is_empty() {
            return Some(0.0);
        }
        ws.sort_by(|a, b| a.total_cmp(b));
        let (mut gap, mut w0) = (ws[0] + TAU - ws[ws.len() - 1], ws[ws.len() - 1]);
        for i in 1..ws.len() {
            if ws[i] - ws[i - 1] > gap {
                gap = ws[i] - ws[i - 1];
                w0 = ws[i - 1];
            }
        }
        Some(wrap_2pi(w0 + gap * 0.5))
    }

    /// The boundary of a torus face in `face_uv`: edge by edge, so that an
    /// edge ending on the seam ends on the side it comes from, and the seam
    /// itself is there twice, at both ends of the tube angles.
    fn torus_loops(&self, edges: &[Edge]) -> Vec<Vec<V2>> {
        let mut seen: Vec<usize> = Vec::new();
        self.loops
            .iter()
            .map(|l| {
                let mut out = Vec::new();
                for &(ei, fwd) in l {
                    let pts = &edges[ei].pts;
                    let mut q: Vec<V2> = pts.iter().map(|p| self.face_uv(*p)).collect();
                    let near_seam = |y: f64| y.min(TAU - y) < 1e-4;
                    if q.iter().all(|a| near_seam(a.y)) {
                        // along the seam: the first time at 0, then at a whole turn
                        let y = if seen.contains(&ei) { TAU } else { 0.0 };
                        q.iter_mut().for_each(|a| a.y = y);
                        seen.push(ei);
                    } else {
                        // from a point well inside the edge out to its ends
                        let m = (0..q.len()).max_by(|&a, &b| q[a].y.min(TAU - q[a].y).total_cmp(&q[b].y.min(TAU - q[b].y))).unwrap();
                        for i in m + 1..q.len() {
                            q[i].y = q[i - 1].y + wrap_pi(q[i].y - q[i - 1].y);
                        }
                        for i in (0..m).rev() {
                            q[i].y = q[i + 1].y + wrap_pi(q[i].y - q[i + 1].y);
                        }
                    }
                    if !fwd {
                        q.reverse();
                    }
                    out.extend(q);
                }
                out
            })
            .collect()
    }

    /// A curve on the face with points put in where its chords cut a corner:
    /// `onto` brings a point near the curve onto it.
    pub fn refine(&self, pts: Vec<V3>, onto: &dyn Fn(V3) -> V3) -> Vec<V3> {
        let tol = self.bbox.diag() * 2e-5;
        fn go(a: V3, b: V3, onto: &dyn Fn(V3) -> V3, tol: f64, depth: usize, out: &mut Vec<V3>) {
            let mid = a.lerp(b, 0.5);
            let l = a.dist(b);
            if depth > 0 && l > tol * 4.0 {
                let m = onto(mid);
                let d = m.dist(mid);
                // (a point far off has landed somewhere else on the surface)
                if d > tol && d < l * 0.6 {
                    go(a, m, onto, tol, depth - 1, out);
                    go(m, b, onto, tol, depth - 1, out);
                    return;
                }
            }
            out.push(b);
        }
        let mut out = vec![pts[0]];
        for w in pts.windows(2) {
            go(w[0], w[1], onto, tol, 4, &mut out);
        }
        out
    }

    /// The box round the face's boundary, stretched over what bulges out
    /// between its edges (a torus or spline face).
    fn add_bulge(&mut self) {
        let mut pts = Vec::new();
        match &self.surf.kind {
            SurfKind::Torus { major, minor } => {
                let fr = &self.surf.fr;
                for i in 0..32 {
                    let u = TAU * i as f64 / 32.0;
                    for j in 0..24 {
                        let w = TAU * j as f64 / 24.0;
                        let p = fr.o + (fr.x * u.cos() + fr.y * u.sin()) * (major + minor * w.cos()) + fr.z * (minor * w.sin());
                        if self.contains(p) {
                            pts.push(p);
                        }
                    }
                }
            }
            SurfKind::BSpline(b) => {
                let ((u0, u1), (v0, v1)) = (b.urange(), b.vrange());
                for i in 0..=b.gu {
                    for j in 0..=b.gv {
                        let (u, v) = (u0 + (u1 - u0) * i as f64 / b.gu as f64, v0 + (v1 - v0) * j as f64 / b.gv as f64);
                        let p = b.grid[i * (b.gv + 1) + j];
                        let bb = &self.bbox;
                        let out = p.x < bb.min.x || p.y < bb.min.y || p.z < bb.min.z || p.x > bb.max.x || p.y > bb.max.y || p.z > bb.max.z;
                        if out && self.contains_uv(b.to_uv(u, v)) {
                            pts.push(p);
                        }
                    }
                }
            }
            _ => return,
        }
        // (between the points looked at it can go a little further)
        let inner = self.bbox;
        for p in pts {
            self.bbox.add(p);
        }
        let grown = (self.bbox.max.dist(inner.max)).max(self.bbox.min.dist(inner.min));
        if grown > 0.0 {
            self.bbox = self.bbox.expand(grown * 0.05 + self.bbox.diag() * 0.005);
        }
    }

    /// Whether the count of boundary crossings comes out the wrong way round:
    /// it starts below the face, which is inside it when the face holds the
    /// pole there (a sphere, a cone's tip, a closed spline surface). Seen just
    /// to the left of the boundary, where the face is.
    fn wrong_way(&self) -> bool {
        if !matches!(self.surf.kind, SurfKind::Sphere { .. } | SurfKind::Cone { .. } | SurfKind::Torus { .. } | SurfKind::BSpline(_)) || !self.surf.periodic() {
            return false;
        }
        if self.loop_pts.is_empty() {
            return true; // no boundary: the whole surface
        }
        // Holding just one pole, a face has an odd number of boundaries going
        // round the axis; only a sphere's can hold both. (The loops' direction
        // is looked at last: some exporters have it wrong, on tori above all,
        // where `tube_start` has settled it.)
        let turns: i64 = self
            .uv_loops
            .iter()
            .map(|l| (0..l.len()).map(|i| wrap_pi(l[(i + 1) % l.len()].x - l[i].x)).sum::<f64>())
            .map(|a| (a / TAU).round() as i64)
            .sum();
        match self.surf.kind {
            SurfKind::Torus { .. } => return false,
            SurfKind::Cone { .. } | SurfKind::BSpline(_) if turns % 2 == 0 => return false,
            _ => {}
        }
        let (mut yes, mut no) = (0, 0);
        for l in &self.loop_pts {
            let n = l.len();
            for k in 0..n.min(9) {
                let i = k * n / n.min(9);
                let (a, b) = (l[i], l[(i + 1) % n]);
                let p = (a + b) * 0.5;
                let Some(nn) = self.outward_at(p) else { continue };
                let t = b - a;
                if t.len() < 1e-9 {
                    continue;
                }
                let side = nn.cross(t).norm() * (self.bbox.diag() * 1e-3).min(t.len() * 0.2);
                let q = self.surf.project(p + side);
                if self.contains(q) { yes += 1 } else { no += 1 }
            }
        }
        no > yes
    }

    /// The curves on a B-spline face where g(u, v) = 0 (a silhouette, a
    /// plane cut), traced over a grid of its parameters (marching squares),
    /// kept inside the face and joined into polylines.
    pub fn bspline_contour(&self, g: &dyn Fn(f64, f64) -> f64) -> Vec<Vec<V3>> {
        let SurfKind::BSpline(b) = &self.surf.kind else { return vec![] };
        let ((u0, u1), (v0, v1)) = (b.urange(), b.vrange());
        let (nu, nv) = (b.gu * 2, b.gv * 2);
        // in a closed direction the grid starts off the seam (a curve along
        // the seam would sit on the grid's edge) and wraps round
        let (pu, pv) = (if b.closed_u { 0.37 } else { 0.0 }, if b.closed_v { 0.37 } else { 0.0 });
        let uu = |i: usize| u0 + (u1 - u0) * (i as f64 + pu) / nu as f64;
        let vv = |j: usize| v0 + (v1 - v0) * (j as f64 + pv) / nv as f64;
        let g = |u: f64, v: f64| {
            let (u, v) = b.wrap(u, v);
            g(u, v)
        };
        let val: Vec<f64> = (0..=nu).flat_map(|i| (0..=nv).map(move |j| (i, j))).map(|(i, j)| g(uu(i), vv(j))).collect();
        let at = |i: usize, j: usize| val[i * (nv + 1) + j];
        // a crossing on a grid edge: (i, j, along u?) -> its (u, v)
        let cross = |i: usize, j: usize, along_u: bool| -> (f64, f64) {
            let (a, bb) = if along_u { (at(i, j), at(i + 1, j)) } else { (at(i, j), at(i, j + 1)) };
            let on = |t: f64| if along_u { (uu(i) + (uu(i + 1) - uu(i)) * t, vv(j)) } else { (uu(i), vv(j) + (vv(j + 1) - vv(j)) * t) };
            // false position (Illinois), from the straight-line guess
            let (mut lo, mut hi, mut flo, mut fhi) = (0.0, 1.0, a, bb);
            let mut t = if (a - bb).abs() < 1e-300 { 0.5 } else { a / (a - bb) };
            let mut last = 0;
            for _ in 0..12 {
                let (u, v) = on(t);
                let f = g(u, v);
                if f.abs() <= 1e-9 * (a.abs() + bb.abs()) || hi - lo < 1e-9 {
                    break;
                }
                if (f < 0.0) == (flo < 0.0) {
                    (lo, flo) = (t, f);
                    if last == 1 {
                        fhi *= 0.5;
                    }
                    last = 1;
                } else {
                    (hi, fhi) = (t, f);
                    if last == 2 {
                        flo *= 0.5;
                    }
                    last = 2;
                }
                t = (lo * fhi - hi * flo) / (fhi - flo);
            }
            let (u, v) = on(t);
            b.wrap(u, v)
        };
        type Key = (usize, usize, bool);
        let mut segs: Vec<(Key, Key)> = Vec::new();
        for i in 0..nu {
            for j in 0..nv {
                let c = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                let s: Vec<bool> = c.iter().map(|x| *x < 0.0).collect();
                // the cell's edges: bottom, right, top, left
                let edges: [Key; 4] = [(i, j, true), (i + 1, j, false), (i, j + 1, true), (i, j, false)];
                let crossing: Vec<usize> = (0..4).filter(|&k| s[k] != s[(k + 1) % 4]).collect();
                match crossing.len() {
                    2 => segs.push((edges[crossing[0]], edges[crossing[1]])),
                    4 => {
                        // a saddle: pair by the centre's sign
                        let mid = c.iter().sum::<f64>() / 4.0;
                        if (mid < 0.0) == s[0] {
                            segs.push((edges[0], edges[1]));
                            segs.push((edges[2], edges[3]));
                        } else {
                            segs.push((edges[0], edges[3]));
                            segs.push((edges[1], edges[2]));
                        }
                    }
                    _ => {}
                }
            }
        }
        // join segments sharing a crossing into chains
        let mut by_key: HashMap<Key, Vec<usize>> = HashMap::new();
        for (k, (a, bb)) in segs.iter().enumerate() {
            by_key.entry(*a).or_default().push(k);
            by_key.entry(*bb).or_default().push(k);
        }
        let mut used = vec![false; segs.len()];
        let mut chains: Vec<Vec<Key>> = Vec::new();
        for start in 0..segs.len() {
            if used[start] {
                continue;
            }
            used[start] = true;
            let mut chain = vec![segs[start].0, segs[start].1];
            for dir in 0..2 {
                loop {
                    let end = if dir == 0 { *chain.last().unwrap() } else { chain[0] };
                    let Some(&k) = by_key.get(&end).and_then(|v| v.iter().find(|&&k| !used[k])) else { break };
                    used[k] = true;
                    let next = if segs[k].0 == end { segs[k].1 } else { segs[k].0 };
                    if dir == 0 { chain.push(next) } else { chain.insert(0, next) }
                }
            }
            chains.push(chain);
        }
        // to the surface, split where the curve leaves the face
        let inside = |(u, v): (f64, f64)| self.contains_uv(b.to_uv(u, v));
        // where the segment from a (inside or not) to c crosses the face's
        // boundary, by bisection along it
        let edge = |a: (f64, f64), c: (f64, f64)| {
            let a_in = inside(a);
            let (mut lo, mut hi) = (0.0, 1.0);
            let at = |t: f64| (a.0 + (c.0 - a.0) * t, a.1 + (c.1 - a.1) * t);
            for _ in 0..40 {
                let mid = 0.5 * (lo + hi);
                if inside(at(mid)) == a_in {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            at(if a_in { lo } else { hi })
        };
        let mut out = Vec::new();
        for chain in chains {
            let pts: Vec<(f64, f64)> = chain.iter().map(|k| cross(k.0, k.1, k.2)).collect();
            let ins: Vec<bool> = pts.iter().map(|p| inside(*p)).collect();
            let mut cur: Vec<V3> = Vec::new();
            for k in 0..pts.len() {
                // a step across a seam of the parameters is not a step along the curve
                let jump = k > 0 && ((pts[k].0 - pts[k - 1].0).abs() > 0.5 * (u1 - u0) || (pts[k].1 - pts[k - 1].1).abs() > 0.5 * (v1 - v0));
                if ins[k] {
                    if cur.is_empty() && k > 0 && !ins[k - 1] && !jump {
                        let (u, v) = edge(pts[k - 1], pts[k]);
                        cur.push(b.eval(u, v));
                    }
                    cur.push(b.eval(pts[k].0, pts[k].1));
                } else {
                    if !cur.is_empty() && !jump {
                        let (u, v) = edge(pts[k - 1], pts[k]);
                        cur.push(b.eval(u, v));
                    }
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
        out
    }
}

pub struct Model {
    pub verts: Vec<V3>,
    pub edges: Vec<Edge>,
    pub faces: Vec<Face>,
    pub bbox: BBox3,
    pub vert_edges: Vec<Vec<usize>>,
    /// Identifies the model's STEP text (a hash), for caching what is computed from it.
    pub key: u64,
    /// Cosmetic threads named in the STEP file, and what is wrong with any.
    pub threads: Vec<crate::threads::StepThread>,
    pub thread_warnings: Vec<String>,
}

impl Model {
    pub fn diag(&self) -> f64 {
        self.bbox.diag().max(1e-6)
    }
    /// Whether edge `ei` is a smooth (tangent) join of its two faces, such as
    /// the boundary between a fillet and the face it blends into.
    pub fn smooth_edge(&self, ei: usize) -> bool {
        let e = &self.edges[ei];
        if e.faces.len() != 2 || e.pts.len() < 2 {
            return false;
        }
        let (a, b) = (&self.faces[e.faces[0]].surf, &self.faces[e.faces[1]].surf);
        let n = e.pts.len() - 1;
        [n / 4, n / 2, 3 * n / 4].iter().all(|&i| match (a.normal_at(e.pts[i]), b.normal_at(e.pts[i])) {
            (Some(x), Some(y)) => x.dot(y).abs() > 1.0 - 1e-6,
            _ => false,
        })
    }
}

struct Builder<'a> {
    f: &'a StepFile,
    len: f64,
    ang: f64,
    vmap: HashMap<usize, usize>,
    emap: HashMap<usize, usize>,
    verts: Vec<V3>,
    edges: Vec<Edge>,
}

fn nums(p: &P) -> Vec<f64> {
    p.as_list().map(|l| l.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default()
}

impl<'a> Builder<'a> {
    fn ent(&self, id: usize) -> Result<&'a Ent, String> {
        self.f.ents.get(&id).ok_or_else(|| format!("missing STEP entity #{}", id))
    }
    fn refp(&self, p: Option<&P>) -> Result<usize, String> {
        p.and_then(|x| x.as_ref()).ok_or_else(|| "expected entity reference".to_string())
    }
    fn point(&self, id: usize) -> Result<V3, String> {
        let e = self.ent(id)?;
        match e.name() {
            "CARTESIAN_POINT" => {
                let c = nums(&e.params()[1]);
                Ok(v3(
                    c.first().copied().unwrap_or(0.0),
                    c.get(1).copied().unwrap_or(0.0),
                    c.get(2).copied().unwrap_or(0.0),
                ) * self.len)
            }
            "VERTEX_POINT" => self.point(self.refp(e.params().get(1))?),
            n => Err(format!("#{}: expected point, got {}", id, n)),
        }
    }
    fn dir(&self, id: usize) -> Result<V3, String> {
        let e = self.ent(id)?;
        match e.name() {
            "DIRECTION" => {
                let c = nums(&e.params()[1]);
                Ok(v3(
                    c.first().copied().unwrap_or(0.0),
                    c.get(1).copied().unwrap_or(0.0),
                    c.get(2).copied().unwrap_or(0.0),
                )
                .norm())
            }
            "VECTOR" => self.dir(self.refp(e.params().get(1))?),
            n => Err(format!("#{}: expected direction, got {}", id, n)),
        }
    }
    fn placement(&self, id: usize) -> Result<Frame, String> {
        let e = self.ent(id)?;
        let p = e.params();
        let o = self.point(self.refp(p.get(1))?)?;
        let z = match p.get(2).and_then(|x| x.as_ref()) {
            Some(r) => self.dir(r)?,
            None => v3(0.0, 0.0, 1.0),
        };
        let x = match p.get(3).and_then(|x| x.as_ref()) {
            Some(r) => {
                let x = self.dir(r)?;
                let x = x - z * x.dot(z);
                if x.len() < 1e-9 { z.any_perp() } else { x.norm() }
            }
            None => z.any_perp(),
        };
        Ok(Frame { o, x, y: z.cross(x), z })
    }
    fn curve(&self, id: usize) -> Result<Curve, String> {
        let e = self.ent(id)?;
        if e.is_simple() {
            let p = e.params();
            match e.name() {
                "LINE" => {
                    let v = self.ent(self.refp(p.get(2))?)?;
                    let d = if v.name() == "VECTOR" { self.dir(self.refp(v.params().get(1))?)? } else { self.dir(self.refp(p.get(2))?)? };
                    Ok(Curve::Line { dir: d })
                }
                "CIRCLE" => Ok(Curve::Circle {
                    fr: self.placement(self.refp(p.get(1))?)?,
                    r: p.get(2).and_then(|x| x.as_f64()).unwrap_or(0.0) * self.len,
                }),
                "ELLIPSE" => Ok(Curve::Ellipse {
                    fr: self.placement(self.refp(p.get(1))?)?,
                    a: p.get(2).and_then(|x| x.as_f64()).unwrap_or(0.0) * self.len,
                    b: p.get(3).and_then(|x| x.as_f64()).unwrap_or(0.0) * self.len,
                }),
                "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE" | "BOUNDED_SURFACE_CURVE" => {
                    self.curve(self.refp(p.get(1))?)
                }
                "TRIMMED_CURVE" => self.curve(self.refp(p.get(1))?),
                "B_SPLINE_CURVE_WITH_KNOTS" => {
                    let deg = p.get(1).and_then(|x| x.as_f64()).unwrap_or(1.0) as usize;
                    let ctrl = self.point_list(p.get(2))?;
                    let knots = expand_knots(p.get(6), p.get(7));
                    Ok(Curve::Spline { deg, ctrl, weights: None, knots })
                }
                n => Ok(Curve::Other(n.to_string())),
            }
        } else if let Some(bs) = e.part("B_SPLINE_CURVE") {
            let deg = bs.first().and_then(|x| x.as_f64()).unwrap_or(1.0) as usize;
            let ctrl = self.point_list(bs.get(1))?;
            let knots = e.part("B_SPLINE_CURVE_WITH_KNOTS").map(|k| expand_knots(k.first(), k.get(1))).unwrap_or_default();
            let weights = e.part("RATIONAL_B_SPLINE_CURVE").map(|w| nums(&w[0]));
            Ok(Curve::Spline { deg, ctrl, weights, knots })
        } else {
            Ok(Curve::Other(e.name().to_string()))
        }
    }
    fn point_list(&self, p: Option<&P>) -> Result<Vec<V3>, String> {
        let mut v = Vec::new();
        if let Some(l) = p.and_then(|x| x.as_list()) {
            for r in l {
                if let Some(id) = r.as_ref() {
                    v.push(self.point(id)?);
                }
            }
        }
        Ok(v)
    }
    fn surface(&self, id: usize) -> Result<Surface, String> {
        let e = self.ent(id)?;
        let p = e.params();
        let num = |i: usize| p.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0);
        let fr = || self.placement(self.refp(p.get(1))?);
        let dummy = Frame { o: V3::default(), x: v3(1.0, 0.0, 0.0), y: v3(0.0, 1.0, 0.0), z: v3(0.0, 0.0, 1.0) };
        if !e.is_simple() {
            // a rational B-spline surface is a complex entity
            if let (Some(bs), Some(kn)) = (e.part("B_SPLINE_SURFACE"), e.part("B_SPLINE_SURFACE_WITH_KNOTS")) {
                let w = e.part("RATIONAL_B_SPLINE_SURFACE").and_then(|w| w.first()).map(|w| grid_nums(w));
                if let Some(b) = self.bsurf(bs.first(), bs.get(1), bs.get(2), w, kn.first(), kn.get(1), kn.get(2), kn.get(3))? {
                    return Ok(Surface { kind: SurfKind::BSpline(Box::new(b)), fr: dummy });
                }
            }
            return Ok(Surface { kind: SurfKind::Other(e.name().into()), fr: dummy });
        }
        if e.name() == "B_SPLINE_SURFACE_WITH_KNOTS"
            && let Some(b) = self.bsurf(p.get(1), p.get(2), p.get(3), None, p.get(8), p.get(9), p.get(10), p.get(11))?
        {
            return Ok(Surface { kind: SurfKind::BSpline(Box::new(b)), fr: dummy });
        }
        Ok(match e.name() {
            "PLANE" => Surface { kind: SurfKind::Plane, fr: fr()? },
            "CYLINDRICAL_SURFACE" => Surface { kind: SurfKind::Cylinder { r: num(2) * self.len }, fr: fr()? },
            "CONICAL_SURFACE" => {
                Surface { kind: SurfKind::Cone { r: num(2) * self.len, semi: num(3) * self.ang }, fr: fr()? }
            }
            "SPHERICAL_SURFACE" => Surface { kind: SurfKind::Sphere { r: num(2) * self.len }, fr: fr()? },
            "TOROIDAL_SURFACE" => {
                Surface { kind: SurfKind::Torus { major: num(2) * self.len, minor: num(3) * self.len }, fr: fr()? }
            }
            n => Surface { kind: SurfKind::Other(n.into()), fr: dummy },
        })
    }
    /// A surface swept by a curve (an extrusion or a revolution), as the same
    /// B-spline surface; `pts` is the boundary of the face on it.
    fn swept(&self, id: usize, pts: &[V3]) -> Result<Option<BSurf>, String> {
        let e = self.ent(id)?;
        let p = e.params();
        Ok(match e.name() {
            "SURFACE_OF_LINEAR_EXTRUSION" => {
                let c = self.curve(self.refp(p.get(1))?)?;
                BSurf::extrusion(&c, self.dir(self.refp(p.get(2))?)?, pts)
            }
            "SURFACE_OF_REVOLUTION" => {
                let c = self.curve(self.refp(p.get(1))?)?;
                let fr = self.placement(self.refp(p.get(2))?)?;
                BSurf::revolution(&c, fr.o, fr.z)
            }
            _ => None,
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn bsurf(&self, du: Option<&P>, dv: Option<&P>, ctrl: Option<&P>, w: Option<Vec<Vec<f64>>>, mu: Option<&P>, mv: Option<&P>, ku: Option<&P>, kv: Option<&P>) -> Result<Option<BSurf>, String> {
        let deg = |x: Option<&P>| x.and_then(|x| x.as_f64()).unwrap_or(0.0) as usize;
        let mut rows = Vec::new();
        for row in ctrl.and_then(|c| c.as_list()).unwrap_or(&[]) {
            rows.push(self.point_list(Some(row))?);
        }
        Ok(BSurf::new(deg(du), deg(dv), rows, w, expand_knots(mu, ku), expand_knots(mv, kv)))
    }
    fn vertex(&mut self, id: usize) -> Result<usize, String> {
        if let Some(&v) = self.vmap.get(&id) {
            return Ok(v);
        }
        let p = self.point(id)?;
        self.verts.push(p);
        self.vmap.insert(id, self.verts.len() - 1);
        Ok(self.verts.len() - 1)
    }
    fn edge(&mut self, id: usize) -> Result<usize, String> {
        if let Some(&e) = self.emap.get(&id) {
            return Ok(e);
        }
        let ent = self.ent(id)?;
        if ent.name() != "EDGE_CURVE" {
            return Err(format!("#{}: expected EDGE_CURVE, got {}", id, ent.name()));
        }
        let p = ent.params();
        let v0 = self.vertex(self.refp(p.get(1))?)?;
        let v1 = self.vertex(self.refp(p.get(2))?)?;
        let curve = self.curve(self.refp(p.get(3))?)?;
        let same = p.get(4).and_then(|x| x.as_bool()).unwrap_or(true);
        let (pts, sweep) = sample_edge(&curve, self.verts[v0], self.verts[v1], v0 == v1, same);
        let center = polyline_centroid(&pts);
        self.edges.push(Edge { v0, v1, curve, pts, faces: vec![], center, sweep });
        self.emap.insert(id, self.edges.len() - 1);
        Ok(self.edges.len() - 1)
    }
}

fn grid_nums(p: &P) -> Vec<Vec<f64>> {
    p.as_list().map(|l| l.iter().map(nums).collect()).unwrap_or_default()
}

fn expand_knots(mults: Option<&P>, knots: Option<&P>) -> Vec<f64> {
    let m = mults.map(nums).unwrap_or_default();
    let k = knots.map(nums).unwrap_or_default();
    let mut out = Vec::new();
    for (mi, ki) in m.iter().zip(k.iter()) {
        for _ in 0..(*mi as usize) {
            out.push(*ki);
        }
    }
    out
}

fn bspline_eval(deg: usize, ctrl: &[V3], w: Option<&[f64]>, knots: &[f64], t: f64) -> V3 {
    let n = ctrl.len();
    let mut k = deg;
    while k < n - 1 && t >= knots[k + 1] {
        k += 1;
    }
    let mut d: Vec<[f64; 4]> = (0..=deg)
        .map(|j| {
            let i = j + k - deg;
            let wi = w.and_then(|w| w.get(i).copied()).unwrap_or(1.0);
            let p = ctrl[i];
            [p.x * wi, p.y * wi, p.z * wi, wi]
        })
        .collect();
    for r in 1..=deg {
        for j in (r..=deg).rev() {
            let i = j + k - deg;
            let den = knots[i + deg + 1 - r] - knots[i];
            let a = if den.abs() < 1e-15 { 0.0 } else { (t - knots[i]) / den };
            for c in 0..4 {
                d[j][c] = (1.0 - a) * d[j - 1][c] + a * d[j][c];
            }
        }
    }
    let h = d[deg];
    v3(h[0], h[1], h[2]) / if h[3].abs() < 1e-15 { 1.0 } else { h[3] }
}

/// Sample an edge from p0 to p1. Returns points and signed sweep (conics).
fn sample_edge(c: &Curve, p0: V3, p1: V3, closed: bool, same: bool) -> (Vec<V3>, f64) {
    let closed = closed || p0.dist(p1) < 1e-9;
    let conic = |fr: &Frame, a: f64, b: f64| -> (Vec<V3>, f64) {
        let ang = |p: V3| {
            let q = fr.local(p);
            (q.y / b).atan2(q.x / a)
        };
        let a0 = ang(p0);
        let a1 = ang(p1);
        let sweep = if closed {
            if same { TAU } else { -TAU }
        } else if same {
            let s = wrap_2pi(a1 - a0);
            if s < 1e-12 { TAU } else { s }
        } else {
            let s = wrap_2pi(a0 - a1);
            -(if s < 1e-12 { TAU } else { s })
        };
        let n = ((sweep.abs() / (TAU / 96.0)).ceil() as usize).max(4);
        let mut pts: Vec<V3> = (0..=n)
            .map(|i| {
                let t = a0 + sweep * i as f64 / n as f64;
                fr.o + fr.x * (a * t.cos()) + fr.y * (b * t.sin())
            })
            .collect();
        pts[0] = p0;
        if !closed {
            *pts.last_mut().unwrap() = p1;
        }
        (pts, sweep)
    };
    match c {
        Curve::Line { .. } => (vec![p0, p1], 0.0),
        Curve::Circle { fr, r } => conic(fr, *r, *r),
        Curve::Ellipse { fr, a, b } => conic(fr, *a, *b),
        Curve::Spline { deg, ctrl, weights, knots } => {
            let n = ctrl.len();
            if n < 2 || knots.len() < n + deg + 1 || *deg < 1 {
                return (vec![p0, p1], 0.0);
            }
            let t0 = knots[*deg];
            let t1 = knots[n];
            let per = t1 - t0;
            let at = |t: f64| bspline_eval(*deg, ctrl, weights.as_deref(), knots, t);
            let loops = at(t0).dist(at(t1)) < 1e-6;
            let round = |t: f64| if loops && !(t0..=t1).contains(&t) { t0 + (t - t0).rem_euclid(per) } else { t.clamp(t0, t1) };
            let m = (n * 12).clamp(24, 600);
            // the part between the vertices: where they are on the curve
            let coarse: Vec<V3> = (0..=m).map(|i| at(t0 + per * i as f64 / m as f64)).collect();
            let find = |p: V3| {
                let i = (0..=m).min_by(|&a, &b| coarse[a].dist(p).total_cmp(&coarse[b].dist(p))).unwrap_or(0);
                let d = |t: f64| at(round(t)).dist(p);
                let (mut lo, mut hi) = (t0 + per * (i as f64 - 1.0) / m as f64, t0 + per * (i as f64 + 1.0) / m as f64);
                if !loops {
                    (lo, hi) = (lo.max(t0), hi.min(t1));
                }
                for _ in 0..50 {
                    let (a, b) = (lo + (hi - lo) * 0.382, lo + (hi - lo) * 0.618);
                    if d(a) < d(b) { hi = b } else { lo = a }
                }
                0.5 * (lo + hi)
            };
            let (a, b) = if closed {
                let a = if loops { find(p0) } else { t0 };
                if same { (a, a + per) } else { (a + per, a) }
            } else {
                let (a, mut b) = (find(p0), find(p1));
                // on a closed curve the sense says which way round
                if loops && same && b <= a {
                    b += per;
                } else if loops && !same && b >= a {
                    b -= per;
                }
                (a, b)
            };
            let k = ((m as f64 * (b - a).abs() / per).ceil() as usize).clamp(4, 2 * m);
            let mut pts: Vec<V3> = (0..=k).map(|i| at(round(a + (b - a) * i as f64 / k as f64))).collect();
            if pts.len() < 2 {
                return (vec![p0, p1], 0.0);
            }
            pts[0] = p0;
            *pts.last_mut().unwrap() = p1;
            (pts, 0.0)
        }
        Curve::Other(_) => (vec![p0, p1], 0.0),
    }
}

pub fn polyline_centroid(pts: &[V3]) -> V3 {
    let mut acc = V3::default();
    let mut tot = 0.0;
    for w in pts.windows(2) {
        let l = w[0].dist(w[1]);
        acc = acc + (w[0] + w[1]) * (0.5 * l);
        tot += l;
    }
    if tot < 1e-12 { pts.first().copied().unwrap_or_default() } else { acc / tot }
}

fn units(f: &StepFile) -> (f64, f64) {
    let mut len = None;
    let mut ang = None;
    let mut ids: Vec<_> = f.ents.keys().copied().collect();
    ids.sort();
    for id in ids {
        let e = &f.ents[&id];
        let scale = if let Some(si) = e.part("SI_UNIT") {
            let prefix = si.first().and_then(|p| p.as_enum()).unwrap_or("");
            let pf = match prefix {
                "MILLI" => 1e-3,
                "CENTI" => 1e-2,
                "MICRO" => 1e-6,
                "KILO" => 1e3,
                "DECI" => 1e-1,
                _ => 1.0,
            };
            Some((pf, true))
        } else {
            e.part("CONVERSION_BASED_UNIT").map(|cb| {
                let name = cb.first().and_then(|p| p.as_str()).unwrap_or("").to_ascii_uppercase();
                let v = match name.as_str() {
                    "INCH" => 0.0254,
                    "FOOT" => 0.3048,
                    "DEGREE" | "DEGREES" => PI / 180.0,
                    _ => 1.0,
                };
                (v, false)
            })
        };
        let Some((s, _)) = scale else { continue };
        if e.has("LENGTH_UNIT") && len.is_none() {
            len = Some(s * 1000.0); // to mm
        }
        if e.has("PLANE_ANGLE_UNIT") && ang.is_none() {
            ang = Some(s);
        }
    }
    (len.unwrap_or(1.0), ang.unwrap_or(1.0))
}

pub fn build(f: &StepFile) -> Result<Model, String> {
    let (len, ang) = units(f);
    let mut b = Builder { f, len, ang, vmap: HashMap::new(), emap: HashMap::new(), verts: vec![], edges: vec![] };
    let mut face_ids: Vec<usize> =
        f.ents.iter().filter(|(_, e)| matches!(e.name(), "ADVANCED_FACE" | "FACE_SURFACE")).map(|(k, _)| *k).collect();
    face_ids.sort();
    if face_ids.is_empty() {
        return Err("STEP file contains no B-rep faces (ADVANCED_FACE)".into());
    }
    // the shell each face is in: one per solid, so an assembly's parts can be told apart
    let mut shells: Vec<usize> =
        f.ents.iter().filter(|(_, e)| matches!(e.name(), "CLOSED_SHELL" | "OPEN_SHELL")).map(|(k, _)| *k).collect();
    shells.sort();
    let mut body_of: HashMap<usize, usize> = HashMap::new();
    // a solid's closed cavities are shells of their own: they go with its outside
    let mut outer: HashMap<usize, usize> = HashMap::new();
    for e in f.ents.values().filter(|e| e.name() == "BREP_WITH_VOIDS") {
        let Some(out) = e.params().get(1).and_then(|x| x.as_ref()) else { continue };
        for r in e.params().get(2).and_then(|x| x.as_list()).unwrap_or(&[]) {
            let Some(v) = r.as_ref() else { continue };
            let shell = f.ents.get(&v).filter(|o| o.name() == "ORIENTED_CLOSED_SHELL").and_then(|o| o.params().get(2)?.as_ref()).unwrap_or(v);
            outer.insert(shell, out);
        }
    }
    let solids: Vec<usize> = shells.iter().copied().filter(|s| !outer.contains_key(s)).collect();
    for sid in &shells {
        let home = outer.get(sid).unwrap_or(sid);
        let bi = solids.iter().position(|s| s == home).unwrap_or(0);
        if let Some(e) = f.ents.get(sid) {
            for r in e.params().get(1).and_then(|x| x.as_list()).unwrap_or(&[]) {
                if let Some(fid) = r.as_ref() {
                    body_of.entry(fid).or_insert(bi);
                }
            }
        }
    }
    let bodies: Vec<usize> = face_ids.iter().map(|fid| body_of.get(fid).copied().unwrap_or(0)).collect();
    let names: Vec<String> = face_ids
        .iter()
        .map(|fid| f.ents.get(fid).and_then(|e| e.params().first()).and_then(|p| p.as_str()).unwrap_or("").to_string())
        .collect();
    let mut faces = Vec::new();
    for fid in face_ids {
        let e = b.ent(fid)?;
        let p = e.params();
        let surf_id = b.refp(p.get(2))?;
        let mut surf = b.surface(surf_id)?;
        let same_sense = p.get(3).and_then(|x| x.as_bool()).unwrap_or(true);
        let mut loops = Vec::new();
        for bound in p.get(1).and_then(|x| x.as_list()).unwrap_or(&[]) {
            let Some(bid) = bound.as_ref() else { continue };
            let be = b.ent(bid)?;
            // (a bound the other way round: its loop runs backwards)
            let bound_fwd = be.params().get(2).and_then(|x| x.as_bool()).unwrap_or(true);
            let lid = b.refp(be.params().get(1))?;
            let le = b.ent(lid)?;
            if le.name() != "EDGE_LOOP" {
                continue;
            }
            let mut lp = Vec::new();
            for oe in le.params().get(1).and_then(|x| x.as_list()).unwrap_or(&[]) {
                let Some(oid) = oe.as_ref() else { continue };
                let o = b.ent(oid)?;
                let (eid, fwd) = if o.name() == "ORIENTED_EDGE" {
                    (b.refp(o.params().get(3))?, o.params().get(4).and_then(|x| x.as_bool()).unwrap_or(true))
                } else {
                    (oid, true)
                };
                lp.push((b.edge(eid)?, fwd));
            }
            if !bound_fwd {
                lp.reverse();
                lp.iter_mut().for_each(|e| e.1 = !e.1);
            }
            if !lp.is_empty() {
                loops.push(lp);
            }
        }
        if matches!(surf.kind, SurfKind::Other(_)) {
            let pts: Vec<V3> = loops.iter().flatten().flat_map(|&(ei, _)| b.edges[ei].pts.iter().copied()).collect();
            if let Some(bs) = b.swept(surf_id, &pts)? {
                surf.kind = SurfKind::BSpline(Box::new(bs));
            }
        }
        faces.push((surf, same_sense, loops));
    }
    let Builder { verts, mut edges, .. } = b;
    let mut out_faces = Vec::new();
    for (fi, (surf, same_sense, loops)) in faces.into_iter().enumerate() {
        let mut loop_pts = Vec::new();
        let mut bbox = BBox3::default();
        let mut fedges = Vec::new();
        for l in &loops {
            let mut pts: Vec<V3> = Vec::new();
            for &(ei, fwd) in l {
                if !fedges.contains(&ei) {
                    fedges.push(ei);
                }
                if !edges[ei].faces.contains(&fi) {
                    edges[ei].faces.push(fi);
                }
                let mut ep = edges[ei].pts.clone();
                if !fwd {
                    ep.reverse();
                }
                for q in ep {
                    if pts.last().is_none_or(|l: &V3| l.dist(q) > 1e-9) {
                        pts.push(q);
                    }
                }
            }
            if pts.len() > 1 && pts[0].dist(*pts.last().unwrap()) < 1e-9 {
                pts.pop();
            }
            for q in &pts {
                bbox.add(*q);
            }
            loop_pts.push(pts);
        }
        if let SurfKind::Sphere { r } = surf.kind {
            bbox.add(surf.fr.o - v3(r, r, r));
            bbox.add(surf.fr.o + v3(r, r, r));
        }
        let uv_loops: Vec<Vec<V2>> = loop_pts.iter().map(|l| l.iter().map(|p| surf.uv(*p)).collect()).collect();
        let center = face_center(&surf, &loop_pts, &uv_loops);
        let tube = Face::tube_start(&surf, &loops, &edges);
        let mut face = Face { surf, same_sense, loops, loop_pts, uv_loops, bbox, center, edges: fedges, tube, flip: false, body: bodies[fi] };
        if tube.is_some() {
            face.uv_loops = face.torus_loops(&edges);
        }
        face.flip = face.wrong_way();
        face.add_bulge();
        out_faces.push(face);
    }
    let mut bbox = BBox3::default();
    for e in &edges {
        for p in &e.pts {
            bbox.add(*p);
        }
    }
    let mut vert_edges = vec![Vec::new(); verts.len()];
    for (i, e) in edges.iter().enumerate() {
        vert_edges[e.v0].push(i);
        if e.v1 != e.v0 {
            vert_edges[e.v1].push(i);
        }
    }
    let mut m = Model { verts, edges, faces: out_faces, bbox, vert_edges, key: 0, threads: vec![], thread_warnings: vec![] };
    (m.threads, m.thread_warnings) = crate::threads::read(&names, &m);
    Ok(m)
}

fn face_center(surf: &Surface, loops: &[Vec<V3>], uv: &[Vec<V2>]) -> V3 {
    if matches!(surf.kind, SurfKind::Plane) {
        // Area-weighted centroid: largest loop is the outer boundary.
        let mut parts: Vec<(f64, V2)> = uv
            .iter()
            .map(|l| {
                let n = l.len();
                let mut a = 0.0;
                let mut c = V2::default();
                for i in 0..n {
                    let p = l[i];
                    let q = l[(i + 1) % n];
                    let cr = p.cross(q);
                    a += cr;
                    c = c + (p + q) * cr;
                }
                let a = a * 0.5;
                if a.abs() < 1e-12 { (0.0, V2::default()) } else { (a.abs(), c / (6.0 * a)) }
            })
            .collect();
        parts.sort_by(|a, b| b.0.total_cmp(&a.0));
        if let Some(&(ao, co)) = parts.first() {
            if ao > 1e-12 {
                let mut a = ao;
                let mut m = co * ao;
                for &(ah, ch) in &parts[1..] {
                    a -= ah;
                    m = m - ch * ah;
                }
                let c = if a > 1e-12 { m / a } else { co };
                return surf.fr.o + surf.fr.x * c.x + surf.fr.y * c.y;
            }
        }
    }
    let mut acc = V3::default();
    let mut tot = 0.0;
    for l in loops {
        let n = l.len();
        for i in 0..n {
            let (a, b) = (l[i], l[(i + 1) % n]);
            let w = a.dist(b);
            acc = acc + (a + b) * (0.5 * w);
            tot += w;
        }
    }
    let mut c = if tot > 1e-12 { acc / tot } else { surf.fr.o };
    if let SurfKind::Sphere { .. } = surf.kind {
        c = surf.fr.o;
    }
    c
}
