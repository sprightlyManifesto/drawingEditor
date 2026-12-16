#!/usr/bin/env python3
"""Check stepdraw's section views against CadQuery (run it with the CadQuery venv's python).

For every section in a drawing JSON the STEP file is cut with CadQuery at the same plane, and the
exact faces are compared with the section in the rendered SVG, solid by solid (sheet mm):

  outline gaps    boundary of the exact faces with no drawn line within --tol
  stray lines     drawn lines inside the exact faces (nothing may be drawn there but hatching)
  hatch missing   length of the hatch lines' chords across the exact faces not drawn
  hatch outside   length of hatching drawn outside the exact faces
  bare            areas over 1 mm across with no hatching at all

usage: check_sections.py drawing.json [--scale S ...] [--x X ...] [--png folder] [--tol 0.1] [--bin stepdraw]
--scale renders the drawing at other view scales, --x moves the first section's plane.
Exits 1 if anything is wrong.
"""
import argparse
import copy
import json
import math
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import cadquery as cq
import numpy as np
from scipy.spatial import cKDTree

ROOT = Path(__file__).resolve().parent.parent
NUM = r"-?\d*\.?\d+(?:e-?\d+)?"


def step_path(js, spec):
    for d in (js.parent, js.parent / "step", js.parent.parent, js.parent.parent / "step"):
        if (d / spec["step_file"]).exists():
            return d / spec["step_file"]
    sys.exit(f"{js}: no STEP file {spec['step_file']}")


def all_sections(views):
    for v in views:
        for k, s in enumerate(v.get("sections", [])):
            yield s
        yield from all_sections(v.get("projected", []))


def svg_sections(svg):
    """{name: (r, u, o, scale, hatch segments, visible polylines)}, y up, sheet mm from the view centre."""
    out = {}
    for m in re.finditer(r'<g id="([^"]*)" class="view[^>]*data-model="([^"]*)"[^>]*>', svg):
        r, u, o, sc = m.group(2).split(";")
        vec = lambda s: np.array([float(x) for x in s.split(",")])
        start = svg.index(f'<g id="{m.group(1)}-geometry"', m.end())
        body = svg[start:svg.index("</g>", start)]
        hatch, vis = [], []
        for e in re.finditer(r'<(line|polyline|polygon|path|circle)\b([^>]*)>', body):
            cls = re.search(r'class="([^"]*)"', e.group(2)).group(1)
            if cls not in ("hatch", "visible"):
                continue
            if e.group(1) == "line":
                v = {k: float(x) for k, x in re.findall(rf'\b([xy][12])="({NUM})"', e.group(2))}
                pts = [(v["x1"], -v["y1"]), (v["x2"], -v["y2"])]
            elif e.group(1) == "circle":
                v = {k: float(x) for k, x in re.findall(rf'\b(cx|cy|r)="({NUM})"', e.group(2))}
                pts = [(v["cx"] + v["r"] * math.cos(t), -v["cy"] + v["r"] * math.sin(t)) for t in np.linspace(0, 2 * math.pi, 181)]
            else:
                n = [float(x) for x in re.findall(NUM, re.search(r'\b(?:points|d)="([^"]*)"', e.group(2)).group(1))]
                pts = [(x, -y) for x, y in zip(n[::2], n[1::2])]
                if e.group(1) == "polygon" or re.search(r'd="[^"]*[zZ]"', e.group(2)):
                    pts.append(pts[0])
            (hatch if cls == "hatch" else vis).append(np.array(pts))
        out[m.group(1)] = (vec(r), vec(u), vec(o), float(sc), hatch, vis)
    return out


CUTS = {}


BARE = 1.0


def exact_faces(key, solids, c, d):
    """`cut_solids`, kept for other scales of the same plane."""
    k = (key, tuple(np.round(c, 9)), tuple(np.round(d, 9)))
    if k not in CUTS:
        CUTS[k] = cut_solids(solids, c, d)
    return CUTS[k]


