//! Cosmetic threads named in the STEP file (`python/cq_threads.py` writes them):
//! a threaded face is called "THREAD|M8x1.25-6H|DEPTH=16|ID=T1", perhaps with
//! START=x,y,z (where the depth is measured from), MAJOR= and PITCH= as well,
//! all in mm. DEPTH=THRU (or none) is the whole length of the hole or shaft.

use crate::annot::{cyl_end_open, cylinders, fmt_num, Cyl};
use crate::brep::Model;
use crate::config::{Annotations, DetailSpec, DrawingSpec, ProjectedSpec, Projection, SectionSpec, ThreadSpec};
use crate::geom::*;

/// A thread of the STEP file, on one or more holes or shafts alike.
#[derive(Clone, Debug)]
pub struct StepThread {
    /// "T1" ("T1@2" when part 2 of an assembly has a T1 of its own).
    pub id: String,
    /// "M8x1.25-6H"
    pub designation: String,
    pub major: f64,
    pub pitch: Option<f64>,
    /// None: the whole length.
    pub depth: Option<f64>,
    pub faces: Vec<usize>,
    pub body: usize,
    /// Where the depth is measured from, per face.
    starts: Vec<(usize, V3)>,
    /// JSON pointer of the view that shows the callout when the drawing doesn't say.
    pub callout_view: String,
}

/// The threaded length of one cylinder.
pub struct Extent {
    /// It starts at the +axis end.
    pub from_top: bool,
    /// Axis position of the cylinder's starting end, and of the thread's end.
    pub ta: f64,
    pub tb: f64,
    /// Axis position of the start face.
    pub start: f64,
    /// The thread runs to the other end of the cylinder.
    pub full: bool,
    pub through: bool,
}

struct Named {
    id: Option<String>,
    designation: String,
    major: Option<f64>,
    pitch: Option<f64>,
    depth: Option<f64>,
    start: Option<V3>,
}

/// Major diameter and pitch (mm) of "M8x1.25-6H", "1/4-20 UNC-2B", "#10-32 UNF".
fn sizes(d: &str) -> (Option<f64>, Option<f64>) {
    let num = |s: &str| s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<String>().parse::<f64>().ok().filter(|v| *v > 0.0);
    let d = d.trim();
    if let Some(r) = d.strip_prefix(['M', 'm']) {
        return (num(r), r.split_once(['x', 'X', '×']).and_then(|(_, p)| num(p.trim())));
    }
    let (size, rest) = d.split_once('-').unwrap_or((d, ""));
    let inch = match size.strip_prefix('#') {
        Some(n) => num(n).map(|n| 0.060 + 0.013 * n),
        None => match size.split_once('/') {
            Some((a, b)) => num(a).zip(num(b)).map(|(a, b)| a / b),
            None if d.contains("UN") => num(size),
            None => None,
        },
    };
    (inch.map(|i| i * 25.4), inch.and(num(rest)).map(|tpi| 25.4 / tpi))
}

/// An ID as selectors and JSON paths can have it.
fn clean(s: &str) -> String {
    s.trim().chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect()
}

