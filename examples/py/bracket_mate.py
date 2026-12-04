"""Mating part for the bracket (bracket.py, BRK-0001): a base with a pocket the bracket
sits in, two bosses that locate it by its holes, and four M4 tapped holes for the cap
screws that bolt the two together.

- Pocket: the bracket's outline, 0.1 clear all round, 2 deep, with Ø3 corner reliefs
  at its sharp corners.
- Wall: 3 round the pocket (the same form, offset out).
- Base: 10 deep overall.
- Bosses: 3 high from the pocket floor, 0.1 clear all round in the bracket's Ø12 and Ø8 holes.
- Fixings: M4 tapped through the floor (Ø3.3 tap drill), under the bracket's counterbores.
- Turned part: a Ø41 x 3 pocket in the floor for its collar (with the bracket's 2.2 deep one,
  0.2 end play over the 5 thick collar) and a Ø21 clearance hole for its Ø20 end; it runs in
  the bracket's bore.

Writes step/bracket_mate.step. The bracket's frame is kept: its
outline is at x 0..100, y 0..60, and the pocket floor is the plane it sits on.
"""
import math

import cadquery as cq
from pathlib import Path

STEP = Path(__file__).resolve().parent.parent / "step"   # examples/step, wherever this is run from
from cadquery import Workplane as WP

from bracket import COLLAR_POCKET_D, EDGE_CHAMFER, FIXINGS, HOLES, SHAFT, chamfer_cone, outline

CLEAR = 0.1      # clearance all round: pocket and bosses
WALL = 3.0       # wall round the pocket
DEPTH = 10.0     # overall depth of the part
POCKET = 2.0     # pocket depth
RELIEF = 3.0     # corner relief diameter
BOSS_H = 3.0     # boss height above the pocket floor
TAP_DRILL = 3.3  # M4 tap drill
COLLAR_POCKET_MATE = 3.0   # collar pocket depth in the floor (+0.05 / 0)
SHAFT_CLEAR_D = 21.0       # clearance for the turned part's Ø20 end (it runs in the bracket's bore)

bracket = outline()

# offsets keep the form: straight sides stay sharp, the R10 grows with them
pocket = bracket.offset2D(CLEAR, "intersection")[0]
outer = bracket.offset2D(CLEAR + WALL, "intersection")[0]

floor = DEPTH - POCKET
part = WP().add(outer).toPending().extrude(DEPTH)
# (a wire added to a workplane keeps its own place, so the pocket is made at z 0 and moved up)
part = part.cut(WP().add(pocket).toPending().extrude(POCKET).translate((0, 0, floor)))


def sharp_corners(wire, min_angle=5.0):
    """The wire's vertices where its edges meet at an angle (not tangent)."""
    edges = wire.Edges()
    pts = []
    for i, e in enumerate(edges):
        nxt = edges[(i + 1) % len(edges)]
        # the vertex shared by e and the next edge, and their directions there
        for a in (0, 1):
            for b in (0, 1):
                pa, pb = e.positionAt(a), nxt.positionAt(b)
                if (pa - pb).Length < 1e-6:
                    ta, tb = e.tangentAt(a), nxt.tangentAt(b)
                    ang = math.degrees(math.acos(max(-1.0, min(1.0, abs(ta.dot(tb))))))
                    if ang > min_angle:
                        pts.append((pa.x, pa.y))
    return pts


# Ø3 reliefs centred on the pocket's sharp corners, so the bracket's corners clear them
corners = sharp_corners(pocket)
reliefs = (WP().workplane(offset=floor).pushPoints(corners)
           .circle(RELIEF / 2).extrude(POCKET))
part = part.cut(reliefs)

# bosses from the pocket floor into the bracket's holes
for (x, y), d in HOLES:
    boss = WP().workplane(offset=floor).center(x, y).circle(d / 2 - CLEAR).extrude(BOSS_H)
    part = part.union(boss)

# M4 tapped holes (the tap drill; the thread is shown on the drawing), through the floor
part = part.cut(WP().pushPoints(FIXINGS).circle(TAP_DRILL / 2).extrude(floor))


# the turned part: its collar's pocket in the floor, a clearance hole for its Ø20 end
sx, sy = SHAFT
part = part.cut(WP().workplane(offset=floor - COLLAR_POCKET_MATE).center(sx, sy)
                .circle(COLLAR_POCKET_D / 2).extrude(COLLAR_POCKET_MATE))
part = part.cut(WP().center(sx, sy).circle(SHAFT_CLEAR_D / 2).extrude(floor))
part = part.cut(WP().add(chamfer_cone(SHAFT_CLEAR_D / 2, EDGE_CHAMFER, floor - COLLAR_POCKET_MATE, down=True)))


def mate():
    return part


if __name__ == "__main__":
    print("sharp pocket corners:", [(round(x, 3), round(y, 3)) for x, y in corners])
    bb = part.val().BoundingBox()
    print(f"size {bb.xlen:.2f} x {bb.ylen:.2f} x {bb.zlen:.2f}, volume {part.val().Volume():.1f}")
    cq.exporters.export(part, str(STEP / "bracket_mate.step"))
