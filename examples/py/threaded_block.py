"""A block with cosmetic threads: through and blind tapped holes and a threaded stud.

The holes and the stud are plain cylinders; `thread()` (python/cq_threads.py) names them in the
STEP file, and stepdraw draws and calls out the threads from that.
"""
import sys
from pathlib import Path

import cadquery as cq

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "python"))
sys.modules.pop("cq_threads", None)   # a viewer that stays running would keep an old copy
import cq_threads  # noqa: E402,F401  (adds Workplane.thread and exportThreaded)

block = (
    cq.Workplane()
    .box(80, 50, 25)
    .edges("|Z").fillet(5)
    # two holes right through, M8 tap drill
    .faces(">Z").workplane().pushPoints([(-28, -14), (-28, 14)]).hole(6.8)
    # two blind ones for M6, 20 deep, countersunk a little
    .pushPoints([(0, -14), (0, 14)]).cskHole(5, 6.6, 90, depth=20)
    # a stud, undercut where it meets the block, with a chamfered end
    .faces(">X").workplane(centerOption="CenterOfBoundBox").circle(5).extrude(4)
    .faces(">X").workplane(centerOption="CenterOfBoundBox").circle(6).extrude(26)
    .faces(">X").edges().chamfer(1.2)
    # a side hole: M5
    .faces("<Y").workplane(centerOption="CenterOfBoundBox").center(-14, 0).hole(4.2, 16)
    # size, pitch and length from the geometry
    .thread("%CYLINDER", diameter=6.8)
    .thread("%CYLINDER", diameter=5)
    .thread("%CYLINDER", diameter=4.2, length=10)
    # the stud's own thread: a fine one, 20 long
    .thread("%CYLINDER", ">", diameter=12, size="M12x1.25", length=20)
)

if __name__ == "__main__":
    for t in block.threads():
        print(t.name)
    block.exportThreaded(str(HERE.parent / "step" / "threaded_block.step"), name="threaded_block")