fn parse(name: &str) -> Option<Result<Named, String>> {
    let mut it = name.split('|').map(str::trim);
    if !it.next()?.eq_ignore_ascii_case("THREAD") {
        return None;
    }
    let designation = it.next().unwrap_or("").to_string();
    if designation.is_empty() || designation.contains('=') {
        return Some(Err(format!("thread '{}': no designation", name)));
    }
    let (major, pitch) = sizes(&designation);
    let mut n = Named { id: None, designation, major, pitch, depth: None, start: None };
    for kv in it {
        // (keys it doesn't know are for other readers)
        let Some((k, v)) = kv.split_once('=') else { continue };
        let pos = || v.trim().parse::<f64>().ok().filter(|x| *x > 0.0 && x.is_finite());
        let bad = || Some(Err(format!("thread '{}': {} isn't a length", name, kv)));
        match k.trim().to_ascii_uppercase().as_str() {
            "ID" => n.id = Some(clean(v)).filter(|s| !s.is_empty()),
            "DEPTH" if matches!(v.trim().to_ascii_uppercase().as_str(), "THRU" | "THROUGH") => n.depth = None,
            "DEPTH" => match pos() {
                Some(d) => n.depth = Some(d),
                None => return bad(),
            },
            "MAJOR" => match pos() {
                Some(d) => n.major = Some(d),
                None => return bad(),
            },
            "PITCH" => match pos() {
                Some(d) => n.pitch = Some(d),
                None => return bad(),
            },
            "START" => {
                let c: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if let [x, y, z] = c[..] {
                    n.start = Some(v3(x, y, z));
                }
            }
            _ => {}
        }
    }
    Some(Ok(n))
}

/// The threads named by the faces (`names[i]` is the name of face `i`), and
/// what is wrong with any of them.
pub fn read(names: &[String], m: &Model) -> (Vec<StepThread>, Vec<String>) {
    let mut out: Vec<StepThread> = Vec::new();
    let mut warn: Vec<String> = Vec::new();
    for (fi, name) in names.iter().enumerate() {
        let n = match parse(name) {
            None => continue,
            Some(Ok(n)) => n,
            Some(Err(e)) => {
                warn.push(format!("{}; ignored", e));
                continue;
            }
        };
        if !matches!(m.faces[fi].surf.kind, crate::brep::SurfKind::Cylinder { .. }) {
            warn.push(format!("thread '{}' is on a face that isn't a cylinder; ignored", name));
            continue;
        }
        let Some(major) = n.major else {
            warn.push(format!("thread '{}': its major diameter isn't known (add MAJOR=, mm); ignored", name));
            continue;
        };
        let body = m.faces[fi].body;
        let base = n.id.clone().unwrap_or_else(|| clean(&n.designation));
        let alike = |t: &StepThread| t.body == body && t.designation == n.designation && t.depth == n.depth && t.major == major;
        // the same ID again: more faces of it, another part's, or (a mistake) another thread
        let mut id = base.clone();
        let mut k = 2;
        let at = loop {
            match out.iter().position(|t| t.id == id) {
                None => break None,
                Some(i) if alike(&out[i]) => break Some(i),
                Some(i) => {
                    id = if out[i].body != body && k == 2 { format!("{}@{}", base, body) } else { format!("{}@{}.{}", base, body, k) };
                    k += 1;
                }
            }
        };
        let i = at.unwrap_or_else(|| {
            out.push(StepThread {
                id,
                designation: n.designation.clone(),
                major,
                pitch: n.pitch,
                depth: n.depth,
                faces: vec![],
                body,
                starts: vec![],
                callout_view: String::new(),
            });
            out.len() - 1
        });
        out[i].faces.push(fi);
        out[i].starts.extend(n.start.map(|s| (fi, s)));
    }
    // T1, T2, ... T10, whatever the order of the faces
    out.sort_by_cached_key(|t| (t.body, t.id.trim_start_matches(|c: char| !c.is_ascii_digit()).parse::<u32>().unwrap_or(u32::MAX), t.id.clone()));
    (out, warn)
}

impl StepThread {
    /// The thread class: "6H" of "M8x1.25-6H" (with "-LH").
    pub fn class(&self) -> &str {
        let d = &self.designation;
        let from = if d.starts_with(['M', 'm']) { 0 } else { d.find("UN").unwrap_or(0) };
        d[from..].split_once('-').map_or("", |x| x.1)
    }

    /// The designation without the class.
    pub fn size(&self) -> &str {
        let c = self.class();
        if c.is_empty() { &self.designation } else { &self.designation[..self.designation.len() - c.len() - 1] }
    }

