"""Bracket assembly (BRK-0003): the bracket (BRK-0001) on its mate (BRK-0002), bolted
down with four M4 x 20 socket head cap screws (ISO 4762) from the bracket's counterbores
into the mate's tapped holes, with the turned part (turnedPart.py) sandwiched between them
by its collar, free to turn in the bracket's bore, and a T40 L-key (torx_key.py) in
the turned part's socket from below, shown in use.

Writes step/bracket_assembly.step, one compound of the placed parts
(stepdraw draws every solid in it where the file puts it), and also builds a
cq.Assembly with the parts named and coloured for viewing.
"""
import cadquery as cq
from pathlib import Path

STEP = Path(__file__).resolve().parent.parent / "step"   # examples/step, wherever this is run from
from cadquery import Workplane as WP

from bracket import CBORE_DEPTH, COLLAR_POCKET_BRACKET, FIXINGS, SHAFT, THICK, bracket
from bracket_mate import COLLAR_POCKET_MATE, floor, mate
from torx_key import torx_key

SCREW_L = 20.0          # nominal length, under the head


def cap_screw(d=4.0, length=SCREW_L, head_d=7.0, head_h=4.0, socket=3.0, socket_depth=2.0):
    """An ISO 4762 socket head cap screw, head up, its underside at z 0 (thread not modelled)."""
    shank = WP().circle(d / 2).extrude(-length)
    head = WP().circle(head_d / 2).extrude(head_h).faces(">Z").edges().fillet(0.4)
    hexagon = WP().workplane(offset=head_h - socket_depth).polygon(6, socket / (3 ** 0.5 / 2)).extrude(socket_depth)
    return shank.union(head).cut(hexagon)


# the bracket's bottom face sits on the mate's pocket floor
bracket_at = bracket().translate((0, 0, floor))
mate_part = mate()
seat = floor + THICK - CBORE_DEPTH          # counterbore floor: the screw heads' underside
screws = [cap_screw().translate((x, y, seat)) for x, y in FIXINGS]

# the turned part (turnedPart.py: axis X, collar Ø40 at x 40..45) stood on end, its collar
# midway between the two pockets (equal end play), the Ø30 end up through the bracket's bore
COLLAR = (40.0, 45.0)
pocket_lo, pocket_hi = floor - COLLAR_POCKET_MATE, floor + COLLAR_POCKET_BRACKET
play = (pocket_hi - pocket_lo) - (COLLAR[1] - COLLAR[0])
z_top = pocket_hi - play / 2                     # where the collar's x 40 face goes
turned = (cq.importers.importStep(str(STEP / "turnedPart.step"))
          .rotate((0, 0, 0), (0, 1, 0), 90)        # +X to -Z
          .translate((SHAFT[0], SHAFT[1], z_top + COLLAR[0])))

# a T40 L-key (Wera 967 SL TORX HF TX 40 x 132) in the turned part's socket from below,
# its tip 0.2 off the socket's floor, the long arm along -X under the mate (out to the
# left, clear of the drawing's title block). The socket's
# flanks are at k 60° here (turnedPart.py cuts them at 30° + k 60° about its own X), so
# the key's section is turned back 30° to fit
SOCKET_DEPTH = 5.0
socket_floor = z_top + COLLAR[0] - (60.0 - SOCKET_DEPTH)  # part x maps to z: x 0 at z_top + 40, end face x 60
key = torx_key(phase=-30).rotate((0, 0, 0), (0, 0, 1), 180).translate((SHAFT[0], SHAFT[1], socket_floor - 0.2))

assy = cq.Assembly(name="bracket_assembly")
assy.add(mate_part, name="mate BRK-0002", color=cq.Color("gray70"))
assy.add(bracket_at, name="bracket BRK-0001", color=cq.Color("lightsteelblue"))
for i, s in enumerate(screws, 1):
    assy.add(s, name=f"M4x20 cap screw {i}", color=cq.Color("gray20"))
assy.add(turned, name="turned part", color=cq.Color("goldenrod"))
assy.add(key, name="T40 L-key", color=cq.Color("black"))

if __name__ == "__main__":
    solids = [mate_part.val(), bracket_at.val()] + [s.val() for s in screws] + [turned.val(), key.val()]
    # interference check: the parts may touch but must not overlap
    names = ["mate", "bracket"] + [f"screw {i}" for i in range(1, 5)] + ["turned part", "T40 key"]
    for i in range(len(solids)):
        for j in range(i + 1, len(solids)):
            v = solids[i].intersect(solids[j]).Volume()
            # a screw's shank overlaps the mate's tap drill where it is threaded in: expected
            if v > 1e-6 and not (names[i] == "mate" and names[j].startswith("screw")):
                print(f"overlap {names[i]} / {names[j]}: {v:.3f} mm³")
    t = turned.val().BoundingBox()
    print(f"turned part: z {t.zmin:.2f} to {t.zmax:.2f}, collar z {z_top - 5:.2f} to {z_top:.2f}, "
          f"in pockets z {pocket_lo:.2f} to {pocket_hi:.2f} ({play:.2f} end play)")
    kb = key.val().BoundingBox()
    print(f"T40 key: x {kb.xmin:.1f} to {kb.xmax:.1f}, z {kb.zmin:.2f} to {kb.zmax:.2f} (socket floor z {socket_floor:.2f})")
    engage = seat - SCREW_L
    print(f"screw tips at z {engage:.2f}: {floor - engage:.2f} into the mate's thread ({floor:.0f} long)")
    cq.exporters.export(cq.Compound.makeCompound(solids), str(STEP / "bracket_assembly.step"))