def cut_solids(solids, c, d):
    """Per solid: the closed loops (n x 3 arrays) bounding its cut by the plane."""
    out = []
    for s in solids:
        bb = s.BoundingBox()
        size = 4 * bb.DiagonalLength + 1
        mid = np.array([bb.center.x, bb.center.y, bb.center.z])
        mid = mid - d * np.dot(mid - c, d)
        pl = cq.Plane(origin=tuple(mid), normal=tuple(d))
        sheet = cq.Workplane(pl).rect(size, size).extrude(size)      # the part left behind the plane's other side
        dist = abs(np.dot(np.array([bb.center.x, bb.center.y, bb.center.z]) - c, d))
        loops = []
        if dist <= bb.DiagonalLength / 2 + 1e-6:
            rest = s.cut(sheet.val())                                  # material on the -d side
            for f in rest.Faces():
                if f.geomType() != "PLANE":
                    continue
                n = np.array(f.normalAt().toTuple())
                q = np.array(f.Center().toTuple())
                if np.dot(n, d) > 1 - 1e-7 and abs(np.dot(q - c, d)) < 1e-6:
                    for w in [f.outerWire()] + f.innerWires():
                        pts = []
                        for e in ordered(w):
                            pts.extend(e)
                        loops.append(np.array(pts))
        out.append(loops)
    return out


def ordered(w):
    """The wire's edges as point lists, head to tail."""
    es = []
    for e in w.Edges():
        n = {"LINE": 2, "CIRCLE": 121}.get(e.geomType(), 401)
        es.append([p.toTuple() for p in e.positions(np.linspace(0, 1, n))])
    out = [es.pop(0)]
    dist = math.dist
    while es:
        end = out[-1][-1]
        k, rev = min(((k, r) for k in range(len(es)) for r in (0, 1)), key=lambda kr: dist(end, es[kr[0]][-kr[1]]))
        e = es.pop(k)
        out.append(e[::-1] if rev else e)
    # the first edge may run the wrong way round
    if len(out) > 1 and dist(out[0][-1], out[1][0]) > 1e-5 and dist(out[0][0], out[1][0]) < 1e-5:
        out[0] = out[0][::-1]
    return out


def segs_of(lines):
    s = [np.hstack([l[:-1], l[1:]]) for l in lines if len(l) > 1]
    return np.vstack(s) if s else np.zeros((0, 4))


def dist_to(p, segs):
    """Distance of each point to the nearest segment (good to 0.001: to points 0.02 apart on them)."""
    if not len(segs) or not len(p):
        return np.full(len(p), np.inf)
    pts, _ = sample([x.reshape(2, 2) for x in segs], .02)
    return cKDTree(np.vstack([pts, segs[:, :2], segs[:, 2:]])).query(p)[0]


def inside(p, segs):
    """Even-odd test of each point."""
    out = np.zeros(len(p), bool)
    ax, ay, bx, by = segs.T
    for i in range(0, len(p), 400):
        x, y = p[i:i + 400, 0:1], p[i:i + 400, 1:2]
        hit = (ay > y) != (by > y)
        with np.errstate(divide="ignore", invalid="ignore"):
            xc = (bx - ax) * (y - ay) / (by - ay) + ax
        out[i:i + 400] = ((hit & (x < xc)).sum(1) % 2) == 1
    return out


def sample(lines, step):
    """Points along the lines and the length each stands for."""
    ps, ws = [], []
    for l in lines:
        for a, b in zip(l[:-1], l[1:]):
            n = max(1, int(math.ceil(math.dist(a, b) / step)))
            t = ((np.arange(n) + .5) / n)[:, None]
            ps.append(a + (b - a) * t)
            ws.append(np.full(n, math.dist(a, b) / n))
    return (np.vstack(ps), np.concatenate(ws)) if ps else (np.zeros((0, 2)), np.zeros(0))


def chords(segs, ang, y):
    """Intervals of the region along the hatch line at height y (frame turned by ang)."""
    c, s = math.cos(ang), math.sin(ang)
    x0, y0 = segs[:, 0] * c + segs[:, 1] * s, -segs[:, 0] * s + segs[:, 1] * c
    x1, y1 = segs[:, 2] * c + segs[:, 3] * s, -segs[:, 2] * s + segs[:, 3] * c
    k = (y0 > y) != (y1 > y)
    xs = np.sort(x0[k] + (y - y0[k]) / (y1[k] - y0[k]) * (x1[k] - x0[k]))
    return list(zip(xs[::2], xs[1::2]))


def areas(loops):
    """The separate areas of a solid's cut: each outer boundary (as segments) with the holes in it."""
    segs = [segs_of([l]) for l in loops]
    around = [[j for j in range(len(loops)) if j != i and inside(((l[0] + l[1]) / 2)[None], segs[j])[0]] for i, l in enumerate(loops)]
    return [np.vstack([segs[i]] + [segs[j] for j in range(len(loops)) if i in around[j] and len(around[j]) == len(around[i]) + 1])
            for i in range(len(loops)) if len(around[i]) % 2 == 0]


