import sys

import cadquery as cq
from pathlib import Path

STEP = Path(__file__).resolve().parent.parent / "step"   # examples/step, wherever this is run from
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "python"))
sys.modules.pop("cq_threads", None)   # a viewer that stays running would keep an old copy
import cq_threads  # noqa: E402,F401  (adds Workplane.thread and exportThreaded)
from cadquery import Workplane as WP
from math import sin, cos, atan2,pi
from cadquery.selectors import NearestToPointSelector as NTPS

OD,D2,D3 = 90,70,30
DISH = 17
ID = 17.9
T = 40

pts = [(OD/2,T-12),(OD/2,T),(D2/2,T),(D3/2,T-DISH),(ID/2,T-DISH),(ID/2,0),(D3/2,0),(D3/2,14)]
a = WP().polyline(pts).close().revolve(360,(0,0,0),(0,1,0)).edges("not <Y").fillet(1)
a = a.cut(WP("XZ").moveTo((OD+D2)/4,0).circle(5/2).extrude(-T))
a = a.cut(WP().moveTo(0,9).circle(6/2).extrude(-T))

a = a.rotate((0,0,0),(1,0,0),-90)
# the handle's hole: M6, through the rim (after the rotation: a thread stays where it was put)
a = a.thread("<Z", "%CYLINDER", diameter=5)
a.exportThreaded(str(STEP / "handwheel.step"), name="handwheel")