    pub(crate) fn extent(&self, m: &Model, c: &Cyl) -> Extent {
        let (open0, open1) = (cyl_end_open(m, c, false), cyl_end_open(m, c, true));
        // the start point, if it is on this cylinder's axis (a part moved after it was named has it elsewhere)
        let start = self.starts.iter().filter(|s| c.faces.contains(&s.0)).map(|s| s.1 - c.o).find(|w| (*w - c.z * w.dot(c.z)).len() < 0.01).map(|w| w.dot(c.z));
        let up = |v: V3| if v.z.abs() > 1e-6 { v.z } else if v.y.abs() > 1e-6 { v.y } else { v.x };
        let from_top = match start {
            Some(t) => (t - c.t1).abs() <= (t - c.t0).abs(),
            None if open0 && open1 => up(c.z) > 0.0,
            None => open1 || !open0,
        };
        let (ta, far, s) = if from_top { (c.t1, c.t0, -1.0) } else { (c.t0, c.t1, 1.0) };
        let start = start.unwrap_or(ta);
        let tb = self.depth.map_or(far, |d| (start + s * d).clamp(c.t0, c.t1));
        Extent { from_top, ta, tb, start, full: (tb - far).abs() < 1e-3, through: open0 && open1 }
    }

    /// " x 16 DEEP", " THRU", " x 20 LONG" (a whole shaft: nothing).
    pub(crate) fn length_text(&self, m: &Model, c: &Cyl) -> String {
        let e = self.extent(m, c);
        let len = fmt_num(self.depth.unwrap_or((e.tb - e.start).abs()), 2, true);
        match (c.internal, e.full, e.through) {
            (true, true, true) => " THRU".into(),
            (true, ..) => format!(" x {} DEEP", len),
            (false, true, _) if self.depth.is_none() => String::new(),
            (false, true, true) => String::new(),
            (false, ..) => format!(" x {} LONG", len),
        }
    }

    /// What `stepdraw probe` prints.
    pub fn describe(&self, m: &Model) -> String {
        let cyls = self.cylinders(m);
        let what = match cyls.first() {
            Some(c) => format!("{} {}{}", cyls.len(), if c.internal { "hole" } else { "shaft" }, if cyls.len() > 1 { "s" } else { "" }),
            None => String::new(),
        };
        format!("{}: {}{}, {}, part {}", self.id, self.designation, cyls.first().map(|c| self.length_text(m, c)).unwrap_or_default(), what, self.body)
    }

    pub(crate) fn cylinders(&self, m: &Model) -> Vec<Cyl> {
        cylinders(m).into_iter().filter(|c| c.faces.iter().any(|f| self.faces.contains(f))).collect()
    }
}

/// What the JSON says about a STEP thread in a view, other than that it is there.
pub fn wants_callout(t: &ThreadSpec) -> Option<bool> {
    if t.show == Some(false) {
        return Some(false);
    }
    t.callout.or((t.text.is_some() || t.location.is_some() || t.merge.is_some()).then_some(true))
}

struct Seen<'a> {
    src: String,
    ann: &'a Annotations,
    d: V3,
    hidden: bool,
    cut: Option<V3>,
    detail: bool,
}