def check_hatch(hatch, segs):
    """(missing, outside, count) lengths for one area, given the hatch lines touching it."""
    if not hatch:
        return 0.0, 0.0, 0
    long = max(hatch, key=lambda h: math.dist(h[0], h[1]))      # (the SVG is rounded)
    ang = math.atan2(*(long[1] - long[0])[::-1]) % math.pi
    c, s = math.cos(ang), math.sin(ang)
    rows = {}
    for h in hatch:
        x = sorted(p[0] * c + p[1] * s for p in h)
        y = float(np.mean([-p[0] * s + p[1] * c for p in h]))
        key = next((k for k in rows if abs(k - y) < .05), y)
        rows.setdefault(key, []).append(x)
    ys = sorted(rows)
    gaps = [b - a for a, b in zip(ys, ys[1:])]
    if gaps:                                                 # rows left out altogether
        sp = min(gaps)
        ry = -segs[:, [0, 2]] * s + segs[:, [1, 3]] * c
        k = math.ceil((ry.min() - ys[0]) / sp)
        while ys[0] + k * sp < ry.max():
            y = ys[0] + k * sp
            if not any(abs(y - q) < .05 for q in rows):
                rows[y] = []
            k += 1
    miss = out = 0.0
    for y, got in rows.items():
        want = chords(segs, ang, y)
        cover = lambda iv, by: sum(max(0.0, min(iv[1], b[1]) - max(iv[0], b[0])) for b in by)
        for iv in want:
            m = iv[1] - iv[0] - cover(iv, got)
            miss += m if m > .12 else 0                     # under a line's width: not seen
        for iv in got:
            m = iv[1] - iv[0] - cover(iv, want)
            out += m if m > .12 else 0
    return miss, out, len(hatch)


def check(js, spec, args, tag):
    step = step_path(js, spec)
    with tempfile.TemporaryDirectory() as td:
        j = Path(td) / "d.json"
        j.write_text(json.dumps(dict(spec, step_file=str(step))))
        r = subprocess.run([args.bin, str(j), "-c", str(ROOT / "config.json"), "-o", f"{td}/d.svg"], capture_output=True, text=True)
        if r.returncode:
            sys.exit(r.stderr)
        svg = (Path(td) / "d.svg").read_text()
    solids = cq.importers.importStep(str(step)).solids().vals()
    views = svg_sections(svg)
    bad = 0
    for sec in all_sections(spec["views"]):
        name = sec.get("name", f"section_{sec['label']}")
        if name not in views:
            print(f"{tag} {name}: not in the SVG")
            bad += 1
            continue
        r, u, o, sc, hatch, vis = views[name]
        d = np.cross(r, u)
        if "point" not in sec and "through" in sec:
            print(f"{tag} {name}: \"through\" not supported here, give it a point")
            continue
        c = np.array(sec.get("point", o), float)
        flat = lambda l: np.stack([(l - o) @ r, (l - o) @ u], 1) * sc
        faces = [[flat(l) for l in ls] for ls in exact_faces(str(step), solids, c, d)]
        vs, hs = segs_of(vis), np.array([h.mean(0) for h in hatch]) if hatch else np.zeros((0, 2))
        vp, vw = sample(vis, .05)
        hp, hw = sample(hatch, .05)
        stray_all = np.ones(len(hp), bool)
        marks = {"gap": [], "stray": [], "region": faces}
        tot = np.zeros(4)
        rows = []
        for i, loops in enumerate(faces):
            if not loops:
                continue
            closed = [np.vstack([l, l[:1]]) for l in loops]
            segs = segs_of(closed)
            p, w = sample(closed, .05)
            g = dist_to(p, vs) > args.tol
            lo, hi = segs[:, :2].min(0) - .5, segs[:, :2].max(0) + .5
            near = ((vp > lo) & (vp < hi)).all(1)
            q, qw = vp[near], vw[near]
            st = inside(q, segs)
            if st.any():
                st[st] = dist_to(q[st], segs) > args.tol
            hn = ((hp > lo) & (hp < hi)).all(1)
            hin = hn.copy()
            hin[hn] = inside(hp[hn], segs) | (dist_to(hp[hn], segs) < args.tol)
            stray_all &= ~hin
            miss, out, n = 0.0, 0.0, 0
            bare = 0
            for part in areas(closed):
                mine = [h for h, m in zip(hatch, hs) if inside(m[None], part)[0]] if len(hs) else []
                m1, o1, n1 = check_hatch(mine, part)
                miss, out, n = miss + m1, out + o1, n + n1
                size = part[:, :2].max(0) - part[:, :2].min(0)
                bare += n1 == 0 and size.min() > BARE
            marks["gap"].append(p[g])
            marks["stray"].append(q[st])
            res = np.array([w[g].sum(), qw[st].sum(), miss, out])
            tot += res
            flag = f"{bare} BARE" if bare else ""
            if (res > args.tol * 2).any() or bare:
                mid = (segs[:, :2].min(0) + segs[:, :2].max(0)) / 2 / sc + [o @ r, o @ u]
                rows.append(f"   solid {i:2} at ({mid[0]:6.2f},{mid[1]:6.2f})  outline {w.sum():7.1f}  gaps {res[0]:6.2f}  stray {res[1]:6.2f}  hatch missing {res[2]:6.2f}  outside {res[3]:6.2f}  lines {n:3} {flag}")
        loose = hw[stray_all].sum()
        ok = not rows and loose < .5
        bad += not ok
        print(f"{tag} {name} at {np.round(c, 4).tolist()} scale {sc:g}: " + ("OK" if ok else f"gaps {tot[0]:.1f} stray {tot[1]:.1f} hatch missing {tot[2]:.1f} outside {tot[3] + 0:.1f}, off every face {loose:.1f}"))
        if rows:
            print("\n".join(rows))
        if args.png:
            picture(Path(args.png) / f"{js.stem}_{name}_{tag.strip().replace(' ', '_')}.png", marks, vis, hatch, hp[stray_all])
    return bad


