"""The mounting bracket (BRK-0001): a 20 thick plate with a Ø12 and a Ø8 hole, four
counterbores for M4 socket head cap screws (ISO 4762) that bolt it to the mate
(bracket_mate.py, BRK-0002), and a Ø30 H7 bore with a collar pocket underneath for the
turned part (turnedPart.py), which runs in it, sandwiched between bracket and mate.

Writes step/bracket.step. bracket_mate.py and bracket_assembly.py
import the outline and the hole places from here.
"""
import math

import cadquery as cq
from pathlib import Path

STEP = Path(__file__).resolve().parent.parent / "step"   # examples/step, wherever this is run from
from cadquery import Workplane as WP

THICK = 20.0
HOLES = [((25, 25), 12.0), ((75, 20), 8.0)]          # centre, diameter

# M4 fixings: clearance hole (ISO 273 medium), counterbore for an ISO 4762 head (Ø7 x 4)
FIXINGS = [(8, 8), (92, 8), (92, 30), (20, 52)]
M4_CLEAR = 4.5
CBORE_D = 8.0
CBORE_DEPTH = 4.4

# the turned part (turnedPart.py) sandwiched between bracket and mate, on an axis along Z:
# its Ø30 runs in a bore here (the only bearing), its Ø40 x 5 collar sits in a pocket under
# the bracket and one in the mate's floor, with end play between them
SHAFT = (52, 36)
BORE_D = 30.0           # H7: 30.000 / 30.021 (the shaft is f7)
COLLAR_POCKET_D = 41.0  # Ø40 collar, 0.5 clear radially
COLLAR_POCKET_BRACKET = 2.2   # depth under the bracket (+0.05 / 0)
EDGE_CHAMFER = 1.5      # 45° at the bore's pocket end: clears the shaft's R1 root fillet


def chamfer_cone(r, c, z, down):
    """A 45° chamfer cutter (c x 45°) for a hole of radius r, at the hole's end at height z,
    the material being below z (down=True) or above it."""
    if down:
        return cq.Solid.makeCone(r, r + c, c, cq.Vector(SHAFT[0], SHAFT[1], z - c))
    return cq.Solid.makeCone(r + c, r, c, cq.Vector(SHAFT[0], SHAFT[1], z))


def outline():
    """The bracket's outline seen from +Z, as a closed wire at z 0."""
    r, c = 10.0, (10.0, 50.0)
    mid = (c[0] - r * math.cos(math.pi / 4), c[1] + r * math.sin(math.pi / 4))
    return (WP().moveTo(0, 0).lineTo(100, 0).lineTo(100, 40).lineTo(80, 60)
            .lineTo(10, 60).threePointArc(mid, (0, 50)).close()).wires().val()


def bracket():
    part = WP().add(outline()).toPending().extrude(THICK)
    for (x, y), d in HOLES:
        part = part.cut(WP().center(x, y).circle(d / 2).extrude(THICK))
    # the turned part: bore, collar pocket underneath, chamfers at both ends of the bore
    x, y = SHAFT
    part = part.cut(WP().center(x, y).circle(BORE_D / 2).extrude(THICK))
    part = part.cut(WP().center(x, y).circle(COLLAR_POCKET_D / 2).extrude(COLLAR_POCKET_BRACKET))
    part = part.cut(WP().add(chamfer_cone(BORE_D / 2, EDGE_CHAMFER, COLLAR_POCKET_BRACKET, down=False)))
    part = part.cut(WP().add(chamfer_cone(BORE_D / 2, 0.5, THICK, down=True)))
    # counterbored from the top (+Z), the face away from the mate
    part = (part.faces(">Z").workplane(origin=(0, 0, THICK)).pushPoints(FIXINGS)
            .cboreHole(M4_CLEAR, CBORE_D, CBORE_DEPTH))
    return part


if __name__ == "__main__":
    b = bracket()
    print(f"bracket: volume {b.val().Volume():.1f}, faces {len(b.faces().vals())}")
    cq.exporters.export(b, str(STEP / "bracket.step"))
