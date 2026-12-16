"""Section test pieces: 15 small solids, each about 4 x 1.5 mm where it is cut, with geometry
that is hard to section cleanly (thin walls, narrow slots, many little holes, spline, lofted,
swept and revolved surfaces).

They stand in a grid in Y (5 apart) and Z (2.2 apart), so one plane square to X cuts them all:
x 1.167 is a cut in general position, x 0.8 goes through the axes of the round pieces (seams,
tangent points and edges lying in the plane).

Writes step/sections.step. tools/check_sections.py cuts the same file with CadQuery and compares
the exact faces with the outline and hatching stepdraw draws.
"""
from math import cos, sin, pi
from pathlib import Path

import cadquery as cq
from cadquery import Workplane as WP

STEP = Path(__file__).resolve().parent.parent / "step"   # examples/step, wherever this is run from
AX = 0.8                    # x of the round pieces' axes


def plate(y=4.0, z=1.5):
    return WP("YZ").rect(y, z).extrude(1.6, both=True)


def along_y(wp_xy):
    """A piece revolved about Y, its axis moved to x AX."""
    return wp_xy.translate((AX, 0, 0))


def comb():
    """Slots 0.15 wide, fingers 0.21."""
    return plate().cut(WP("YZ").pushPoints([(-1.65 + 0.36 * i, 0.2) for i in range(10)]).rect(0.15, 1.2).extrude(2, both=True))


def text():
    """Letters: extruded spline outlines with islands."""
    t = WP("YZ").workplane(offset=-1.5).text("S8&g", 1.7, 3.0, combine=False).translate((0, 0, 0.1))
    # (the cut also puts the letters' placement into their geometry: stepdraw takes no placements)
    return t.intersect(WP().box(2.8, 6, 6))


def blob():
    """A spline outline with a spline hole, extruded at an angle to the plane."""
    outer = [(2, 0), (1.2, .7), (.3, .35), (-.8, .75), (-2, .1), (-1.1, -.7), (0, -.4), (1.1, -.75)]
    inner = [(1.5, .1), (.9, .25), (.2, .1), (-.8, .5), (-1.5, .05), (-.9, -.4), (.1, -.15), (1.1, -.35)]
    def slug(pts, h):
        return WP("YZ").workplane(offset=-h).spline(pts, periodic=True).close().extrude(2 * h)
    b = slug(outer, 4).cut(slug(inner, 4))
    return b.rotate((0, 0, 0), (0, 0, 1), 20).intersect(WP().box(3.2, 6, 3))


def vase():
    """A spline revolved about Y, hollow, wall about 0.15."""
    pts = [(.45, -2), (.7, -1.2), (.4, -.3), (.72, .8), (.5, 2)]
    out = WP().moveTo(0, -2).lineTo(*pts[0]).spline(pts[1:], includeCurrent=True).lineTo(0, 2).close().revolve(360, (0, 0, 0), (0, 1, 0))
    ins = [(x - .15, y) for x, y in pts]
    hole = WP().moveTo(0, -1.8).lineTo(ins[0][0], -1.8).spline(ins[1:-1] + [(.35, 2.0)], includeCurrent=True).lineTo(0, 2).close()
    return along_y(out.cut(hole.revolve(360, (0, 0, 0), (0, 1, 0))))


def swiss():
    """Spherical pockets and slanting holes breaking into each other."""
    b = plate()
    for x, y, z, r in [(1.1, -1.5, .2, .4), (1.3, -.9, -.2, .35), (.7, -.2, .5, .45), (1.2, .5, 0, .5), (.8, 1.3, -.5, .4), (1.4, 1.7, .4, .42)]:
        b = b.cut(WP().sphere(r).translate((x, y, z)))
    for y, a in [(-1.2, 35), (0.1, -50), (1.0, 60)]:
        b = b.cut(WP("YZ").circle(.12).extrude(6, both=True).rotate((0, 0, 0), (0, 1, 0), a).translate((1, y, 0)))
    return b


def shell():
    """A filleted box shelled to 0.12 with two ribs."""
    b = WP().box(2.8, 4, 1.5).edges().fillet(.35).shell(-.12)
    return b.union(WP().pushPoints([(0, -.6), (0, .7)]).rect(2.6, .1).extrude(1.4).translate((0, 0, -.7)))


def twist():
    """An ellipse lofted to a turned rectangle, with a lofted hole."""
    def lo(k):
        return (WP("YZ").workplane(offset=-1.6).ellipse(1.9 * k, .7 * k)
                .workplane(offset=1.6).transformed(rotate=(0, 0, 12)).ellipse(1.5 * k, .6 * k)
                .workplane(offset=1.6).transformed(rotate=(0, 0, 12)).ellipse(1.9 * k, .5 * k).loft())
    return lo(1).cut(lo(.8))


def spring():
    """Wire 0.3 on a 0.55 radius helix: a row of near-ellipses."""
    path = cq.Wire.makeHelix(.55, 3.4, .55)
    s = WP("XZ").center(.55, 0).circle(.15).sweep(WP(obj=path), isFrenet=True)
    return along_y(s.rotate((0, 0, 0), (1, 0, 0), -90).translate((0, -1.85, 0)))