def picture(path, marks, vis, hatch, loose):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    from matplotlib.collections import LineCollection
    from matplotlib.patches import PathPatch
    from matplotlib.path import Path as MP
    fig, ax = plt.subplots(figsize=(18, 13.5))
    for loops in marks["region"]:
        if loops:
            v = np.vstack([np.vstack([l, l[:1]]) for l in loops])
            codes = np.concatenate([[MP.MOVETO] + [MP.LINETO] * (len(l) - 1) + [MP.CLOSEPOLY] for l in loops])
            ax.add_patch(PathPatch(MP(v, codes), fc="#cfe8cf", ec="none"))
    ax.add_collection(LineCollection(hatch, colors="#4477cc", lw=.6))
    ax.add_collection(LineCollection(vis, colors="k", lw=.9))
    for key, col in (("gap", "red"), ("stray", "magenta")):
        p = np.vstack(marks[key] + [np.zeros((0, 2))])
        ax.scatter(p[:, 0], p[:, 1], s=9, c=col, label=key, zorder=3)
    ax.scatter(loose[:, 0], loose[:, 1], s=9, c="orange", label="hatch off the faces", zorder=3)
    ax.autoscale()
    ax.set_aspect("equal")
    ax.legend(loc="upper right")
    ax.set_title("green: CadQuery's faces; black / blue: stepdraw's lines / hatching")
    fig.tight_layout()
    path.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(path, dpi=110)
    plt.close(fig)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("drawing", nargs="+", type=Path)
    ap.add_argument("--scale", nargs="*", type=float)
    ap.add_argument("--x", nargs="*", type=float)
    ap.add_argument("--png")
    ap.add_argument("--tol", type=float, default=.1)
    ap.add_argument("--bin", default=str(ROOT / "target/release/stepdraw"))
    a = ap.parse_args()
    bad = 0
    for js in a.drawing:
        js = js.resolve()
        base = json.loads(js.read_text())
        for sc in a.scale or [None]:
            for x in a.x or [None]:
                spec = copy.deepcopy(base)
                if sc:
                    for v in spec["views"]:
                        v["scale"] = sc
                if x is not None:
                    s = next(all_sections(spec["views"]))
                    s["point"] = [x] + list(s.get("point", [0, 0, 0]))[1:]
                bad += check(js, spec, a, js.stem + (f" x{x:g}" if x is not None else "") + (f" s{sc:g}" if sc else ""))
    sys.exit(1 if bad else 0)