/// Choose the view each STEP thread's callout goes in when the JSON doesn't ask
/// for one: where a hole is seen from its mouth, where a shaft is seen from the
/// side, else the best there is; the first such view.
pub fn place_callouts(m: &mut Model, spec: &DrawingSpec, proj: Projection, hidden: bool) {
    if m.threads.is_empty() {
        return;
    }
    let mut views: Vec<Seen> = Vec::new();
    for (i, v) in spec.views.iter().enumerate() {
        let Ok(fr) = crate::view::base_frame(v.direction, v.up) else { continue };
        let w = Walk { m, proj, hidden };
        w.add(&mut views, format!("/views/{}", i), &v.ann, fr, v.hidden_lines.unwrap_or(hidden), None, (&v.details, &v.sections, &v.projected));
    }
    let mut found = Vec::new();
    for t in &m.threads {
        let said = |s: &Seen| s.ann.threads.iter().find(|e| e.step.as_deref().map(str::trim) == Some(&t.id)).and_then(wants_callout);
        let cyls = t.cylinders(m);
        let Some(c) = cyls.first().filter(|_| !views.iter().any(|v| said(v) == Some(true))) else {
            found.push(String::new());
            continue;
        };
        let e = t.extent(m, c);
        let mouth = if e.from_top { c.z } else { -c.z };
        let rank = |s: &Seen| {
            let zd = mouth.dot(s.d);
            let side = zd.abs() < 0.01;
            let cut = side && s.cut.is_some_and(|p| (c.o - p).dot(s.d).abs() < c.r);
            let r = match c.internal {
                true if zd > 0.999 && s.cut.is_none() => 0,
                true if cut => 1,
                true if zd > 0.999 => 2,
                true if zd < -0.999 && e.full && e.through => 3,
                true if side && s.hidden => 4,
                false if side && s.cut.is_none() => 0,
                false if side => 1,
                false if zd > 0.999 => 2,
                _ => return None,
            };
            Some(if s.detail { r + 10 } else { r })
        };
        found.push(views.iter().filter_map(|s| Some((rank(s)?, s))).min_by_key(|x| x.0).map(|x| x.1.src.clone()).unwrap_or_default());
    }
    for (t, v) in m.threads.iter_mut().zip(found) {
        t.callout_view = v;
    }
}

struct Walk<'m> {
    m: &'m Model,
    proj: Projection,
    hidden: bool,
}

type Children<'a> = (&'a [DetailSpec], &'a [SectionSpec], &'a [ProjectedSpec]);

impl Walk<'_> {
    /// A view and the views made from it, as `render_with` draws them.
    #[allow(clippy::too_many_arguments)]
    fn add<'a>(&self, out: &mut Vec<Seen<'a>>, src: String, ann: &'a Annotations, fr: (V3, V3, V3), hidden: bool, cut: Option<V3>, (dets, secs, projs): Children<'a>) {
        out.push(Seen { src: src.clone(), ann, d: fr.2, hidden, cut, detail: false });
        for (i, d) in dets.iter().enumerate() {
            out.push(Seen { src: format!("{}/details/{}", src, i), ann: &d.ann, d: fr.2, hidden: d.hidden_lines.unwrap_or(hidden), cut, detail: true });
        }
        for (i, s) in secs.iter().enumerate() {
            let Ok((f, _)) = crate::view::projected_frame(fr, &s.position, self.proj) else { continue };
            let c = match (&s.through, s.point) {
                (_, Some(p)) => v3(p[0], p[1], p[2]),
                (Some(sel), None) => match crate::annot::resolve(self.m, sel) {
                    Ok(r) => r.iter().fold(V3::default(), |a, g| a + g.rep) / r.len() as f64,
                    Err(_) => continue,
                },
                (None, None) => self.m.bbox.center(),
            };
            let p = format!("{}/sections/{}", src, i);
            self.add(out, p.clone(), &s.ann, f, s.hidden_lines.unwrap_or(false), Some(c), (&s.details, &[], &[]));
            self.projected(out, &p, f, self.hidden, &s.projected);
        }
        self.projected(out, &src, fr, hidden, projs);
    }

    fn projected<'a>(&self, out: &mut Vec<Seen<'a>>, src: &str, fr: (V3, V3, V3), hidden: bool, projs: &'a [ProjectedSpec]) {
        for (i, p) in projs.iter().enumerate() {
            let Ok((f, _)) = crate::view::projected_frame(fr, &p.position, self.proj) else { continue };
            self.add(out, format!("{}/projected/{}", src, i), &p.ann, f, p.hidden_lines.unwrap_or(hidden), None, (&p.details, &p.sections, &p.projected));
        }
    }
}
