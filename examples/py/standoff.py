import sys

from cadquery import Workplane as WP
from pathlib import Path

STEP = Path(__file__).resolve().parent.parent / "step"   # examples/step, wherever this is run from
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "python"))
sys.modules.pop("cq_threads", None)   # a viewer that stays running would keep an old copy
import cq_threads  # noqa: E402,F401  (adds Workplane.thread and exportThreaded)

a = WP().circle(10/2).circle(5/2).extrude(10)
# M6 right through the bore, M10 along the whole outside
a = a.thread(">Z", "%CYLINDER", diameter=5).thread(">Z", "%CYLINDER", diameter=10)

a.exportThreaded(str(STEP / "standoff.step"), name="standoff")
