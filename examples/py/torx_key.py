"""A T40 L-key, after the Wera 967 SL TORX HF L-key TX 40 x 132 mm (Wera 05024178001):
132 long arm, 27 short arm (each measured to the outside of the other arm), hexalobular
bar, bent through 90°. Simplified: the holding-function tip is not modelled.

The key is built with its short arm's tip at the origin pointing +Z (the arm running down
from it) and its long arm along +X, so it can be placed in a socket by a translation.
Writes step/torx_key.step on its own.
"""
import math

import cadquery as cq
from pathlib import Path

STEP = Path(__file__).resolve().parent.parent / "step"   # examples/step, wherever this is run from
from cadquery import Workplane as WP

# male T40 (ISO 10664): a little under the socket (turnedPart.py: A 5.58, B 3.99, tips R0.43),
# so it fits it with no overlap
A, B, RI, RE = 5.45, 3.93, 1.17, 0.4   # RE: lobe tip radius
LONG, SHORT = 132.0, 27.0
BEND_R = 6.0            # bend radius on the bar's centre line


def lobes(wp, phase=0.0):
    """The hexalobular section on a workplane, centred on its origin, its flanks (the
    concave sides) at phase + 30° + k 60°."""
    sk = cq.Sketch().circle(A / 2)
    c = B / 2 + RI
    pts = [(c * math.cos(math.radians(phase + 30 + 60 * k)), c * math.sin(math.radians(phase + 30 + 60 * k))) for k in range(6)]
    sk = sk.push(pts).circle(RI, mode="s").reset().vertices().fillet(RE)
    return wp.placeSketch(sk)


def torx_key(phase=0.0):
    """The key; phase turns its section about the short arm (to line up with a socket)."""
    zc = -SHORT + A / 2                  # long arm's centre line height (tip at z 0)
    short_len = -zc - BEND_R             # straight part of the short arm
    long_len = LONG - A / 2 - BEND_R     # straight part of the long arm
    # the section swept down the short arm, round the bend and along the long arm
    c45 = BEND_R * (1 - math.sqrt(0.5))
    path = (WP("XZ").moveTo(0, 0).lineTo(0, -short_len)
            .threePointArc((c45, -short_len - BEND_R + c45), (BEND_R, zc))
            .lineTo(BEND_R + long_len, zc)).wire().val()
    return lobes(WP("XY"), phase).sweep(WP().add(path), transition="round")


if __name__ == "__main__":
    k = torx_key()
    bb = k.val().BoundingBox()
    print(f"key: {bb.xlen:.1f} x {bb.ylen:.1f} x {bb.zlen:.1f}, volume {k.val().Volume():.1f}")
    cq.exporters.export(k, str(STEP / "torx_key.step"))