def rings():
    """O-rings round X and round Y, and half-buried in a block."""
    b = WP().box(3, 1.4, .5)
    b = b.union(WP("YZ").pushPoints([(0, 0)]).circle(.2).extrude(1.5, both=True))
    ring = lambda R, r: cq.Workplane(obj=cq.Solid.makeTorus(R, r, cq.Vector(0, 0, 0), cq.Vector(1, 0, 0)))
    b = b.cut(ring(.45, .12).translate((AX + .3, 0, 0)))
    b = b.union(WP().box(3, 4, .2).translate((0, 0, -.6)))
    return b.union(WP(obj=cq.Solid.makeTorus(.45, .15, cq.Vector(AX, 1.4, -.45), cq.Vector(0, 0, 1)))).union(
        WP(obj=cq.Solid.makeTorus(.45, .15, cq.Vector(AX, -1.4, 0), cq.Vector(.4, 0, 1)))).union(WP().box(.4, .4, .6).translate((AX + .35, -1.4, -.3)))


def gear():
    """Two toothed wheels (spline flanks) with splined bores, joined by a web."""
    def wheel(n, r0, r1):
        pts = [((r0 if i % 2 else r1) * cos(pi * i / n), (r0 if i % 2 else r1) * sin(pi * i / n)) for i in range(2 * n)]
        return WP("YZ").spline(pts, periodic=True).close().extrude(1.6, both=True)
    g = wheel(16, .62, .75).cut(wheel(9, .2, .34))
    return g.translate((0, -1.2, 0)).union(g.translate((0, 1.2, 0))).union(WP().box(3, 1.3, .12))


def grooves():
    """A turned shaft with V grooves 0.2 apart, bored through."""
    p = [(.2, -2), (.6, -2)]
    for i in range(18):
        p += [(.72, -1.9 + .2 * i), (.55, -1.8 + .2 * i)]
    p += [(.72, 1.75), (.6, 2), (.2, 2)]
    return along_y(WP().polyline(p).close().revolve(360, (0, 0, 0), (0, 1, 0)))


def tubes():
    """Thin tubes inside one another: walls 0.1, gaps 0.05, along X and along Y."""
    b = WP().box(3.2, 4, .08).translate((0, 0, -.71))
    for r in (.7, .55, .4, .25):
        b = b.union(WP("YZ").center(-1.2, 0).circle(r).circle(r - .1).extrude(1.5, both=True))
        b = b.union(along_y(WP("XZ").circle(r).circle(r - .1).extrude(1.8).translate((0, 1.9, 0))))
    return b.union(WP().box(3, .06, 1.3).translate((0, -1.2, 0)))


def lattice():
    """A plate full of Ø0.22 holes 0.05 apart."""
    return plate().cut(WP("YZ").rarray(.27, .27, 14, 5).circle(.11).extrude(2, both=True))


def tapped():
    """A block with chamfered, counterbored and crossing holes, edges filleted 0.08."""
    b = WP().box(3.2, 4, 1.5).edges("|X").fillet(.08)
    for y in (-1.5, -.5, .5, 1.5):
        b = b.cut(WP().circle(.15).extrude(4, both=True).translate((AX, y, 0)))
        b = b.cut(WP(obj=cq.Solid.makeCone(.15, .4, .25, cq.Vector(AX, y, .5), cq.Vector(0, 0, 1))))
        b = b.cut(WP().circle(.3).extrude(.4).translate((AX, y, -.75)))
    return b.cut(WP("XZ").circle(.1).extrude(3, both=True).translate((AX + .2, 0, .1)))


def dome():
    """A thin bent skin: a spline profile swept along an arc."""
    prof = [(-2, -.3), (-1.2, .5), (-.4, -.1), (.5, .6), (1.3, 0), (2, .4)]
    low = [(y, z - .12) for y, z in reversed(prof)]
    w = WP("YZ").moveTo(*prof[0]).spline(prof[1:], includeCurrent=True).lineTo(*low[0]).spline(low[1:], includeCurrent=True).close()
    path = WP("XZ").moveTo(0, 0).threePointArc((1.6, .25), (3.2, 0))
    return WP("YZ", origin=(-1.6, 0, 0)).add(w.val()).toPending().sweep(path).translate((-1.6, 0, 0))


PIECES = [comb, text, blob, vase, swiss, shell, twist, spring, rings, gear, grooves, tubes, lattice, tapped, dome]
COLS = 3


def place(i):
    """(y, z) of the middle of piece i."""
    rows = (len(PIECES) + COLS - 1) // COLS
    return 5.0 * (i % COLS - (COLS - 1) / 2), -2.2 * (i // COLS - (rows - 1) / 2)


def build():
    out = {}
    for i, f in enumerate(PIECES):
        y, z = place(i)
        out[f.__name__] = f().translate((0, y, z))
    return out


if __name__ == "__main__":
    parts = build()
    solids = []
    for name, p in parts.items():
        s = p.solids().vals()
        bb = p.val().BoundingBox() if len(p.vals()) == 1 else cq.Compound.makeCompound(p.vals()).BoundingBox()
        kinds = sorted({f.geomType() for f in p.faces().vals()})
        print(f"{name:8} solids {len(s)} valid {all(x.isValid() for x in s)} x {bb.xmin:.2f}..{bb.xmax:.2f} y {bb.ylen:.2f} z {bb.zlen:.2f} {' '.join(kinds)}")
        solids += s
    a = cq.Compound.makeCompound(solids)
    cq.exporters.export(a, str(STEP / "sections.step"))
